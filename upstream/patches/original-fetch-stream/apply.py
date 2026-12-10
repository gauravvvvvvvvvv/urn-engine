#!/usr/bin/env python3
# SPDX-License-Identifier: MPL-2.0
"""Exact-source preflight for the experimental original-fetch adapter."""
import argparse
import difflib
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile
import unittest

PIN = '4e136d8ef31b7c4748fbfac606ca463f3efd7537'
EXISTING = {'lib.rs', 'resource_thread.rs', 'request_interceptor.rs', 'http_loader.rs'}
NEW = 'urn_original_stream.rs'


def blob(data):
    return hashlib.sha1(b'blob '+str(len(data)).encode()+b'\0'+data).hexdigest()


def patch_text(root, manifest):
    if manifest.get('revision') != PIN or manifest.get('package') != 'servo-net':
        raise ValueError('unexpected manifest revision/package')
    specs = manifest['files']
    if len(specs)!=len(EXISTING) or {s['path'] for s in specs}!=EXISTING or manifest['new_file']['path']!=NEW:
        raise ValueError('unexpected patch paths')
    net = root/'components/net'
    if net.resolve()!=net or not net.is_dir(): raise ValueError('unexpected source directory')
    parts=[]
    for spec in specs:
        path=net/spec['path']
        if path.resolve()!=path or not path.is_file(): raise ValueError('unexpected source path')
        before=path.read_bytes()
        if blob(before)!=spec['upstream_blob']: raise ValueError('unreviewed source blob: '+spec['path'])
        old=before.decode('utf-8'); new=old
        for a,b in spec['replacements']:
            if not a or a==b or new.count(a)!=1: raise ValueError('missing or ambiguous anchor')
            new=new.replace(a,b,1)
        if not old.endswith('\n') or not new.endswith('\n'): raise ValueError('expected LF-terminated source')
        rel='components/net/'+spec['path']
        parts.extend(difflib.unified_diff(old.splitlines(True),new.splitlines(True),'a/'+rel,'b/'+rel))
    path=net/NEW
    if path.exists() or path.is_symlink(): raise ValueError('new source already exists')
    source=manifest['new_file']['content']
    if not source.endswith('\n'): raise ValueError('expected LF-terminated new source')
    parts.extend(difflib.unified_diff([],source.splitlines(True),'/dev/null','b/components/net/'+NEW))
    return ''.join(parts).encode('utf-8')


def apply(root, manifest, write=False):
    diff=patch_text(root,manifest)
    git=['git','-c','core.autocrlf=false','apply']
    subprocess.run(git+['--check','-'],input=diff,cwd=root,check=True)
    if write:
        if patch_text(root,manifest)!=diff: raise ValueError('source changed after preflight')
        subprocess.run(git+['-'],input=diff,cwd=root,check=True)
    return hashlib.sha256(diff).hexdigest()


class Tests(unittest.TestCase):
    def fixture(self,root):
        net=root/'components/net';net.mkdir(parents=True)
        subprocess.run(['git','init','-q',str(root)],check=True)
        specs=[]
        for name in sorted(EXISTING):
            path=net/name;path.write_bytes(b'old anchor\n')
            specs.append(dict(path=name,upstream_blob=blob(path.read_bytes()),replacements=[['old anchor','new anchor']]))
        return net,dict(revision=PIN,package='servo-net',files=specs,new_file=dict(path=NEW,content='new module\n'))

    def test_dry_run_then_apply(self):
        with tempfile.TemporaryDirectory() as d:
            root=Path(d).resolve();net,m=self.fixture(root)
            expected=apply(root,m)
            self.assertFalse((net/NEW).exists())
            self.assertEqual(apply(root,m,True),expected)
            self.assertEqual((net/NEW).read_bytes(),b'new module\n')
            self.assertTrue(all((net/n).read_bytes()==b'new anchor\n' for n in EXISTING))
            with self.assertRaises(ValueError): apply(root,m,True)

    def test_unreviewed_source_rejected_before_any_write(self):
        with tempfile.TemporaryDirectory() as d:
            root=Path(d).resolve();net,m=self.fixture(root)
            (net/'lib.rs').write_bytes(b'local edits\n')
            with self.assertRaises(ValueError): apply(root,m,True)
            self.assertEqual((net/'resource_thread.rs').read_bytes(),b'old anchor\n')
            self.assertFalse((net/NEW).exists())


def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--source',type=Path)
    p.add_argument('--apply',action='store_true');p.add_argument('--self-test',action='store_true');a=p.parse_args()
    if a.self_test: return int(not unittest.TextTestRunner(verbosity=2).run(unittest.defaultTestLoader.loadTestsFromTestCase(Tests)).wasSuccessful())
    if not a.source: p.error('--source required')
    root=a.source.resolve(strict=True)
    if subprocess.check_output(['git','rev-parse','HEAD'],cwd=root,text=True).strip()!=PIN:
        raise ValueError('checkout revision mismatch')
    manifest=json.loads(Path(__file__).with_name('changes.json').read_text(encoding='utf-8'))
    print('Checked patch SHA256:',apply(root,manifest,a.apply))
    print('Applied' if a.apply else 'Dry run only')
    return 0


if __name__=='__main__': raise SystemExit(main())
