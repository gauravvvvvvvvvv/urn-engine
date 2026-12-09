# Local performance baseline

Host is Windows x64 with an Intel Core i5-11320H (four cores, eight logical processors), 15.7 GiB of RAM and Intel Iris Xe graphics. The workload creates 256 grid cards, waits for document load and publishes a title after two animation callbacks. The title measures fixture readiness. Browser paint entries and native GPU presentation timings use distinct clocks. [Local fixture](../../tests/fixtures/performance/index.html) · [Profile script](../../scripts/profile-browser.ps1)

## Development profile comparison

Three interleaved runs of each Windows executable used the same local fixture. The table reports medians. The tested revisions were Urn debug `894c4977`, Urn `dev-optimized` `7329a6ad` and pinned `default_base` servoshell `c35a0696`, identified by executable SHA-256 prefix. The pinned host used its own viewport and dev build settings. Build caches and OS file caches were warm or mixed across launches and the sample is too small to establish cold-start distributions.

| Metric | Urn debug | Urn dev-optimized | Pinned servoshell |
| --- | ---: | ---: | ---: |
| Process start to first native window | 529.5 ms | 683.0 ms | 573.0 ms |
| Process start to ready title | 1,130.1 ms | 982.3 ms | 1,105.7 ms |
| DOM construction, 256 cards | 42.26 ms | 5.17 ms | 38.62 ms |
| Navigation start to load-event observation | 258.16 ms | 47.85 ms | 248.78 ms |
| Idle CPU, share of one logical processor | 10.23% | 8.35% | 9.85% |
| Peak working set over each idle sample | 141.2 MiB | 109.4 MiB | 222.5 MiB |

The optimized build reached the ready title sooner and used less working memory in this workload. The median first-window observation was later. All nine runs reported no page timing entry for first contentful paint or request-to-response timing. The workstation keeps the raw per-run data in `target/verification/performance-comparison.json`.

## First development sample

The unoptimized, debuginfo-enabled executable with SHA-256 beginning `a834ec4a` was measured once while other local build activity was present.

| Metric | Observation |
| --- | --- |
| Process start to first native window | 4,751.8 ms |
| Process start to ready title | 8,520.6 ms |
| Idle sampling interval | 5,101.8 ms |
| Mean idle CPU, relative to one core | 15.62% |
| Peak sampled working set | 149,651,456 bytes |
| Peak sampled private memory | 116,948,992 bytes |

## Instrumented development sample

The latest debug host, SHA-256 beginning `c4631170`, reported the timing that the fixture observed from the document. Other builds were active during this run.

| Metric | Observation |
| --- | --- |
| Process start to first native window | 1,696.3 ms |
| Process start to ready title | 2,881.3 ms |
| DOM construction, 256 cards | 74.67 ms |
| Navigation start to load-event observation | 476.05 ms |
| Request to first response / first contentful paint | Page API did not report a sample |
| Mean idle CPU, relative to one core during 5.04 s | 11.48% |
| Peak sampled working / private memory | 144,887,808 / 112,820,224 bytes |

The first sample and first upstream sample used an early script revision that could include CPU time spent during the post-sample hash calculation. The updated script captures CPU time immediately after sampling and reports unavailable page metrics as JSON null.

A separate `-SampleGpu` run of the same debug executable used Windows process memory and engine counters after the CPU sampling interval. The Intel Iris Xe reported 4,743,168 bytes of shared graphics memory, zero dedicated bytes and zero utilization on the busiest matching engine during the idle counter interval. This is an idle sample. Peak graphics memory, active workload GPU usage and frame presentation latency remain open.

## Pinned servoshell sample

The unoptimized `default_base` servoshell build with debug symbols disabled used the same fixture while other local build activity was present. SHA-256 begins `c35a0696`. The host can use a different viewport. The build settings and host layouts limit this to an initial comparison.

| Metric | Observation |
| --- | --- |
| Process start to first native window | 2,197.3 ms |
| Process start to ready title | 4,003.4 ms |
| Idle sampling interval | 5,130.2 ms |
| Mean idle CPU, relative to one core | 24.97% |
| Peak sampled working set | 238,137,344 bytes |
| Peak sampled private memory | 199,487,488 bytes |

## Offscreen development stress

A single integration stress run measured software session initialization at 99.0 ms and the first successful HTML, JavaScript and Fetch fixture at 418.3 ms. A distinct native startup workload produced the numbers above.

| Workload | Observation |
| --- | --- |
| 1,000 loopback navigations | 32.52 s total, 30.88 ms median, 44.12 ms p95 |
| 500 view create/destroy cycles | 4.28 s total |
| 1,000 resize/present cycles | 13.19 s total |

Frame cadence, first contentful paint, present latency, scrolling, GPU utilization, isolated JS and network scheduling costs, and upstream parity still require separate evidence. Capture multiple cold and warm runs on an idle host before drawing performance conclusions.
