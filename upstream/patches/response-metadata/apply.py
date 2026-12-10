#!/usr/bin/env python3
# SPDX-License-Identifier: MPL-2.0
"""Apply the reviewed response-metadata changes to an existing Servo net override."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import tempfile
import tomllib
import unittest

PIN = '4e136d8ef31b7c4748fbfac606ca463f3efd7537'
MARKER = 'pub mod urn_response_metadata {'


def transform(source, changes):
    if MARKER in source:
        raise ValueError('response-metadata patch already present; inspect rather than reapply')
    for old, new in changes:
        if not old or old == new or source.count(old) != 1:
            raise ValueError('missing or ambiguous reviewed patch anchor')
        source = source.replace(old, new, 1)
    if source.count(MARKER) != 1 or source.count('urn_response_metadata::record(request, &response);') != 2:
        raise ValueError('unexpected patch result')
    return source


def apply(root, manifest, write=False):
    if manifest.get('revision') != PIN or manifest.get('path') != 'fetch/methods.rs':
        raise ValueError('unexpected patch manifest')
    if tomllib.loads((root/'upstream/servo.lock').read_text(encoding='utf-8')).get('revision') != PIN:
        raise ValueError('Servo revision mismatch')
    vendor = root/'upstream/vendor/servo-net-0.8.0'
    package = tomllib.loads((vendor/'Cargo.toml').read_text(encoding='utf-8'))['package']
    if (package['name'], package['version']) != ('servo-net','0.8.0'):
        raise ValueError('unexpected vendor package')
    path = vendor/'fetch/methods.rs'
    if path.is_symlink() or not path.is_file():
        raise ValueError('expected regular vendor source')
    before = path.read_bytes()
    canonical = before.replace(b'\r\n', b'\n')
    crlf = canonical != before
    if b'\r' in canonical or (crlf and canonical.replace(b'\n', b'\r\n') != before):
        raise ValueError('mixed or unsupported vendor line endings')
    after = transform(canonical.decode('utf-8'), manifest['replacements']).encode('utf-8')
    if crlf:
        after = after.replace(b'\n', b'\r\n')
    print('Before SHA256:', hashlib.sha256(before).hexdigest())
    print('After SHA256:', hashlib.sha256(after).hexdigest())
    if not write:
        return
    backup = Path(tempfile.mkdtemp(prefix='urn-response-backup-'))/'methods.rs'
    backup.write_bytes(before)
    fd, temp = tempfile.mkstemp(prefix='.urn-response-', dir=path.parent)
    try:
        with os.fdopen(fd, 'wb') as stream:
            stream.write(after)
            stream.flush()
            os.fsync(stream.fileno())
        if path.read_bytes() != before:
            raise ValueError('vendor changed during preflight')
        os.replace(temp, path)
    finally:
        Path(temp).unlink(missing_ok=True)
    print('Applied. Original backup:', backup)


class Tests(unittest.TestCase):
    changes = [('target declaration', MARKER+'\n}\ntarget declaration'),
               ('first completion', 'urn_response_metadata::record(request, &response);\nfirst completion'),
               ('second completion', 'urn_response_metadata::record(request, &response);\nsecond completion')]

    def test_exact_anchors_and_reapply(self):
        source = 'target declaration\nfirst completion\nsecond completion\n'
        result = transform(source, self.changes)
        self.assertIn(MARKER, result)
        with self.assertRaises(ValueError): transform(result, self.changes)
        for bad in (source.replace('target declaration','missing'), source+'target declaration'):
            with self.assertRaises(ValueError): transform(bad, self.changes)

    def test_dry_run_and_apply_preserve_other_lines(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            vendor = root/'upstream/vendor/servo-net-0.8.0'
            (vendor/'fetch').mkdir(parents=True)
            (root/'upstream/servo.lock').write_text(f'revision = "{PIN}"\n')
            (vendor/'Cargo.toml').write_text('[package]\nname="servo-net"\nversion="0.8.0"\n')
            path = vendor/'fetch/methods.rs'
            source = b'other local patch\ntarget declaration\nfirst completion\nsecond completion\n'
            path.write_bytes(source)
            manifest = dict(revision=PIN,path='fetch/methods.rs',replacements=self.changes)
            apply(root, manifest)
            self.assertEqual(path.read_bytes(),source)
            apply(root, manifest, True)
            self.assertTrue(path.read_bytes().startswith(b'other local patch\n'))
            with self.assertRaises(ValueError): apply(root, manifest, True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--repo', type=Path)
    parser.add_argument('--apply', action='store_true')
    parser.add_argument('--self-test', action='store_true')
    args = parser.parse_args()
    if args.self_test:
        raise SystemExit(not unittest.TextTestRunner(verbosity=2).run(unittest.defaultTestLoader.loadTestsFromTestCase(Tests)).wasSuccessful())
    if not args.repo: parser.error('--repo required')
    changes = json.loads(Path(__file__).with_name('changes.json').read_text(encoding='utf-8'))
    apply(args.repo.resolve(), changes, args.apply)
