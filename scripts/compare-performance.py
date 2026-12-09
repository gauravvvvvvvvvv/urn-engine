#!/usr/bin/env python3
# SPDX-License-Identifier: MPL-2.0
"""Aggregate alternating matched URN performance samples without treating null as zero."""
import argparse
import json
import math
import statistics
import unittest
from pathlib import Path

METRICS = (
    'native_window_ms', 'fixture_ready_title_ms', 'page_dom_construction_ms',
    'page_load_event_ms', 'page_request_to_response_ms', 'page_first_contentful_paint_ms',
    'mean_idle_cpu_one_core_percent', 'peak_sampled_working_set_bytes',
    'peak_sampled_private_bytes',
)


def require(ok, message):
    if not ok:
        raise ValueError(message)


def metric(sample, name):
    v = sample.get(name)
    if v is None:
        return None
    require(type(v) in (int, float) and math.isfinite(v) and v >= 0, f'invalid {name}')
    return v


def summarize(samples):
    require(isinstance(samples, list) and len(samples) >= 2 and len(samples) % 2 == 0,
            'expected complete alternating sample pairs')
    # Both members of a pair must share explicit local test conditions.
    fields = ('condition', 'machine', 'viewport', 'process_mode', 'fixture_sha256')
    hashes = {}
    pairs = []
    for a, b in zip(samples[::2], samples[1::2]):
        require({a.get('variant'), b.get('variant')} == {'baseline', 'candidate'}, 'invalid pair variants')
        require(all(a.get(k) is not None and a[k] == b.get(k) for k in fields), 'unmatched test conditions')
        for s in (a,b):
            h = s.get('executable_sha256')
            require(isinstance(h, str) and len(h) == 64 and all(c in '0123456789abcdef' for c in h), 'missing executable hash')
            key = s['variant']
            require(hashes.setdefault(key,h) == h, 'executable changed within cohort')
            for name in METRICS:
                metric(s,name)
        pairs.append((a,b) if a['variant'] == 'baseline' else (b,a))
    require(all(all(a[k] == samples[0][k] for k in fields) for a,_ in pairs), 'mixed cohorts; split before comparison')
    output = {}
    for name in METRICS:
        matched = [(metric(a,name), metric(b,name)) for a,b in pairs]
        matched = [(a,b) for a,b in matched if a is not None and b is not None]
        deltas = [b-a for a,b in matched]
        ordered = sorted(deltas)
        output[name] = {
            'matched_pairs': len(matched), 'missing_pairs': len(pairs)-len(matched),
            'baseline_median': statistics.median(a for a,b in matched) if matched else None,
            'candidate_median': statistics.median(b for a,b in matched) if matched else None,
            'paired_median_delta': statistics.median(deltas) if deltas else None,
            'paired_p95_delta': ordered[math.ceil(len(ordered)*.95)-1] if ordered else None,
        }
    return {'scope': 'matched host-only observations; no causal or release claim', 'pair_count': len(pairs),
            'minimum_10_pairs_met': len(pairs)>=10, 'executable_sha256': hashes,
            'conditions': {k:samples[0][k] for k in fields}, 'metrics': output}


class Tests(unittest.TestCase):
    def sample(self, variant, value):
        return dict(variant=variant, executable_sha256=('a' if variant=='baseline' else 'b')*64,
                    condition='warm', machine='test', viewport='1150x750', process_mode='multi',
                    fixture_sha256='c'*64, native_window_ms=value)

    def test_matched_deltas_and_missing(self):
        result = summarize([self.sample('baseline',100), self.sample('candidate',80),
                            self.sample('candidate',120), self.sample('baseline',100)])
        self.assertEqual(result['metrics']['native_window_ms']['paired_median_delta'],0)
        self.assertEqual(result['metrics']['native_window_ms']['paired_p95_delta'],20)
        self.assertIsNone(result['metrics']['page_first_contentful_paint_ms']['candidate_median'])
        self.assertFalse(result['minimum_10_pairs_met'])

    def test_reject_bad_conditions_and_identity(self):
        a,b=self.sample('baseline',100),self.sample('candidate',80)
        with self.assertRaises(ValueError): summarize([a])
        with self.assertRaises(ValueError): summarize([a,{**b,'machine':'other'}])
        with self.assertRaises(ValueError): summarize([a,b,{**a,'executable_sha256':'d'*64},b])
        with self.assertRaises(ValueError): summarize([a,{**b,'native_window_ms':float('nan')}])


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('--input',type=Path)
    p.add_argument('--output',type=Path)
    p.add_argument('--self-test',action='store_true')
    args=p.parse_args()
    if args.self_test:
        return 0 if unittest.TextTestRunner(verbosity=2).run(unittest.defaultTestLoader.loadTestsFromTestCase(Tests)).wasSuccessful() else 1
    if not args.input or not args.output: p.error('--input and --output required')
    report=summarize(json.loads(args.input.read_text(encoding='utf-8-sig')))
    with args.output.open('x',encoding='utf-8') as f: json.dump(report,f,indent=2,allow_nan=False); f.write('\n')
    return 0


if __name__=='__main__':
    raise SystemExit(main())
