#!/usr/bin/env python3
# SPDX-License-Identifier: MPL-2.0
"""Inventory declared Cargo licenses and local license text hashes; not legal clearance."""
import argparse
import hashlib
import json
from pathlib import Path
import tempfile
import tomllib
import unittest


def sha256(path):
    with path.open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def license_files(package):
    root = Path(package['manifest_path']).resolve().parent
    candidates = set()
    issues = []
    declared = package.get('license_file')
    if declared:
        candidate = (root / declared).resolve()
        if not candidate.is_relative_to(root):
            issues.append('declared license file outside package root; review manually')
        elif candidate.is_file():
            candidates.add(candidate)
        else:
            issues.append('declared license file missing')
    for path in root.iterdir():
        upper = path.name.upper()
        if upper.startswith(('LICENSE', 'LICENCE', 'COPYING', 'NOTICE', 'COPYRIGHT')):
            resolved = path.resolve()
            if resolved.is_relative_to(root) and resolved.is_file():
                candidates.add(resolved)
    files = [{'name': str(path.relative_to(root)).replace('\\', '/'), 'sha256': sha256(path)}
             for path in sorted(candidates)]
    if not files:
        issues.append('no package-local license text found; review upstream/workspace license')
    if not package.get('license') and not declared:
        issues.append('no declared SPDX expression or license file')
    return files, issues


def inventory(metadata, lock):
    packages = {package['id']: package for package in metadata['packages']}
    resolved = metadata.get('resolve')
    if not resolved or not resolved.get('nodes'):
        raise ValueError('Cargo metadata must contain a resolved dependency graph')
    locked = {}
    for package in lock['package']:
        key = (package['name'], package['version'], package.get('source'))
        if key in locked:
            raise ValueError(f'ambiguous lockfile package: {key[:2]}')
        locked[key] = package
    entries = []
    for node in resolved['nodes']:
        package = packages[node['id']]
        key = (package['name'], package['version'], package.get('source'))
        pinned = locked.get(key)
        files, issues = license_files(package)
        if pinned is None:
            issues.append('package not matched to supplied Cargo.lock')
        elif package.get('source', '') and package['source'].startswith('registry+') and not pinned.get('checksum'):
            issues.append('registry package lacks lock checksum')
        entries.append({'name': key[0], 'version': key[1], 'source': key[2] or 'local/workspace',
                        'lock_checksum': pinned.get('checksum') if pinned else None,
                        'declared_license': package.get('license'), 'license_files': files,
                        'enabled_features': sorted(node.get('features', [])), 'review_issues': issues})
    entries.sort(key=lambda entry: (entry['name'], entry['version'], entry['source']))
    return {'scope': 'Cargo metadata only; excludes separate native binaries, codecs, resources and filter lists',
            'package_count': len(entries), 'packages_needing_review': sum(bool(e['review_issues']) for e in entries),
            'distribution_clearance': False, 'packages': entries}


class Tests(unittest.TestCase):
    def test_inventory_and_path_boundary(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            package = root / 'crate'
            package.mkdir()
            (package / 'LICENSE-MIT').write_text('synthetic text', encoding='utf-8')
            (root / 'outside.txt').write_text('not part of package', encoding='utf-8')
            meta = {'packages': [{'id': 'a', 'name': 'crate', 'version': '1.0.0', 'source': None,
                                  'manifest_path': str(package / 'Cargo.toml'), 'license': 'MIT',
                                  'license_file': '../outside.txt'}],
                    'resolve': {'nodes': [{'id': 'a', 'features': ['feature']}]}}
            result = inventory(meta, {'package': [{'name': 'crate', 'version': '1.0.0'}]})
            self.assertEqual(result['package_count'], 1)
            self.assertEqual(result['packages_needing_review'], 1)
            self.assertEqual(result['packages'][0]['license_files'][0]['name'], 'LICENSE-MIT')
            self.assertFalse(result['distribution_clearance'])
            meta['packages'][0]['license_file'] = None
            self.assertEqual(inventory(meta, {'package': [{'name': 'crate', 'version': '1.0.0'}]})['packages_needing_review'], 0)
            (package / 'LICENSE-MIT').unlink()
            self.assertEqual(inventory(meta, {'package': [{'name': 'crate', 'version': '1.0.0'}]})['packages_needing_review'], 1)

    def test_reject_unresolved_metadata(self):
        with self.assertRaises(ValueError):
            inventory({'packages': [], 'resolve': None}, {'package': []})


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--metadata', type=Path)
    parser.add_argument('--lock', type=Path)
    parser.add_argument('--output', type=Path)
    parser.add_argument('--self-test', action='store_true')
    args = parser.parse_args()
    if args.self_test:
        result = unittest.TextTestRunner(verbosity=2).run(unittest.defaultTestLoader.loadTestsFromTestCase(Tests))
        return 0 if result.wasSuccessful() else 1
    if not all((args.metadata, args.lock, args.output)):
        parser.error('--metadata, --lock, --output are required')
    report = inventory(json.loads(args.metadata.read_text(encoding='utf-8-sig')),
                       tomllib.loads(args.lock.read_text(encoding='utf-8-sig')))
    with args.output.open('x', encoding='utf-8') as stream:
        json.dump(report, stream, indent=2, ensure_ascii=False)
        stream.write('\n')
    print(f"Inventoried {report['package_count']} packages; {report['packages_needing_review']} need review. Not distribution clearance.")
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
