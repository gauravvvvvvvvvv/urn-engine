#!/usr/bin/env python3
# SPDX-License-Identifier: MPL-2.0
"""Generate explicit local Servo Cargo patches and reject mixed package identities."""
import argparse
import json
from pathlib import Path
import re
import subprocess
import tempfile
import tomllib
import unittest

PIN = '4e136d8ef31b7c4748fbfac606ca463f3efd7537'
VERSION = '0.8.0'
REQUIRED = {'servo', 'servo-net', 'servo-constellation', 'servo-script', 'servo-layout', 'servo-embedder-traits', 'servo-devtools'}


def package_paths(source):
    root = tomllib.loads((source / 'Cargo.toml').read_text(encoding='utf-8'))
    if root['workspace']['package']['version'] != VERSION:
        raise ValueError('unexpected Servo workspace version')
    paths = {}
    for key, dep in root['workspace']['dependencies'].items():
        if not isinstance(dep, dict) or 'path' not in dep:
            continue
        name = dep.get('package', key)
        if name != 'servo' and not name.startswith('servo-'):
            continue
        if not re.fullmatch(r'[a-zA-Z0-9_-]+', name):
            raise ValueError('invalid package name')
        path = (source / dep['path']).resolve(strict=True)
        if not path.is_relative_to(source):
            raise ValueError('package outside pinned source: ' + name)
        pkg = tomllib.loads((path / 'Cargo.toml').read_text(encoding='utf-8'))['package']
        version = pkg['version']
        if version == {'workspace': True}:
            version = VERSION
        if pkg['name'] != name or version != VERSION:
            raise ValueError('unexpected local identity: ' + name)
        if name in paths and paths[name] != path:
            raise ValueError('ambiguous package: ' + name)
        paths[name] = path
    if REQUIRED - paths.keys():
        raise ValueError('missing required local packages: ' + ', '.join(sorted(REQUIRED - paths.keys())))
    return paths


def render_config(paths):
    return '[patch.crates-io]\n' + ''.join(f'{name} = {{ path = {json.dumps(path.as_posix(), ensure_ascii=False)} }}\n' for name, path in sorted(paths.items()))


def verify_graph(metadata, paths, required=REQUIRED):
    resolve = metadata.get('resolve')
    if not resolve:
        raise ValueError('full Cargo metadata required (do not use --no-deps)')
    nodes = {node['id'] for node in resolve['nodes']}
    packages = {}
    for pkg in metadata['packages']:
        if pkg['id'] not in nodes:
            continue
        name = pkg['name']
        if name != 'servo' and not name.startswith('servo-'):
            continue
        if name not in paths:
            raise ValueError('unexpected Servo package: ' + name)
        if name in packages:
            raise ValueError('duplicate resolved package identity: ' + name)
        if pkg['source'] is not None or pkg['version'] != VERSION or Path(pkg['manifest_path']).resolve() != paths[name] / 'Cargo.toml':
            raise ValueError('registry, version or path mismatch: ' + name)
        packages[name] = pkg['id']
    if required - packages.keys():
        raise ValueError('required package missing from resolved graph: ' + ', '.join(sorted(required - packages.keys())))
    return packages


class Tests(unittest.TestCase):
    def fixture(self, root):
        lines = ['[workspace.package]', 'version = "0.8.0"', '[workspace.dependencies]']
        paths = {}
        for name in sorted(REQUIRED):
            path = root / name
            path.mkdir()
            (path / 'Cargo.toml').write_text(f'[package]\nname = "{name}"\nversion.workspace = true\n', encoding='utf-8')
            lines.append(f'{name} = {{ path = "{name}" }}')
            paths[name] = path
        (root / 'Cargo.toml').write_text('\n'.join(lines) + '\n', encoding='utf-8')
        packages = [dict(id=name, name=name, source=None, version=VERSION, manifest_path=str(path / 'Cargo.toml')) for name, path in paths.items()]
        metadata = dict(packages=packages, resolve=dict(nodes=[dict(id=p['id']) for p in packages]))
        return paths, metadata

    def test_config_and_complete_local_graph(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d).resolve()
            expected, metadata = self.fixture(root)
            paths = package_paths(root)
            self.assertEqual(paths, expected)
            config = tomllib.loads(render_config(paths))
            self.assertEqual(config['patch']['crates-io']['servo']['path'], paths['servo'].as_posix())
            self.assertEqual(set(verify_graph(metadata, paths)), REQUIRED)

    def test_registry_duplicate_and_missing_rejected(self):
        with tempfile.TemporaryDirectory() as d:
            paths, metadata = self.fixture(Path(d).resolve())
            pkg = metadata['packages'][0]
            pkg['source'] = 'registry+https://example.invalid/index'
            with self.assertRaises(ValueError): verify_graph(metadata, paths)
            pkg['source'] = None
            duplicate = dict(pkg, id='duplicate')
            metadata['packages'].append(duplicate)
            metadata['resolve']['nodes'].append(dict(id='duplicate'))
            with self.assertRaises(ValueError): verify_graph(metadata, paths)
            metadata['packages'].pop()
            metadata['resolve']['nodes'] = metadata['resolve']['nodes'][1:-1]
            with self.assertRaises(ValueError): verify_graph(metadata, paths)

    def test_frontend_without_devtools_still_verifies_all_resolved_identities(self):
        with tempfile.TemporaryDirectory() as d:
            paths, metadata = self.fixture(Path(d).resolve())
            metadata['resolve']['nodes'] = [node for node in metadata['resolve']['nodes']
                                             if node['id'] != 'servo-devtools']
            with self.assertRaises(ValueError):
                verify_graph(metadata, paths)
            self.assertEqual(set(verify_graph(metadata, paths, REQUIRED - {'servo-devtools'})),
                             REQUIRED - {'servo-devtools'})
            metadata['resolve']['nodes'].append(dict(id='servo-devtools'))
            next(pkg for pkg in metadata['packages'] if pkg['name'] == 'servo-devtools')['source'] = 'registry+https://example.invalid/index'
            with self.assertRaises(ValueError):
                verify_graph(metadata, paths, REQUIRED - {'servo-devtools'})

    def test_source_escape_rejected(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d).resolve()
            self.fixture(root)
            file = root / 'Cargo.toml'
            file.write_text(file.read_text().replace('path = "servo"', 'path = ".."'), encoding='utf-8')
            with self.assertRaises(ValueError): package_paths(root)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--source', type=Path)
    p.add_argument('--config', type=Path, help='new Cargo config file in a directory, such as .cargo/servo.toml')
    p.add_argument('--metadata', type=Path, help='full cargo metadata JSON from the configured candidate build')
    p.add_argument('--frontend-without-devtools', action='store_true', help='DevTools may be absent; if present its local identity is still mandatory')
    p.add_argument('--self-test', action='store_true')
    a = p.parse_args()
    if a.self_test:
        return int(not unittest.TextTestRunner(verbosity=2).run(unittest.defaultTestLoader.loadTestsFromTestCase(Tests)).wasSuccessful())
    if not a.source or not (a.config or a.metadata):
        p.error('--source and at least one of --config or --metadata required')
    source = a.source.resolve(strict=True)
    if subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=source, text=True).strip() != PIN:
        raise ValueError('checkout revision mismatch')
    paths = package_paths(source)
    if a.metadata:
        required = REQUIRED - {'servo-devtools'} if a.frontend_without_devtools else REQUIRED
        resolved = verify_graph(json.loads(a.metadata.read_text(encoding='utf-8-sig')), paths, required)
        print(f'{len(resolved)} resolved Servo package identities verified')
    if a.config:
        parent = a.config.resolve().parent
        if parent == parent.parent:
            p.error('place the Cargo config inside a directory instead of directly at the drive root')
        with a.config.open('x', encoding='utf-8', newline='\n') as file:
            file.write(render_config(paths))
        print(f'{len(paths)} local package overrides written; resolve metadata before building')
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
