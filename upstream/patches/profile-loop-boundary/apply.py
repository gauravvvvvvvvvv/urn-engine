#!/usr/bin/env python3
# SPDX-License-Identifier: MPL-2.0
"""Preflight and install the reviewed profile-loop boundary patch."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import tempfile
import tomllib
import unittest

PIN = '4e136d8ef31b7c4748fbfac606ca463f3efd7537'
PACKAGE = 'servo-constellation'
VERSION = '0.8.0'
FILES = {'event_loop.rs', 'constellation.rs'}


def transform(source, replacements):
    for old, new in replacements:
        if not old or old == new or source.count(old) != 1 or new in source:
            raise ValueError('missing, ambiguous or already-applied patch anchor')
        source = source.replace(old, new, 1)
    return source


def atomic_write(path, content):
    fd, name = tempfile.mkstemp(prefix='.urn-profile-loop-', dir=path.parent)
    try:
        with os.fdopen(fd, 'wb') as stream:
            stream.write(content)
            stream.flush()
            os.fsync(stream.fileno())
        os.replace(name, path)
    finally:
        Path(name).unlink(missing_ok=True)


def apply(root, manifest, write=False):
    if (manifest.get('revision'), manifest.get('package'), manifest.get('version')) != (PIN, PACKAGE, VERSION):
        raise ValueError('unexpected patch manifest')
    if tomllib.loads((root/'upstream/servo.lock').read_text(encoding='utf-8')).get('revision') != PIN:
        raise ValueError('Servo revision mismatch')
    vendor = root/'upstream/vendor'/f'{PACKAGE}-{VERSION}'
    package = tomllib.loads((vendor/'Cargo.toml').read_text(encoding='utf-8'))['package']
    if (package['name'], package['version']) != (PACKAGE, VERSION):
        raise ValueError('unexpected vendor package')
    specs = manifest['files']
    if len(specs) != len(FILES) or {spec['path'] for spec in specs} != FILES:
        raise ValueError('unexpected source paths')
    originals, updated = {}, {}
    for spec in specs:
        path = vendor/spec['path']
        if path.is_symlink() or not path.is_file():
            raise ValueError('expected regular vendor source')
        before = path.read_bytes()
        after = transform(before.decode('utf-8'), spec['replacements']).encode('utf-8')
        originals[path], updated[path] = before, after
        print(path.name, hashlib.sha256(before).hexdigest(), '->', hashlib.sha256(after).hexdigest())
    if not write:
        return
    backup = Path(tempfile.mkdtemp(prefix='urn-profile-loop-backup-'))
    for path, before in originals.items():
        (backup/path.name).write_bytes(before)
    if any(path.read_bytes() != before for path, before in originals.items()):
        raise ValueError('vendor changed during preflight')
    changed = []
    try:
        for path, after in updated.items():
            if path.read_bytes() != originals[path]:
                raise ValueError('vendor changed during patch')
            atomic_write(path, after)
            changed.append(path)
    except BaseException:
        for path in reversed(changed):
            if path.read_bytes() == updated[path]:
                atomic_write(path, originals[path])
        raise
    print('Applied. Original backups:', backup)


class Tests(unittest.TestCase):
    def fixture(self, root):
        vendor = root/'upstream/vendor'/f'{PACKAGE}-{VERSION}'
        vendor.mkdir(parents=True)
        (root/'upstream/servo.lock').write_text(f'revision="{PIN}"\n')
        (vendor/'Cargo.toml').write_text(f'[package]\nname="{PACKAGE}"\nversion="{VERSION}"\n')
        specs = []
        for name in sorted(FILES):
            (vendor/name).write_bytes(b'local edit\nold anchor\n')
            specs.append(dict(path=name,replacements=[['old anchor','new anchor']]))
        return vendor, dict(revision=PIN,package=PACKAGE,version=VERSION,files=specs)

    def test_full_preflight_before_any_write(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            vendor, manifest = self.fixture(root)
            (vendor/'event_loop.rs').write_bytes(b'wrong anchor')
            with self.assertRaises(ValueError): apply(root,manifest,True)
            self.assertEqual((vendor/'constellation.rs').read_bytes(),b'local edit\nold anchor\n')

    def test_dry_run_apply_and_refuse_reapply(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            vendor, manifest = self.fixture(root)
            apply(root,manifest)
            self.assertEqual((vendor/'constellation.rs').read_bytes(),b'local edit\nold anchor\n')
            apply(root,manifest,True)
            for path in FILES:
                self.assertEqual((vendor/path).read_bytes(),b'local edit\nnew anchor\n')
            with self.assertRaises(ValueError): apply(root,manifest,True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--repo',type=Path)
    parser.add_argument('--apply',action='store_true')
    parser.add_argument('--self-test',action='store_true')
    args = parser.parse_args()
    if args.self_test:
        raise SystemExit(not unittest.TextTestRunner(verbosity=2).run(unittest.defaultTestLoader.loadTestsFromTestCase(Tests)).wasSuccessful())
    if not args.repo: parser.error('--repo required')
    manifest = json.loads(Path(__file__).with_name('changes.json').read_text(encoding='utf-8'))
    apply(args.repo.resolve(),manifest,args.apply)
