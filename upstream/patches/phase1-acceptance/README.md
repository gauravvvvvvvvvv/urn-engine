# Phase 1 consolidated development acceptance

This batch builds on the verified Windows IPC registry and bootstrap commits. It does not require committing or pushing any local changes.

## Implementation

- Existing Windows ipc-channel 0.23.1 wire framing: parse the two fields without unaligned references, check inline lengths and bound fragmented messages to 256 MiB. Reject invalid or pseudo-handle values and malformed attachment indices.
- Existing handle recovery: duplicate all incoming objects into owned temporary handles before publishing the successful result. Validate pipe object types with Windows GetFileType/GetNamedPipeInfo, and map the requested shared-memory extent with FILE_MAP_WRITE instead of assuming the claimed length fits the object. Drop owned duplicates on failure. Reject incorrect attachment types rather than treating them as IPC channels. These checks do not establish per-handle ownership, and do not solve the legacy sender's remote-duplicate lifetime or fully contain malicious peer resource exhaustion.
- Independent local regression tests exercise malformed metadata and indices, non-pipe objects, invalid section extents, oversized framing, and legitimate channel/shared-memory/fragment transfers. Test dependencies postcard and serde_core already exist at pinned versions in the lockfile; only dev-dependency edges are added.
- Existing redirect-policy fixture runs in a separate real multiprocess host, with exact network hit counts and Brave exceptions. The host retains the same job supervision and bootstrap checks.
- CSS masking comparison uses four expected article background pixels, prints a machine-readable result, and can optionally fail the offscreen test using URN_REQUIRE_CSS_MASK. This detects the pinned upstream defect; it does not fix it.
- Local verifier records independent logs, source revision, lock checksum and release blockers without hosted CI, cache cleaning or publishing.

## Run

```powershell
python upstream/patches/phase1-acceptance/apply.py --repo .
python upstream/patches/phase1-acceptance/apply.py --repo . --apply
cargo fmt --all
python upstream/patches/phase1-acceptance/verify.py --repo . --stress
```

The verifier stops after a failed required check to avoid costly rebuilds. Pass --audit to run the existing dependency audit; known inherited advisories can still block it. Pass --skip-native-build only for an IPC-focused iteration. An exit code of zero means the selected development checks passed, not that the release is ready. The scripts are source-reviewed, not yet Windows-compiled or executed.

## Non-negotiable remaining gates

Restricted renderer tokens and authenticated per-handle ownership/brokering are still incomplete. The retained process registry and type checks cannot authorize arbitrary handle numbers from a compromised renderer. AppContainer remains a standalone probe. The actual renderer remains unsandboxed at token level; never advertise it as a safe general-purpose browser yet. Native input, cross-monitor DPI, live renderer crash recovery, dependency advisories, matched performance measurements, broader WPT and preview packaging also need independent evidence.

Sources: pinned [Servo IPC release](https://github.com/servo/ipc-channel/commit/7448f0ef5cf2754043518f40eacdc9c3eb00c728), [Windows mapping security](https://learn.microsoft.com/en-us/windows/win32/memory/file-mapping-security-and-access-rights), [GetNamedPipeInfo](https://learn.microsoft.com/en-us/windows/win32/api/namedpipeapi/nf-namedpipeapi-getnamedpipeinfo). Existing upstream licensing retained.

The batch is a development acceptance milestone, not a declaration that all Phase 1 gates have been satisfied.
