# Dependency audit

Ran cargo-deny 0.22.3 for `x86_64-pc-windows-msvc` with the full Urn feature graph. The local rerun on 2026-12-09 passed the license, source and dependency-ban checks and reported the same three open advisories below.

## Compatible updates applied

| Dependency | Locked version | Findings addressed |
| --- | --- | --- |
| url | 2.5.9 | [RUSTSEC-2026-0592](https://rustsec.org/advisories/RUSTSEC-2026-0592) |
| serde_json | 1.0.157 | [RUSTSEC-2026-0649](https://rustsec.org/advisories/RUSTSEC-2026-0649), [RUSTSEC-2026-0650](https://rustsec.org/advisories/RUSTSEC-2026-0650), [RUSTSEC-2026-0659](https://rustsec.org/advisories/RUSTSEC-2026-0659) |
| libz-sys | 1.1.33 | [RUSTSEC-2026-0544](https://rustsec.org/advisories/RUSTSEC-2026-0544) |
| curve25519-dalek | 5.1.0 | [RUSTSEC-2026-0620](https://rustsec.org/advisories/RUSTSEC-2026-0620) |
| cookie | 0.18.3 | [RUSTSEC-2026-0594](https://rustsec.org/advisories/RUSTSEC-2026-0594) on the 0.18 dependency |

The upstream servoshell baseline retains the Servo release lockfile. The patched Urn lockfile should be used for Urn verification and any future compatibility comparisons.

## Open upstream findings

| Dependency | Resolution constraint |
| --- | --- |
| rsa 0.10.0-rc.19 | Servo v0.8.0 pins this exact version for WebCrypto. [RUSTSEC-2023-0071](https://rustsec.org/advisories/RUSTSEC-2023-0071) |
| libsqlite3-sys 0.36.0 | Servo's rusqlite 0.38.0 constrains the dependency to the 0.36 series. [RUSTSEC-2026-0459](https://rustsec.org/advisories/RUSTSEC-2026-0459) |
| cookie 0.16.2 | An inherited dependency still requires the older cookie series. The advisory concerns forked processes. [RUSTSEC-2026-0594](https://rustsec.org/advisories/RUSTSEC-2026-0594) |

The local `cargo xtask audit` command must continue to report these advisories until they are resolved or explicitly reviewed. Review broader upstream changes against the pinned baseline before altering those dependency requirements.
