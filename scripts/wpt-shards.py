#!/usr/bin/env python3
# SPDX-License-Identifier: MPL-2.0
"""Plan explicit WPT shards and validate exact execution coverage before comparison."""
import argparse
import hashlib
import json
from pathlib import Path
import tempfile
import unittest

COMPLETE = {'PASS', 'OK', 'FAIL', 'ERROR', 'TIMEOUT', 'CRASH', 'PRECONDITION_FAILED', 'ASSERT', 'EXTERNAL-TIMEOUT', 'INTERNAL-ERROR'}
MISSING = {'SKIP', 'NOTRUN', 'NOT_RUN', 'SKIPPED'}


def strict_object(pairs):
    obj = {}
    for key, value in pairs:
        if key in obj: raise ValueError('duplicate JSON key')
        obj[key] = value
    return obj


def read(path):
    return json.loads(path.read_text(encoding='utf-8-sig'), object_pairs_hook=strict_object)


def write(path, value):
    with path.open('x', encoding='utf-8') as stream:
        json.dump(value, stream, indent=2, sort_keys=True)
        stream.write('\n')


def valid_id(value):
    return isinstance(value, str) and value.startswith('/') and not any(c.isspace() or ord(c)<32 for c in value)


def plan(listing, count, revision, list_sha256):
    if not isinstance(listing, dict) or len(listing) != 1:
        raise ValueError('select exactly one WPT subsuite per plan')
    subsuite, types = next(iter(listing.items()))
    if not isinstance(types, dict): raise ValueError('invalid test listing')
    enabled, disabled, seen = [], [], set()
    for kind, entries in types.items():
        if not isinstance(entries, dict): raise ValueError('invalid test type listing')
        for test, metadata in entries.items():
            if not valid_id(test) or test in seen or not isinstance(metadata, dict) or type(metadata.get('disabled')) is not bool:
                raise ValueError('invalid or duplicate test ID/metadata')
            seen.add(test)
            (disabled if metadata['disabled'] else enabled).append(test)
    if not revision or not 1 <= count <= min(len(enabled), 256):
        raise ValueError('invalid revision or shard count')
    enabled.sort()
    return {'format':1, 'revision':revision, 'listing_sha256':list_sha256, 'subsuite':subsuite,
            'disabled':sorted(disabled), 'shards':[enabled[i::count] for i in range(count)]}


def aggregate(spec, reports):
    if spec.get('format') != 1 or not isinstance(spec.get('shards'), list) or len(reports) != len(spec['shards']):
        raise ValueError('invalid plan or report count')
    all_ids = set()
    merged, missing, unexpected, skipped = [], [], [], []
    run_info = None
    for index, (shard, report) in enumerate(zip(spec['shards'], reports)):
        if not shard or any(not valid_id(test) for test in shard) or len(set(shard)) != len(shard) or all_ids.intersection(shard):
            raise ValueError('invalid or overlapping shard plan')
        all_ids.update(shard)
        info = report['run_info']
        if not isinstance(info, dict) or info.get('revision') != spec['revision'] or not info.get('os'):
            raise ValueError('WPT revision or OS mismatch')
        if run_info is None: run_info = info
        if info != run_info: raise ValueError('shard run_info mismatch')
        observed = set()
        for result in report['results']:
            test, status = result['test'], result['status']
            if not valid_id(test) or test in observed or status not in COMPLETE|MISSING:
                raise ValueError('invalid or duplicate test result')
            observed.add(test)
            if test in shard:
                merged.append(result)
                if status in MISSING: skipped.append(test)
        missing.extend({'shard':index+1,'test':t} for t in sorted(set(shard)-observed))
        unexpected.extend({'shard':index+1,'test':t} for t in sorted(observed-set(shard)))
    coverage = {'planned':len(all_ids), 'reported_planned':len(merged), 'missing':missing,
                'unexpected':unexpected, 'not_executed':sorted(skipped),
                'disabled_at_listing':len(spec['disabled'])}
    coverage['complete'] = not (missing or unexpected or skipped)
    return {'scope':'selected enabled test coverage only; not conformance certification',
            'coverage':coverage, 'run_info':run_info,
            'results':sorted(merged,key=lambda r:r['test'])}


class Tests(unittest.TestCase):
    def listing(self):
        return {'':{'testharness':{'/b.html':{'disabled':False}, '/a.html?q=1':{'disabled':False},
                                  '/c.html':{'disabled':False}, '/d.html':{'disabled':True}}}}

    def reports(self, spec):
        return [{'run_info':{'revision':'r','os':'win','product':'servo'},
                 'results':[{'test':t,'status':'FAIL' if t=='/b.html' else 'OK'} for t in shard]}
                for shard in spec['shards']]

    def test_deterministic_plan_and_complete_coverage_not_pass_rate(self):
        spec=plan(self.listing(),2,'r','synthetic')
        self.assertEqual(spec['shards'],[['/a.html?q=1','/c.html'],['/b.html']])
        result=aggregate(spec,self.reports(spec))
        self.assertTrue(result['coverage']['complete'])
        self.assertEqual(result['coverage']['disabled_at_listing'],1)
        self.assertIn('FAIL',[r['status'] for r in result['results']])

    def test_missing_extra_and_skip_fail_coverage(self):
        spec=plan(self.listing(),2,'r','synthetic'); reports=self.reports(spec)
        reports[0]['results'].pop()
        reports[0]['results'].append({'test':'/wrong.html','status':'OK'})
        reports[1]['results'][0]['status']='SKIP'
        c=aggregate(spec,reports)['coverage']
        self.assertFalse(c['complete'])
        self.assertEqual(len(c['missing']),1); self.assertEqual(len(c['unexpected']),1)
        self.assertEqual(c['not_executed'],['/b.html'])

    def test_duplicate_and_configuration_mismatch_rejected(self):
        spec=plan(self.listing(),2,'r','synthetic'); reports=self.reports(spec)
        reports[1]['run_info']['product']='other'
        with self.assertRaises(ValueError): aggregate(spec,reports)
        reports=self.reports(spec); reports[0]['results']*=2
        with self.assertRaises(ValueError): aggregate(spec,reports)
        listing=self.listing(); listing['']['reftest']={'/b.html':{'disabled':False}}
        with self.assertRaises(ValueError): plan(listing,2,'r','synthetic')
        with self.assertRaises(ValueError): json.loads('{"a":1,"a":2}',object_pairs_hook=strict_object)


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--self-test',action='store_true')
    modes=parser.add_subparsers(dest='mode')
    p=modes.add_parser('plan'); p.add_argument('--listing',type=Path,required=True)
    p.add_argument('--revision',required=True); p.add_argument('--shards',type=int,required=True)
    p.add_argument('--output-dir',type=Path,required=True)
    a=modes.add_parser('aggregate'); a.add_argument('--plan',type=Path,required=True)
    a.add_argument('--report',action='append',type=Path,required=True); a.add_argument('--output',type=Path,required=True)
    args=parser.parse_args()
    if args.self_test:
        return int(not unittest.TextTestRunner(verbosity=2).run(unittest.defaultTestLoader.loadTestsFromTestCase(Tests)).wasSuccessful())
    if args.mode=='plan':
        raw=args.listing.read_bytes()
        listing=json.loads(raw.decode('utf-8-sig'),object_pairs_hook=strict_object)
        spec=plan(listing,args.shards,args.revision,hashlib.sha256(raw).hexdigest())
        args.output_dir.mkdir(parents=True,exist_ok=False)
        write(args.output_dir/'plan.json',spec)
        for i, shard in enumerate(spec['shards'],1):
            with (args.output_dir/f'shard-{i:03}.txt').open('x',encoding='utf-8',newline='\n') as stream:
                stream.write('\n'.join(shard)+'\n')
        print('Planned enabled tests:',sum(map(len,spec['shards'])), 'Disabled at listing:',len(spec['disabled']))
        return 0
    if args.mode=='aggregate':
        result=aggregate(read(args.plan),[read(p) for p in args.report])
        write(args.output,result)
        print('Coverage complete:',result['coverage']['complete'])
        return int(not result['coverage']['complete'])
    parser.error('choose plan or aggregate')


if __name__=='__main__': raise SystemExit(main())
