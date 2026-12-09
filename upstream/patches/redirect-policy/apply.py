#!/usr/bin/env python3
# SPDX-License-Identifier: MPL-2.0
"""Guarded local Servo 0.8.0 adaptation. Python 3.11+. No downloads or builds."""
import argparse
import copy
import hashlib
import os
import re
from pathlib import Path, PurePosixPath
import shutil
import subprocess
import sys
import tarfile
import tempfile
import tomllib

HERE = Path(__file__).resolve().parent
VERSION = '0.8.0'
REV = '4e136d8ef31b7c4748fbfac606ca463f3efd7537'
CHECKSUM = 'e274e25650db0dacd2a290d13f51effd12735c17d5448403c2c77fea530e034d'
VENDOR = 'upstream/vendor/servo-net-0.8.0'
REGISTRY = 'registry+https://github.com/rust-lang/crates.io-index'
METHOD = '''    /// Use only with the pinned Servo current-URL interception patch.
    /// Unlike the legacy API, this receives the actual URL of every redirect hop.
    pub fn allows_fetch_current(&self, current_url: &Url, is_redirect: bool) -> bool {
        if is_redirect {
            matches!(current_url.scheme(), "http" | "https") && self.allows_url(current_url)
        } else {
            self.allows_fetch(current_url, false)
        }
    }

'''

def require(ok, message):
    if not ok:
        raise RuntimeError(message)

def replace_once(s, old, new):
    require(s.count(old) == 1, f'Expected one anchor {old!r}; review local changes')
    return s.replace(old, new, 1)

def text(data):
    return data.decode('utf-8').replace('\r\n', '\n')

def encode(s, old):
    return (s.replace('\n', '\r\n') if b'\r\n' in old else s).encode('utf-8')

def archive_path(explicit):
    home = Path(os.environ.get('CARGO_HOME', str(Path.home() / '.cargo')))
    choices = [Path(explicit).expanduser()] if explicit else sorted(
        (home / 'registry' / 'cache').glob('*/servo-net-0.8.0.crate'))
    for path in choices:
        if path.is_file() and hashlib.sha256(path.read_bytes()).hexdigest() == CHECKSUM:
            return path
    raise RuntimeError('No verified cached servo-net-0.8.0.crate; provide --archive')

def extract(archive, dest):
    with tarfile.open(archive, 'r:gz') as tar:
        for member in tar:
            parts = PurePosixPath(member.name).parts
            require(parts and parts[0] == 'servo-net-0.8.0' and
                    not any(p in ('.', '..') or ':' in p or '\\' in p for p in parts),
                    'Unexpected archive path')
            path = dest.joinpath(*parts[1:])
            if member.isdir():
                path.mkdir(parents=True, exist_ok=True)
            else:
                require(member.isfile(), 'Unexpected non-regular archive member')
                path.parent.mkdir(parents=True, exist_ok=True)
                with tar.extractfile(member) as src, path.open('xb') as dst:
                    shutil.copyfileobj(src, dst)

def manifest_patch(s):
    parsed = tomllib.loads(s)
    require('workspace' in parsed, 'Not a workspace')
    require('servo-net' not in parsed.get('patch', {}).get('crates-io', {}),
            'Existing override; manual review required')
    if VENDOR not in parsed['workspace'].get('exclude', []):
        require('exclude' not in parsed['workspace'], 'Add vendor path to existing workspace exclude array, then rerun')
        s = replace_once(s, '[workspace]\n', '[workspace]\nexclude = ["' + VENDOR + '"]\n')
    entry = f'servo-net = {{ path = "{VENDOR}" }}\n'
    if 'crates-io' in parsed.get('patch', {}):
        s = replace_once(s, '[patch.crates-io]\n', '[patch.crates-io]\n' + entry)
    else:
        s = s.rstrip() + '\n\n[patch.crates-io]\n' + entry
    tomllib.loads(s)
    return s

def rewrite_lock_source(data):
    # Preserve the existing resolution. A unique same-version patch changes
    # only the source identity of servo-net.
    s = text(data)
    blocks = s.split('[[package]]')
    matches = [i for i, block in enumerate(blocks[1:], 1)
               if re.search(r'^name = "servo-net"$', block, re.M)]
    require(len(matches) == 1, 'Ambiguous servo-net lock entry')
    index = matches[0]
    block = blocks[index]
    block = replace_once(block, f'source = "{REGISTRY}"\n', '')
    block = replace_once(block, f'checksum = "{CHECKSUM}"\n', '')
    blocks[index] = block
    result = encode('[[package]]'.join(blocks), data)
    verify_lock(tomllib.loads(s), tomllib.loads(text(result)))
    return result


def packages(lock):
    return sorted(lock['package'], key=lambda p: (p['name'], p['version'], p.get('source', '')))

def verify_lock(before, after):
    expected = copy.deepcopy(before)
    entries = [p for p in expected['package'] if p['name'] == 'servo-net']
    require(len(entries) == 1, 'Ambiguous servo-net')
    entries[0].pop('source', None)
    entries[0].pop('checksum', None)
    require(packages(expected) == packages(after), 'Unrelated Cargo package changes; refusing')
    require({k:v for k,v in expected.items() if k != 'package'} ==
            {k:v for k,v in after.items() if k != 'package'}, 'Unexpected lock metadata change')

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--repo', required=True, type=Path)
    parser.add_argument('--archive')
    parser.add_argument('--apply', action='store_true')
    args = parser.parse_args()
    root = args.repo.resolve()
    pin = tomllib.loads((root / 'upstream/servo.lock').read_text(encoding='utf-8'))
    require(pin.get('revision') == REV, 'Servo pin differs; review the adaptation')
    manifest = root / 'Cargo.toml'
    lock = root / 'Cargo.lock'
    api = root / 'crates/urn-engine/src/api.rs'
    backend = root / 'crates/urn-engine/src/servo_backend.rs'
    test = root / 'crates/urn-engine/tests/redirect_policy.rs'
    vendor = root / VENDOR
    tracked = [manifest, lock, api, backend, test]
    original = {p: p.read_bytes() if p.exists() else None for p in tracked}
    require(all(original[p] is not None for p in tracked[:-1]), 'Missing source file')
    require(not test.exists() and not vendor.exists(), 'Existing patch detected; manual review required')
    before = tomllib.loads(text(original[lock]))
    entries = [p for p in before['package'] if p['name'] == 'servo-net']
    require(len(entries) == 1 and entries[0]['version'] == VERSION and
            entries[0].get('checksum') == CHECKSUM and entries[0].get('source') == REGISTRY,
            'Unexpected Cargo pin')
    api_text = text(original[api])
    require('pub fn allows_fetch_current(' not in api_text, 'Already applied')
    anchor = '    /// Servo v0.8.0 reports the original URL again for redirect hops.'
    changed = {
        manifest: encode(manifest_patch(text(original[manifest])), original[manifest]),
        lock: rewrite_lock_source(original[lock]),
        api: encode(replace_once(api_text, anchor, METHOD + anchor), original[api]),
        backend: encode(replace_once(text(original[backend]),
                       'policy.allows_fetch(url, request.is_redirect)',
                       'policy.allows_fetch_current(url, request.is_redirect)'), original[backend]),
        test: (HERE / 'redirect_policy.rs').read_bytes(),
    }
    archive = archive_path(args.archive)
    with tempfile.TemporaryDirectory(prefix='urn-servo-net-') as temp:
        stage = Path(temp) / 'servo-net'
        stage.mkdir()
        extract(archive, stage)
        crate = tomllib.loads((stage / 'Cargo.toml').read_text(encoding='utf-8'))['package']
        require(crate['name'] == 'servo-net' and crate['version'] == VERSION, 'Invalid crate manifest')
        interceptor = stage / 'request_interceptor.rs'
        data = interceptor.read_bytes()
        interceptor.write_bytes(encode(replace_once(text(data), 'url: request.url(),',
                                                    'url: request.current_url(),'), data))
        print('Verified source archive and all patch anchors.')
        if not args.apply:
            print('Preflight only: no changes made.')
            return
        require(all((p.read_bytes() if p.exists() else None) == value for p,value in original.items()),
                'Working tree changed during preflight')
        backup = Path(tempfile.mkdtemp(prefix='urn-redirect-backup-'))
        for p, value in original.items():
            if value is not None:
                dest = backup / p.relative_to(root)
                dest.parent.mkdir(parents=True, exist_ok=True)
                dest.write_bytes(value)
        created = False
        try:
            vendor.parent.mkdir(parents=True, exist_ok=True)
            vendor.mkdir()
            created = True
            shutil.copytree(stage, vendor, dirs_exist_ok=True)
            for p, value in changed.items():
                p.parent.mkdir(parents=True, exist_ok=True)
                p.write_bytes(value)
            # Validate Cargo's actual resolution without changing any pinned dependency.
            result = subprocess.run(
                ['cargo', 'metadata', '--locked', '--offline', '--format-version', '1',
                 '--filter-platform', 'x86_64-pc-windows-msvc'],
                cwd=root, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True,
                encoding='utf-8', errors='replace')
            require(result.returncode == 0,
                    'Cargo rejected the preserved lockfile: ' + result.stderr.strip())
            verify_lock(before, tomllib.loads(lock.read_text(encoding='utf-8')))
            require(lock.read_bytes() == changed[lock], 'Cargo modified the locked resolution')
        except BaseException:
            for p, value in original.items():
                if value is None:
                    p.unlink(missing_ok=True)
                else:
                    p.write_bytes(value)
            if created:
                shutil.rmtree(vendor)
            print(f'Rolled back. Backup: {backup}', file=sys.stderr)
            raise
        print(f'Applied. Backup: {backup}. Run the existing initialized integration tests.')

if __name__ == '__main__':
    try:
        main()
    except Exception as error:
        print(f'ERROR: {error}', file=sys.stderr)
        sys.exit(1)
