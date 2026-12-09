#!/usr/bin/env python3
# SPDX-License-Identifier: MPL-2.0
"""Validate and apply the exact pinned native form mutation source patch."""
import argparse
import difflib
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile
import unittest

PIN = '4e136d8ef31b7c4748fbfac606ca463f3efd7537'
TARGET = 'components/script/dom/html/form_controls/htmlinputelement.rs'


def blob(data):
    return hashlib.sha1(b'blob ' + str(len(data)).encode() + b'\0' + data).hexdigest()


def patch(root, manifest):
    if manifest['revision'] != PIN or manifest['path'] != TARGET:
        raise ValueError('unexpected patch target')
    path = root / TARGET
    if path.resolve() != path or not path.is_file():
        raise ValueError('unexpected source path')
    before = path.read_bytes()
    if blob(before) != manifest['upstream_blob']:
        raise ValueError('unreviewed source blob')
    old = before.decode('utf-8')
    new = old
    for a, b in manifest['replacements']:
        if not a or a == b or new.count(a) != 1:
            raise ValueError('missing or ambiguous anchor')
        new = new.replace(a, b, 1)
    if not old.endswith('\n') or not new.endswith('\n') or old == new:
        raise ValueError('invalid LF source or empty patch')
    return ''.join(difflib.unified_diff(old.splitlines(True), new.splitlines(True),
                                       'a/' + TARGET, 'b/' + TARGET)).encode('utf-8')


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
        path = root / TARGET
        path.parent.mkdir(parents=True)
        path.write_bytes(b'old anchor\n')
        return path, dict(revision=PIN, path=TARGET, upstream_blob=blob(path.read_bytes()),
                          replacements=[['old anchor', 'new anchor']])

    def test_dry_run_apply_and_repeat_refusal(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d).resolve()
            path, m = self.fixture(root)
            expected = apply(root, m)
            self.assertEqual(path.read_bytes(), b'old anchor\n')
            self.assertEqual(apply(root, m, True), expected)
            self.assertEqual(path.read_bytes(), b'new anchor\n')
            with self.assertRaises(ValueError):
                apply(root, m, True)

    def test_wrong_blob_and_ambiguous_anchor_never_write(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d).resolve()
            path, m = self.fixture(root)
            path.write_bytes(b'old anchor\nold anchor\n')
            before = path.read_bytes()
            with self.assertRaises(ValueError):
                apply(root, m, True)
            m['upstream_blob'] = blob(before)
            with self.assertRaises(ValueError):
                apply(root, m, True)
            self.assertEqual(path.read_bytes(), before)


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
