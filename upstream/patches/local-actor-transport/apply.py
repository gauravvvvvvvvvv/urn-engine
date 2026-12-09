#!/usr/bin/env python3
# SPDX-License-Identifier: MPL-2.0
"""Apply reviewed local actor transport changes to an isolated Servo checkout."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

PIN = '4e136d8ef31b7c4748fbfac606ca463f3efd7537'
PATHS = {('servo-devtools', 'protocol.rs'): 'components/devtools/protocol.rs',
         ('servo-devtools', 'lib.rs'): 'components/devtools/lib.rs',
         ('servo-devtools', 'actor.rs'): 'components/devtools/actor.rs',
         ('servo', 'servo.rs'): 'components/servo/servo.rs',
         ('servo', 'lib.rs'): 'components/servo/lib.rs'}


def blob(data):
    return hashlib.sha1(b'blob '+str(len(data)).encode()+b'\0'+data).hexdigest()


def transform(source, replacements):
    for old, new in replacements:
        if not old or old == new or source.count(old) != 1:
            raise ValueError('missing or ambiguous source anchor')
        source = source.replace(old, new, 1)
    return source


def prepare(root, manifest):
    if manifest.get('revision') != PIN:
        raise ValueError('manifest revision mismatch')
    specs = manifest['files']
    keys = [(s['package'], s['path']) for s in specs]
    if len(keys) != len(PATHS) or set(keys) != set(PATHS):
        raise ValueError('unexpected source manifest paths')
    originals, updated = {}, {}
    for spec, key in zip(specs, keys):
        path = root / PATHS[key]
        if path.resolve() != path or not path.is_file():
            raise ValueError('source path is not a regular unaliased file')
        before = path.read_bytes()
        if blob(before) != spec['upstream_blob']:
            raise ValueError('source differs from reviewed upstream blob: '+str(path))
        after = transform(before.decode('utf-8'), spec['replacements']).encode('utf-8')
        if after == before:
            raise ValueError('empty source change')
        originals[path], updated[path] = before, after
    return originals, updated


def atomic_write(path, data):
    fd, name = tempfile.mkstemp(prefix='.urn-actor-', dir=path.parent)
    try:
        with os.fdopen(fd, 'wb') as stream:
            stream.write(data)
            stream.flush()
            os.fsync(stream.fileno())
        os.replace(name, path)
    finally:
        Path(name).unlink(missing_ok=True)


def apply_changes(originals, updated):
    if any(path.read_bytes() != before for path, before in originals.items()):
        raise ValueError('source changed since preflight')
    backup = Path(tempfile.mkdtemp(prefix='urn-local-actor-backup-'))
    for index, (path, data) in enumerate(originals.items()):
        (backup / f'{index}.original').write_bytes(data)
    (backup/'paths.json').write_text(json.dumps([str(p) for p in originals]), encoding='utf-8')
    changed = []
    try:
        for path, data in updated.items():
            if path.read_bytes() != originals[path]:
                raise ValueError('source changed during patch')
            atomic_write(path, data)
            changed.append(path)
    except BaseException:
        for path in reversed(changed):
            if path.read_bytes() == updated[path]:
                atomic_write(path, originals[path])
        raise
    return backup


class Tests(unittest.TestCase):
    def fixture(self, root):
        specs = []
        for (package, name), rel in PATHS.items():
            path = root/rel
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(b'first\nold anchor\nlast\n')
            specs.append(dict(package=package, path=name, upstream_blob=blob(path.read_bytes()),
                              replacements=[['old anchor', 'new anchor']]))
        return dict(revision=PIN, files=specs)

    def test_preflight_and_transaction(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory).resolve()
            manifest = self.fixture(root)
            originals, updated = prepare(root, manifest)
            self.assertTrue(all(p.read_bytes() == d for p,d in originals.items()))
            backup = apply_changes(originals, updated)
            try:
                self.assertTrue(all(p.read_bytes() == d for p,d in updated.items()))
                self.assertEqual((backup/'0.original').read_bytes(), next(iter(originals.values())))
                with self.assertRaises(ValueError): prepare(root, manifest)
            finally:
                import shutil
                shutil.rmtree(backup)

    def test_wrong_blob_and_duplicate_anchor(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory).resolve()
            manifest = self.fixture(root)
            path = root/PATHS[('servo', 'lib.rs')]
            path.write_bytes(b'local changes')
            with self.assertRaises(ValueError): prepare(root, manifest)
            self.assertEqual(path.read_bytes(), b'local changes')
            with self.assertRaises(ValueError): transform('old old', [['old','new']])

    def test_changed_since_preflight(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory).resolve()
            originals, updated = prepare(root, self.fixture(root))
            path = next(iter(originals))
            path.write_bytes(b'concurrent edit')
            with self.assertRaises(ValueError): apply_changes(originals, updated)
            self.assertEqual(path.read_bytes(), b'concurrent edit')
            self.assertTrue(all(p.read_bytes() == d for p,d in originals.items() if p != path))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--source', type=Path)
    parser.add_argument('--apply', action='store_true')
    parser.add_argument('--self-test', action='store_true')
    args = parser.parse_args()
    if args.self_test:
        return int(not unittest.TextTestRunner(verbosity=2).run(unittest.defaultTestLoader.loadTestsFromTestCase(Tests)).wasSuccessful())
    if not args.source: parser.error('--source required')
    root = args.source.resolve(strict=True)
    rev = subprocess.check_output(['git','rev-parse','HEAD'], cwd=root, text=True).strip()
    if rev != PIN: raise ValueError('checkout is not at the reviewed Servo revision')
    manifest = json.loads(Path(__file__).with_name('changes.json').read_text(encoding='utf-8'))
    originals, updated = prepare(root, manifest)
    for path, before in originals.items():
        print(path.relative_to(root), blob(before), '->', blob(updated[path]))
    if args.apply:
        print('Applied. Backups:', apply_changes(originals, updated))
    else:
        print('Dry run only; no source edits.')
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
