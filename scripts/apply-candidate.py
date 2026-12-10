#!/usr/bin/env python3
# SPDX-License-Identifier: MPL-2.0
"""Compose reviewed candidate source patches and vendor overlays in one Git apply."""
import argparse
import difflib
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import subprocess
import tempfile
import unittest

PIN = '4e136d8ef31b7c4748fbfac606ca463f3efd7537'
PREFIX = {'servo-net': 'components/net/', 'servo-devtools': 'components/devtools/', 'servo': 'components/servo/'}


def blob(data):
    return hashlib.sha1(b'blob ' + str(len(data)).encode() + b'\0' + data).hexdigest()


def checked_path(root, rel):
    p = PurePosixPath(rel)
    if not rel or p.is_absolute() or '..' in p.parts or '\\' in rel or ':' in rel or str(p) != rel:
        raise ValueError('invalid relative path: ' + rel)
    path = root / rel
    if path.resolve() != path:
        raise ValueError('symlink or escaped path: ' + rel)
    return path


def checked_read(root, rel, sha, *, checkout_input=False):
    path = checked_path(root, rel)
    data = path.read_bytes()
    if checkout_input:
        data = data.replace(b'\r\n', b'\n')
    if blob(data) != sha:
        raise ValueError('unexpected Git blob: ' + rel)
    if not data.endswith(b'\n') or b'\r\n' in data:
        raise ValueError('expected LF source: ' + rel)
    return data.decode('utf-8')


def normalize(spec, manifest):
    rel = spec['path']
    if rel.startswith('components/'):
        return rel
    return PREFIX[spec.get('package', manifest.get('package', 'servo-net'))] + rel


def build_patch(engine, source, plan):
    if plan['revision'] != PIN:
        raise ValueError('unexpected revision')
    originals, outputs, manifest_ranges = {}, {}, {}

    def load(rel, sha):
        if rel not in originals:
            originals[rel] = checked_read(source, rel, sha)
        elif originals[rel] is None or blob(originals[rel].encode()) != sha:
            raise ValueError('incompatible original blob: ' + rel)
        return outputs.get(rel, originals[rel])

    def new_file(rel, data):
        path = checked_path(source, rel)
        if rel in originals or path.exists() or not data.endswith('\n'):
            raise ValueError('new file collision or invalid data: ' + rel)
        originals[rel], outputs[rel] = None, data

    def edit(rel, sha, replacements):
        data = load(rel, sha)
        for anchor, replacement in replacements:
            if not anchor or anchor == replacement or data.count(anchor) != 1:
                raise ValueError('ambiguous or missing anchor: ' + rel)
            data = data.replace(anchor, replacement, 1)
        outputs[rel] = data

    def edit_manifest(rel, sha, replacements):
        before = load(rel, sha)
        original = originals[rel]
        ranges = manifest_ranges.setdefault(rel, [])
        additions = []
        for anchor, _ in replacements:
            if not anchor:
                raise ValueError('empty manifest anchor: ' + rel)
            if original.count(anchor) != 1:
                # A reviewed manifest can refer to text created by an earlier
                # replacement within itself. It cannot borrow another's edits.
                if anchor in before:
                    raise ValueError('manifest anchor does not uniquely match the pinned blob: ' + rel)
                continue
            start = original.index(anchor)
            end = start + len(anchor)
            if any(start < previous_end and previous_start < end
                   for previous_start, previous_end in ranges):
                raise ValueError('overlapping selected manifest anchors: ' + rel)
            additions.append((start, end))
        edit(rel, sha, replacements)
        ranges.extend(additions)

    # Existing reviewed content-blocking and sandbox source edits are retained.
    for overlay in plan['overlays']:
        rel = overlay['path']
        data = checked_read(engine, overlay['vendor'], overlay['vendor_blob'], checkout_input=True)
        if overlay['upstream_blob'] is None:
            new_file(rel, data)
        else:
            if rel in originals:
                raise ValueError('duplicate overlay: ' + rel)
            load(rel, overlay['upstream_blob'])
            outputs[rel] = data

    for entry in plan['manifests']:
        manifest = json.loads(checked_read(engine, entry['path'], entry['blob'], checkout_input=True))
        if manifest['revision'] != PIN:
            raise ValueError('manifest revision mismatch')
        for spec in manifest.get('files', [manifest]):
            rel = normalize(spec, manifest)
            edit_manifest(rel, spec['upstream_blob'], spec['replacements'])
        if 'new_file' in manifest:
            spec = manifest['new_file']
            new_file(normalize(spec, manifest), spec['content'])

    for spec in plan['cargo']:
        sandbox = engine / 'crates/urn-engine-sandbox'
        try:
            sandbox = Path(os.path.relpath(sandbox, source / 'components/constellation'))
        except ValueError:
            # Windows paths on separate drives have no relative representation.
            pass
        replacements = [[a, b.replace('@URN_SANDBOX_PATH@', sandbox.as_posix())]
                        for a, b in spec['replacements']]
        edit(spec['path'], spec['upstream_blob'], replacements)

    parts = []
    for rel, old in sorted(originals.items()):
        new = outputs[rel]
        if new == old or not new.endswith('\n'):
            raise ValueError('invalid patch output: ' + rel)
        parts.extend(difflib.unified_diff((old or '').splitlines(True), new.splitlines(True), '/dev/null' if old is None else 'a/' + rel, 'b/' + rel))
    return ''.join(parts).encode(), len(originals)


def apply(engine, source, plan, write=False):
    diff, count = build_patch(engine, source, plan)
    git = ['git', '-c', 'core.autocrlf=false', 'apply']
    subprocess.run(git + ['--check', '-'], cwd=source, input=diff, check=True)
    if write:
        if build_patch(engine, source, plan) != (diff, count):
            raise ValueError('source changed after preflight')
        subprocess.run(git + ['-'], cwd=source, input=diff, check=True)
    return hashlib.sha256(diff).hexdigest(), count


class Tests(unittest.TestCase):
    def fixture(self, root):
        engine, source = root / 'engine', root / 'servo'
        engine.mkdir(); source.mkdir()
        subprocess.run(['git', 'init', '-q', str(source)], check=True)
        def put(root, name, data):
            path = root / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)
            return blob(data)
        original = put(source, 'components/net/lib.rs', b'old\n')
        vendor = put(engine, 'vendor/lib.rs', b'existing\nold\n')
        manifest = dict(revision=PIN, package='servo-net', files=[dict(path='lib.rs', upstream_blob=original, replacements=[['old', 'new']])], new_file=dict(path='added.rs', content='added\n'))
        m = put(engine, 'manifest.json', (json.dumps(manifest) + '\n').encode())
        plan = dict(revision=PIN, overlays=[dict(path='components/net/lib.rs', vendor='vendor/lib.rs', vendor_blob=vendor, upstream_blob=original)], manifests=[dict(path='manifest.json', blob=m)], cargo=[])
        return engine, source, plan

    def test_overlay_and_new_file_single_apply(self):
        with tempfile.TemporaryDirectory() as d:
            e, s, p = self.fixture(Path(d))
            expected = apply(e, s, p)
            self.assertEqual((s / 'components/net/lib.rs').read_bytes(), b'old\n')
            self.assertEqual(expected, apply(e, s, p, True))
            self.assertEqual((s / 'components/net/lib.rs').read_bytes(), b'existing\nnew\n')
            self.assertEqual((s / 'components/net/added.rs').read_bytes(), b'added\n')

    def test_duplicate_and_collision_leave_source_unchanged(self):
        with tempfile.TemporaryDirectory() as d:
            e, s, p = self.fixture(Path(d))
            p['manifests'] *= 2
            with self.assertRaises(ValueError): apply(e, s, p, True)
            p['manifests'] = p['manifests'][:1]
            (s / 'components/net/added.rs').write_bytes(b'collision\n')
            with self.assertRaises(ValueError): apply(e, s, p, True)
            self.assertEqual((s / 'components/net/lib.rs').read_bytes(), b'old\n')

    def test_disjoint_manifests_on_same_blob_compose(self):
        with tempfile.TemporaryDirectory() as d:
            e, s, p = self.fixture(Path(d))
            path = s / 'components/net/lib.rs'
            original = b'old\nsecond\n'
            path.write_bytes(original)
            p['overlays'].clear()
            p['manifests'].clear()
            for index, (anchor, replacement) in enumerate([('old', 'new'), ('second', 'last')]):
                manifest = dict(revision=PIN, path='lib.rs', upstream_blob=blob(original),
                                replacements=[[anchor, replacement]])
                name = f'manifest-{index}.json'
                encoded = (json.dumps(manifest) + '\n').encode()
                (e / name).write_bytes(encoded)
                p['manifests'].append(dict(path=name, blob=blob(encoded)))
            apply(e, s, p, True)
            self.assertEqual(path.read_bytes(), b'new\nlast\n')

    def test_modified_vendor_and_unsafe_path_rejected(self):
        with tempfile.TemporaryDirectory() as d:
            e, s, p = self.fixture(Path(d))
            (e / 'vendor/lib.rs').write_bytes(b'changed\n')
            with self.assertRaises(ValueError): apply(e, s, p, True)
            for rel in ('../other', '/other', 'a\\b', 'C:/other'):
                with self.assertRaises(ValueError): checked_path(s, rel)
            self.assertEqual((s / 'components/net/lib.rs').read_bytes(), b'old\n')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--source', type=Path)
    parser.add_argument('--apply', action='store_true')
    parser.add_argument('--self-test', action='store_true')
    args = parser.parse_args()
    if args.self_test:
        return int(not unittest.TextTestRunner(verbosity=2).run(unittest.defaultTestLoader.loadTestsFromTestCase(Tests)).wasSuccessful())
    if not args.source:
        parser.error('--source required')
    source = args.source.resolve(strict=True)
    if subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=source, text=True).strip() != PIN:
        raise ValueError('checkout revision mismatch')
    engine = Path(__file__).resolve().parent.parent
    plan = json.loads(Path(__file__).with_name('candidate-patches.json').read_text(encoding='utf-8'))
    digest, count = apply(engine, source, plan, args.apply)
    print(f'{count} files; patch SHA256 {digest}; ' + ('applied' if args.apply else 'dry run'))
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
