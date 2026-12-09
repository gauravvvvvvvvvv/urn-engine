#!/usr/bin/env python3
# SPDX-License-Identifier: MPL-2.0
"""Execute one pinned WPT shard and retain explicit run provenance."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest


def sha(path):
    with path.open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def git(root, *args):
    return subprocess.check_output(['git', *args], cwd=root, text=True).strip()


def write_json(path, data):
    with path.open('x', encoding='utf-8') as stream:
        json.dump(data, stream, indent=2, sort_keys=True)
        stream.write('\n')


def run(root, revision, binary, plan_path, index, output, timeout):
    root = root.resolve(strict=True)
    binary = binary.resolve(strict=True)
    plan_path = plan_path.resolve(strict=True)
    if not binary.is_file() or not (root/'mach').is_file():
        raise ValueError('missing WPT binary or mach entry point')
    if git(root, 'rev-parse', 'HEAD') != revision:
        raise ValueError('checkout revision mismatch')
    if git(root, 'status', '--porcelain', '--untracked-files=no'):
        raise ValueError('tracked checkout modifications; use a committed candidate worktree')
    plan = json.loads(plan_path.read_text(encoding='utf-8'))
    if plan.get('format') != 1 or not 1 <= index <= len(plan['shards']):
        raise ValueError('invalid shard index or plan')
    ids = plan['shards'][index-1]
    if not ids or any(not isinstance(t, str) or not t.startswith('/') or any(c.isspace() for c in t) for t in ids) or len(set(ids)) != len(ids):
        raise ValueError('invalid planned test IDs')
    output = output.resolve()
    output.mkdir(parents=True, exist_ok=False)
    include, report, log = output/'include.txt', output/'report.json', output/'runner.log'
    include.write_bytes(('\n'.join(ids)+'\n').encode('utf-8'))
    command = [sys.executable, str(root/'mach'), 'test-wpt', '--bin', str(binary), '--include-file', str(include), '--log-wptreport', str(report)]
    evidence = {'scope':'one selected shard, not a conformance certification', 'source_revision':revision,
                'binary_sha256':sha(binary), 'plan_sha256':sha(plan_path), 'include_sha256':sha(include),
                'shard':index, 'planned_tests':len(ids), 'command':command,
                'exit_code':None, 'timed_out':False, 'report_sha256':None, 'coverage_complete':False}
    with log.open('xb') as stream:
        try:
            result = subprocess.run(command, cwd=root, stdout=stream, stderr=subprocess.STDOUT, timeout=timeout, check=False)
            evidence['exit_code'] = result.returncode
        except subprocess.TimeoutExpired:
            evidence['timed_out'] = True
        except OSError:
            evidence['launch_failed'] = True
    evidence['binary_unchanged'] = sha(binary) == evidence['binary_sha256']
    evidence['source_unchanged'] = git(root,'rev-parse','HEAD') == revision and not git(root,'status','--porcelain','--untracked-files=no')
    evidence['plan_unchanged'] = sha(plan_path) == evidence['plan_sha256']
    evidence['include_unchanged'] = sha(include) == evidence['include_sha256']
    if report.is_file():
        evidence['report_sha256'] = sha(report)
        try:
            payload = json.loads(report.read_text(encoding='utf-8'))
            rows = payload['results']
            observed = [r['test'] for r in rows]
            statuses = {'PASS','OK','FAIL','ERROR','TIMEOUT','CRASH','PRECONDITION_FAILED','ASSERT','EXTERNAL-TIMEOUT','INTERNAL-ERROR'}
            evidence['coverage_complete'] = (len(observed) == len(set(observed)) and set(observed) == set(ids)
                and all(r['status'] in statuses for r in rows)
                and payload['run_info']['revision'] == plan['revision'] and bool(payload['run_info']['os']))
        except (KeyError, TypeError, ValueError):
            evidence['invalid_report'] = True
    # WPT may return nonzero for genuine failing tests. Retain the exit code,
    # but distinguish a completed report from a successful conformance run.
    evidence['usable_for_comparison'] = (not evidence['timed_out'] and evidence['exit_code'] in (0,1)
        and evidence['coverage_complete'] and all(evidence[k] for k in ('binary_unchanged','source_unchanged','plan_unchanged','include_unchanged')))
    evidence['runner_log_sha256'] = sha(log)
    write_json(output/'evidence.json', evidence)
    return evidence


class Tests(unittest.TestCase):
    def fixture(self, base, mode):
        root = base/'checkout'; root.mkdir()
        binary = base/'browser.exe'; binary.write_bytes(b'synthetic binary')
        plan = base/'plan.json'; write_json(plan, {'format':1,'revision':'wpt-rev','shards':[['/one.html','/two.html']]})
        source = '''import json, pathlib, sys
args=sys.argv
out=pathlib.Path(args[args.index('--log-wptreport')+1])
rows=[{'test':'/one.html','status':'OK'},{'test':'/two.html','status':'FAIL'}]
MODE
out.write_text(json.dumps({'run_info':{'revision':'wpt-rev','os':'win'},'results':rows}))
raise SystemExit(1)
'''.replace('MODE', {'complete':'pass','missing':'rows.pop()','mutate':"pathlib.Path(args[args.index('--bin')+1]).write_bytes(b'changed')"}[mode])
        (root/'mach').write_text(source, encoding='utf-8')
        subprocess.run(['git','init','-q',str(root)], check=True)
        subprocess.run(['git','add','mach'], cwd=root, check=True)
        subprocess.run(['git','-c','user.name=Synthetic','-c','user.email=test@example.invalid','commit','-qm','fixture'], cwd=root, check=True)
        return root,git(root,'rev-parse','HEAD'),binary,plan,1,base/'out',10

    def test_complete_failure_report_is_retained_not_called_pass(self):
        with tempfile.TemporaryDirectory() as d:
            args=self.fixture(Path(d),'complete'); result=run(*args)
            self.assertTrue(result['usable_for_comparison']); self.assertEqual(result['exit_code'],1)
            self.assertEqual(result['report_sha256'],sha(args[-2]/'report.json'))

    def test_incomplete_or_mutated_binary_rejected(self):
        for mode in ('missing','mutate'):
            with tempfile.TemporaryDirectory() as d:
                args=self.fixture(Path(d),mode); result=run(*args)
                self.assertFalse(result['usable_for_comparison'])
                self.assertTrue((args[-2]/'evidence.json').is_file())

    def test_wrong_revision_and_dirty_checkout_fail_before_launch(self):
        with tempfile.TemporaryDirectory() as d:
            args=self.fixture(Path(d),'complete')
            with self.assertRaises(ValueError): run(args[0],'wrong',*args[2:])
            (args[0]/'mach').write_text('changed',encoding='utf-8')
            with self.assertRaises(ValueError): run(*args)
            self.assertFalse(args[-2].exists())


def main():
    p=argparse.ArgumentParser(description=__doc__); p.add_argument('--self-test',action='store_true')
    for name in ('source','binary','plan','output'): p.add_argument('--'+name,type=Path)
    p.add_argument('--revision'); p.add_argument('--shard',type=int); p.add_argument('--timeout',type=int,default=7200)
    a=p.parse_args()
    if a.self_test: return int(not unittest.TextTestRunner(verbosity=2).run(unittest.defaultTestLoader.loadTestsFromTestCase(Tests)).wasSuccessful())
    if not all((a.source,a.binary,a.plan,a.output,a.revision,a.shard)) or not 1<=a.timeout<=86400: p.error('source, revision, binary, plan, shard, output and valid timeout required')
    result=run(a.source,a.revision,a.binary,a.plan,a.shard,a.output,a.timeout)
    print('Usable for comparison:',result['usable_for_comparison']); print('WPT exit code:',result['exit_code'])
    return int(not result['usable_for_comparison'])


if __name__=='__main__': raise SystemExit(main())
