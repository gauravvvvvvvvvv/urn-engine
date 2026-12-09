#!/usr/bin/env python3
# SPDX-License-Identifier: MPL-2.0
"""Apply the exact pinned Servo synthetic autofill transport experiment."""
import argparse
import difflib
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile
import unittest

PIN = '4e136d8ef31b7c4748fbfac606ca463f3efd7537'
TARGETS = {
    'components/script/dom/html/form_controls/htmlinputelement.rs',
    'components/shared/embedder/embedder_controls.rs',
    'components/script/dom/document/document_embedder_controls.rs',
    'components/servo/webview_delegate.rs',
    'components/servo/tests/common/mod.rs',
    'components/servo/tests/context_menu.rs',
}


def blob(data):
    return hashlib.sha1(b'blob ' + str(len(data)).encode() + b'\0' + data).hexdigest()


def patch(root, manifest):
    specs = manifest['files']
    if manifest['revision'] != PIN or len(specs) != len(TARGETS) or {s['path'] for s in specs} != TARGETS:
        raise ValueError('unexpected patch targets or revision')
    parts = []
    for spec in specs:
        rel = spec['path']
        path = root / rel
        if path.resolve() != path or not path.is_file():
            raise ValueError('unexpected source path: ' + rel)
        before = path.read_bytes()
        if blob(before) != spec['upstream_blob']:
            raise ValueError('unreviewed source blob: ' + rel)
        old = before.decode('utf-8')
        new = old
        for anchor, replacement in spec['replacements']:
            if not anchor or anchor == replacement or new.count(anchor) != 1:
                raise ValueError('missing or ambiguous anchor: ' + rel)
            new = new.replace(anchor, replacement, 1)
        if not old.endswith('\n') or not new.endswith('\n') or old == new:
            raise ValueError('invalid LF source or empty patch: ' + rel)
        parts.extend(difflib.unified_diff(old.splitlines(True), new.splitlines(True), 'a/' + rel, 'b/' + rel))
    return ''.join(parts).encode('utf-8')


def apply(root, manifest, write=False):
    diff = patch(root, manifest)
    subprocess.run(['git', 'apply', '--check', '-'], input=diff, cwd=root, check=True)
    if write:
        if patch(root, manifest) != diff:
            raise ValueError('source changed after preflight')
        subprocess.run(['git', 'apply', '-'], input=diff, cwd=root, check=True)
    return hashlib.sha256(diff).hexdigest()


class Tests(unittest.TestCase):
    def fixture(self, root):
        subprocess.run(['git', 'init', '-q', str(root)], check=True)
        specs = []
        for rel in sorted(TARGETS):
            path = root / rel
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(b'old anchor\n')
            specs.append(dict(path=rel, upstream_blob=blob(path.read_bytes()), replacements=[['old anchor', 'new anchor']]))
        return dict(revision=PIN, files=specs)

    def test_dry_run_apply_repeat(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d).resolve()
            m = self.fixture(root)
            expected = apply(root, m)
            self.assertTrue(all((root / rel).read_bytes() == b'old anchor\n' for rel in TARGETS))
            self.assertEqual(apply(root, m, True), expected)
            self.assertTrue(all((root / rel).read_bytes() == b'new anchor\n' for rel in TARGETS))
            with self.assertRaises(ValueError):
                apply(root, m, True)

    def test_second_file_failure_prevents_first_file_write(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d).resolve()
            m = self.fixture(root)
            first, second = [root / s['path'] for s in m['files'][:2]]
            second.write_bytes(b'changed\n')
            with self.assertRaises(ValueError):
                apply(root, m, True)
            self.assertEqual(first.read_bytes(), b'old anchor\n')
            self.assertEqual(second.read_bytes(), b'changed\n')

    def test_ambiguous_anchor_and_duplicate_targets(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d).resolve()
            m = self.fixture(root)
            path = root / m['files'][1]['path']
            path.write_bytes(b'old anchor\nold anchor\n')
            m['files'][1]['upstream_blob'] = blob(path.read_bytes())
            with self.assertRaises(ValueError):
                apply(root, m, True)
            m['files'][1] = m['files'][0]
            with self.assertRaises(ValueError):
                apply(root, m, True)
            self.assertEqual(path.read_bytes(), b'old anchor\nold anchor\n')


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--source', type=Path)
    p.add_argument('--apply', action='store_true')
    p.add_argument('--self-test', action='store_true')
    a = p.parse_args()
    if a.self_test:
        return int(not unittest.TextTestRunner(verbosity=2).run(unittest.defaultTestLoader.loadTestsFromTestCase(Tests)).wasSuccessful())
    if not a.source:
        p.error('--source required')
    root = a.source.resolve(strict=True)
    if subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=root, text=True).strip() != PIN:
        raise ValueError('checkout revision mismatch')
    manifest = json.loads(Path(__file__).with_name('changes.json').read_text(encoding='utf-8'))
    print('Checked patch SHA256:', apply(root, manifest, a.apply))
    print('Applied' if a.apply else 'Dry run only')
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
