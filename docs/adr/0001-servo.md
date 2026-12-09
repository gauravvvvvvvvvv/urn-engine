# ADR 0001. Embed Servo v0.8.0

Use the MPL-2.0 Servo `=0.8.0` crate tree. The published crate records Git revision `4e136d8ef31b7c4748fbfac606ca463f3efd7537` in `.cargo_vcs_info.json`. Cargo records package checksums. An independent checkout of the same immutable revision supplies unmodified servoshell and WPT. [Servo release](https://github.com/servo/servo/releases/tag/v0.8.0)

Use Servo's GPU context for native presentation and its software context for fixtures. The public API exposes host window ownership and physical geometry without leaking Servo types.

There are currently zero Urn patches to Servo. For a required downstream patch, record its exact upstream base, add regression coverage and track upstream integration before maintaining a fork.
