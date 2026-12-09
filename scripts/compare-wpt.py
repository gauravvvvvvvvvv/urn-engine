#!/usr/bin/env python3
# SPDX-License-Identifier: MPL-2.0
"""Compare actual test/subtest statuses from matched WPT JSON reports."""
import argparse
import collections
import json
import unittest
from pathlib import Path

PASS={'PASS','OK'}
MISSING={'SKIP','NOTRUN','NOT_RUN','SKIPPED'}
FAIL={'FAIL','ERROR','TIMEOUT','CRASH','PRECONDITION_FAILED','ASSERT','EXTERNAL-TIMEOUT','INTERNAL-ERROR'}


def records(report):
    out={}
    def add(key,status):
        if key in out:raise ValueError(f'duplicate WPT result: {key!r}; compare individual runs')
        if status not in PASS|MISSING|FAIL:raise ValueError(f'unrecognized WPT status: {status!r}')
        out[key]=status
    for test in report['results']:
        path=test['test']
        if not isinstance(path,str) or not path.startswith('/'):raise ValueError('invalid WPT test path')
        add((path,None),test['status'])
        for sub in test.get('subtests',[]):
            name=sub['name']
            if not isinstance(name,str):raise ValueError('invalid WPT subtest name')
            add((path,name),sub['status'])
    if not out:raise ValueError('empty report')
    return out


def compare(a,b):
    ar,br=a['run_info'],b['run_info']
    for name in ('revision','os'):
        if not ar.get(name) or ar[name]!=br.get(name):raise ValueError('reports require identical recorded '+name)
    x,y=records(a),records(b)
    counts=collections.Counter();changes=[]
    for path,sub in sorted(x.keys()|y.keys(),key=lambda k:(k[0],k[1] is not None,k[1] or '')):
        before,after=x.get((path,sub)),y.get((path,sub))
        if before is None:category='candidate_only'
        elif after is None:category='baseline_only'
        elif before in MISSING or after in MISSING:category='not_comparable'
        elif before in PASS and after in FAIL:category='regression'
        elif before in FAIL and after in PASS:category='improvement'
        elif before==after:category='unchanged'
        else:category='status_changed'
        counts[category]+=1
        if category!='unchanged':changes.append(dict(test=path,subtest=sub,baseline=before,candidate=after,category=category))
    return dict(scope='single matched WPT report pair; not a flake-adjusted conformance certification',
                revision=ar['revision'],os=ar['os'],baseline_run_info=ar,candidate_run_info=br,
                baseline_records=len(x),candidate_records=len(y),categories=dict(sorted(counts.items())),changes=changes)


class Tests(unittest.TestCase):
    def test_actual_status_not_expected(self):
        info={'revision':'test-revision','os':'win'}
        a={'run_info':info,'results':[{'test':'/a','status':'OK','subtests':[{'name':'x','status':'PASS'}]},{'test':'/b','status':'FAIL'},{'test':'/c','status':'PASS'}]}
        b={'run_info':info,'results':[{'test':'/a','status':'OK','subtests':[{'name':'x','status':'FAIL','expected':'FAIL'}]},{'test':'/b','status':'PASS'},{'test':'/d','status':'SKIP'}]}
        r=compare(a,b)
        self.assertEqual(r['categories'],{'baseline_only':1,'candidate_only':1,'improvement':1,'regression':1,'unchanged':1})
        self.assertEqual(next(v for v in r['changes'] if v['category']=='regression')['subtest'],'x')

    def test_skip_mismatch_duplicate(self):
        a={'run_info':{'revision':'r','os':'win'},'results':[{'test':'/a','status':'PASS'}]}
        b={'run_info':a['run_info'],'results':[{'test':'/a','status':'SKIP'}]}
        self.assertEqual(compare(a,b)['categories'],{'not_comparable':1})
        with self.assertRaises(ValueError):compare(a,{**b,'run_info':{'revision':'r2','os':'win'}})
        with self.assertRaises(ValueError):compare(a,{**b,'results':b['results']*2})


def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--baseline',type=Path);p.add_argument('--candidate',type=Path);p.add_argument('--output',type=Path);p.add_argument('--self-test',action='store_true');args=p.parse_args()
    if args.self_test:return 0 if unittest.TextTestRunner(verbosity=2).run(unittest.defaultTestLoader.loadTestsFromTestCase(Tests)).wasSuccessful() else 1
    if not all((args.baseline,args.candidate,args.output)):p.error('--baseline, --candidate, --output required')
    r=compare(*(json.loads(f.read_text(encoding='utf-8-sig')) for f in (args.baseline,args.candidate)))
    with args.output.open('x',encoding='utf-8') as f:json.dump(r,f,indent=2);f.write('\n')
    print(r['categories'])
    return int(any(r['categories'].get(key,0) for key in ('regression','baseline_only','candidate_only','not_comparable','status_changed')))

if __name__=='__main__':raise SystemExit(main())
