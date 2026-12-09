#!/usr/bin/env python3
# SPDX-License-Identifier: MPL-2.0
"""Exercise the WPT evidence pipeline with a synthetic runner, not a browser."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

SCRIPTS = Path(__file__).resolve().parent
MACH = '''import json, pathlib, sys
args = sys.argv
include = pathlib.Path(args[args.index('--include-file')+1]).read_text().splitlines()
binary = pathlib.Path(args[args.index('--bin')+1]).read_bytes()
out = pathlib.Path(args[args.index('--log-wptreport')+1])
rows = [{'test':t,'status':'FAIL' if t=='/b.html' and binary==b'baseline' else 'OK'} for t in include]
out.write_text(json.dumps({'run_info':{'revision':'synthetic-wpt','os':'synthetic','product':'servo-fixture'},'results':rows}))
print('Synthetic runner; not a Servo browser.')
raise SystemExit(int(any(r['status']=='FAIL' for r in rows)))
'''


def invoke(script, *args, expected=0):
    proc = subprocess.run([sys.executable, str(SCRIPTS/script), *map(str,args)], capture_output=True, text=True, timeout=30)
    if proc.returncode != expected:
        raise AssertionError(f'{script}: expected {expected}, got {proc.returncode}\n{proc.stdout}\n{proc.stderr}')
    return proc


class Tests(unittest.TestCase):
    def test_plan_run_aggregate_compare_and_tamper_rejection(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            checkout = root/'checkout'; checkout.mkdir()
            (checkout/'mach').write_text(MACH, encoding='utf-8')
            subprocess.run(['git','init','-q',str(checkout)],check=True)
            subprocess.run(['git','add','mach'],cwd=checkout,check=True)
            subprocess.run(['git','-c','user.name=Synthetic','-c','user.email=test@example.invalid','commit','-qm','fixture'],cwd=checkout,check=True)
            revision = subprocess.check_output(['git','rev-parse','HEAD'],cwd=checkout,text=True).strip()
            listing = root/'listing.json'
            listing.write_text(json.dumps({'':{'testharness':{
                '/a.html?case=1':{'disabled':False},'/b.html':{'disabled':False},
                '/c.html':{'disabled':False},'/disabled.html':{'disabled':True}}}}),encoding='utf-8')
            plan = root/'plan'
            invoke('wpt-shards.py','plan','--listing',listing,'--revision','synthetic-wpt','--shards',2,'--output-dir',plan)
            reports, receipts = {}, {}
            for label in ('baseline','candidate'):
                binary = root/f'{label}.exe'; binary.write_bytes(label.encode())
                outputs = []
                for index in (1,2):
                    out = root/f'{label}-{index}'
                    invoke('run-wpt-shard.py','--source',checkout,'--revision',revision,'--binary',binary,
                           '--plan',plan/'plan.json','--shard',index,'--output',out,'--timeout',20)
                    outputs.append(out)
                receipts[label] = outputs
                reports[label] = root/f'{label}.json'
                invoke('aggregate-wpt-evidence.py','--plan',plan/'plan.json','--shard-dir',outputs[1],
                       '--shard-dir',outputs[0],'--output',reports[label])
                merged = json.loads(reports[label].read_text())
                self.assertTrue(merged['coverage']['complete'])
                self.assertEqual(merged['coverage']['planned'],3)
                self.assertEqual(merged['coverage']['disabled_at_listing'],1)
            result = root/'comparison.json'
            invoke('compare-wpt.py','--baseline',reports['baseline'],'--candidate',reports['candidate'],'--output',result)
            comparison = json.loads(result.read_text())
            self.assertEqual(comparison['categories'],{'improvement':1,'unchanged':2})
            self.assertEqual(comparison['changes'][0]['test'],'/b.html')
            # Even valid receipts from different binaries cannot be mixed.
            failed = root/'mixed.json'
            invoke('aggregate-wpt-evidence.py','--plan',plan/'plan.json','--shard-dir',receipts['baseline'][0],
                   '--shard-dir',receipts['candidate'][1],'--output',failed,expected=1)
            self.assertFalse(failed.exists())
            # A modified report is rejected before writing a merged artifact.
            report = receipts['baseline'][0]/'report.json'
            report.write_bytes(report.read_bytes()+b' ')
            failed = root/'tampered.json'
            invoke('aggregate-wpt-evidence.py','--plan',plan/'plan.json','--shard-dir',receipts['baseline'][0],
                   '--shard-dir',receipts['baseline'][1],'--output',failed,expected=1)
            self.assertFalse(failed.exists())


if __name__ == '__main__':
    raise SystemExit(not unittest.TextTestRunner(verbosity=2).run(unittest.defaultTestLoader.loadTestsFromTestCase(Tests)).wasSuccessful())
