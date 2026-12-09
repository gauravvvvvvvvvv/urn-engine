#!/usr/bin/env python3
# SPDX-License-Identifier: MPL-2.0
"""Aggregate WPT reports only after validating each shard's runner evidence."""
import argparse
import hashlib
import importlib.util
import json
from pathlib import Path
import tempfile
import unittest

spec = importlib.util.spec_from_file_location('shards', Path(__file__).with_name('wpt-shards.py'))
shards = importlib.util.module_from_spec(spec)
spec.loader.exec_module(shards)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def read_file(path):
    if path.is_symlink() or not path.is_file():
        raise ValueError('expected regular evidence file: '+path.name)
    return path.read_bytes()


def parse(data):
    return json.loads(data.decode('utf-8-sig'), object_pairs_hook=shards.strict_object)


def check(plan_path, directories):
    raw = read_file(plan_path)
    plan = parse(raw)
    if plan.get('format') != 1 or len(directories) != len(plan['shards']):
        raise ValueError('invalid plan or shard directory count')
    reports, receipts = {}, {}
    identity = None
    for directory in directories:
        receipt_raw = read_file(directory/'evidence.json')
        receipt = parse(receipt_raw)
        index = receipt.get('shard')
        if type(index) is not int or not 1 <= index <= len(directories) or index in reports:
            raise ValueError('duplicate or invalid shard index')
        if receipt.get('plan_sha256') != digest(raw):
            raise ValueError('plan digest mismatch')
        if not all(receipt.get(key) is True for key in (
                'usable_for_comparison', 'coverage_complete', 'source_unchanged',
                'binary_unchanged', 'plan_unchanged', 'include_unchanged')):
            raise ValueError('runner did not attest complete unchanged execution')
        if receipt.get('timed_out') is not False or type(receipt.get('exit_code')) is not int or receipt['exit_code'] not in (0,1):
            raise ValueError('unsuitable runner exit')
        current = (receipt.get('source_revision'), receipt.get('binary_sha256'))
        if not all(isinstance(v,str) and len(v)==n and all(c in '0123456789abcdef' for c in v)
                   for v,n in zip(current,(40,64))):
            raise ValueError('invalid source or binary identity')
        if identity is None: identity = current
        if current != identity: raise ValueError('mixed source revision or browser binary')
        expected = ('\n'.join(plan['shards'][index-1])+'\n').encode('utf-8')
        include = read_file(directory/'include.txt')
        if include != expected or digest(include) != receipt.get('include_sha256') or receipt.get('planned_tests') != len(plan['shards'][index-1]):
            raise ValueError('include file differs from plan')
        report = read_file(directory/'report.json')
        if digest(report) != receipt.get('report_sha256'):
            raise ValueError('report digest mismatch')
        # Stream the log hash; real runner logs may be large.
        log = directory/'runner.log'
        if log.is_symlink() or not log.is_file(): raise ValueError('missing runner log')
        with log.open('rb') as stream:
            if hashlib.file_digest(stream,'sha256').hexdigest() != receipt.get('runner_log_sha256'):
                raise ValueError('runner log digest mismatch')
        reports[index] = parse(report)
        receipts[index] = digest(receipt_raw)
    merged = shards.aggregate(plan, [reports[i] for i in range(1,len(directories)+1)])
    if not merged['coverage']['complete']:
        raise ValueError('actual report coverage is incomplete')
    merged['execution_provenance'] = {'source_revision':identity[0], 'binary_sha256':identity[1],
        'plan_sha256':digest(raw), 'receipt_sha256':[receipts[i] for i in range(1,len(directories)+1)],
        'scope':'local evidence consistency only; not independently signed build or execution attestation'}
    return merged


class Tests(unittest.TestCase):
    def fixture(self, root):
        plan = root/'plan.json'
        data = {'format':1,'revision':'wpt-r','disabled':[],'shards':[['/a.html'],['/b.html']]}
        shards.write(plan,data)
        dirs=[]
        for i, ids in enumerate(data['shards'],1):
            d=root/str(i); d.mkdir(); dirs.append(d)
            include=('\n'.join(ids)+'\n').encode()
            (d/'include.txt').write_bytes(include)
            report=json.dumps({'run_info':{'revision':'wpt-r','os':'win'},'results':[{'test':ids[0],'status':'FAIL' if i==2 else 'OK'}]}).encode()
            (d/'report.json').write_bytes(report); (d/'runner.log').write_bytes(b'synthetic')
            shards.write(d/'evidence.json',dict(shard=i,plan_sha256=digest(plan.read_bytes()),
                usable_for_comparison=True,coverage_complete=True,source_unchanged=True,binary_unchanged=True,
                plan_unchanged=True,include_unchanged=True,timed_out=False,exit_code=1,
                source_revision='1'*40,binary_sha256='2'*64,include_sha256=digest(include),planned_tests=1,
                report_sha256=digest(report),runner_log_sha256=digest(b'synthetic')))
        return plan,dirs

    def edit(self, directory, **updates):
        path=directory/'evidence.json'; data=parse(path.read_bytes()); data.update(updates)
        path.write_text(json.dumps(data),encoding='utf-8')

    def test_complete_order_independent_and_failure_preserved(self):
        with tempfile.TemporaryDirectory() as tmp:
            plan,dirs=self.fixture(Path(tmp)); result=check(plan,dirs[::-1])
            self.assertTrue(result['coverage']['complete'])
            self.assertEqual([r['status'] for r in result['results']],['OK','FAIL'])
            self.assertEqual(result['execution_provenance']['binary_sha256'],'2'*64)

    def test_mixed_binary_and_duplicate_shard_rejected(self):
        with tempfile.TemporaryDirectory() as tmp:
            plan,dirs=self.fixture(Path(tmp)); self.edit(dirs[1],binary_sha256='3'*64)
            with self.assertRaises(ValueError): check(plan,dirs)
            with self.assertRaises(ValueError): check(plan,[dirs[0],dirs[0]])

    def test_tampered_report_and_unusable_receipt_rejected(self):
        with tempfile.TemporaryDirectory() as tmp:
            plan,dirs=self.fixture(Path(tmp)); report=dirs[0]/'report.json'; report.write_bytes(report.read_bytes()+b' ')
            with self.assertRaises(ValueError): check(plan,dirs)
            self.edit(dirs[0],report_sha256=digest(report.read_bytes()),usable_for_comparison=False)
            with self.assertRaises(ValueError): check(plan,dirs)

    def test_valid_digest_does_not_override_actual_coverage(self):
        with tempfile.TemporaryDirectory() as tmp:
            plan,dirs=self.fixture(Path(tmp)); report=dirs[0]/'report.json'; data=parse(report.read_bytes()); data['results']=[]
            report.write_text(json.dumps(data),encoding='utf-8'); self.edit(dirs[0],report_sha256=digest(report.read_bytes()))
            with self.assertRaises(ValueError): check(plan,dirs)


def main():
    p=argparse.ArgumentParser(description=__doc__); p.add_argument('--self-test',action='store_true')
    p.add_argument('--plan',type=Path); p.add_argument('--shard-dir',type=Path,action='append'); p.add_argument('--output',type=Path)
    a=p.parse_args()
    if a.self_test: return int(not unittest.TextTestRunner(verbosity=2).run(unittest.defaultTestLoader.loadTestsFromTestCase(Tests)).wasSuccessful())
    if not all((a.plan,a.shard_dir,a.output)): p.error('plan, shard directories and output required')
    shards.write(a.output,check(a.plan,a.shard_dir)); print('Verified local shard evidence and exact coverage; not a pass-rate claim.')
    return 0


if __name__=='__main__': raise SystemExit(main())
