#!/usr/bin/env python3
# SPDX-License-Identifier: MPL-2.0
"""Consolidated Phase 1 defensive IPC, integrated policy and acceptance tests."""
import argparse
import copy
import hashlib
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import tomllib

HERE = Path(__file__).resolve().parent
VENDOR = "upstream/vendor/ipc-channel-0.23.1"
CHECKSUM = "cf1d9c442a2ec790209da8a49f99f7dae0fad31ba24c9947b01ce5e8de8bddcb"

def require(ok, reason):
    if not ok:
        raise RuntimeError(reason)

def once(text, old, new):
    require(text.count(old) == 1, f"Expected one anchor: {old[:160]!r}")
    return text.replace(old, new, 1)

def region(text, start, end, replacement):
    require(text.count(start) == 1, f"Unexpected start: {start!r}")
    a = text.index(start)
    b = text.index(end, a)
    return text[:a] + replacement + text[b:]

def read(path):
    return path.read_text(encoding="utf-8")

def write(path, data):
    path.write_text(data, encoding="utf-8", newline="\n")

def patch_windows(s):
    require("fn process_handle_for_pid(" in s and "accept_from_pid(" in s
            and "WinError::from_thread()" in s, "Install verified IPC registry first")
    s = once(s, "CreateFileA, ReadFile, WriteFile,", "CreateFileA, GetFileType, ReadFile, WriteFile, FILE_TYPE_PIPE,")
    s = once(s, "CreateNamedPipeA, GetNamedPipeClientProcessId,", "CreateNamedPipeA, GetNamedPipeInfo, GetNamedPipeClientProcessId,")
    s = once(s, "FILE_MAP_ALL_ACCESS,", "FILE_MAP_WRITE,")
    s = once(s, "struct MessageHeader {", read(HERE / "validation.rs.inc") + "\nstruct MessageHeader {")
    s = region(s, "    fn from_bytes(bytes: &'data [u8]) -> Option<Message<'data>> {",
        "    fn data(&self) -> &[u8] {", """    fn from_bytes(bytes: &'data [u8]) -> Result<Option<Message<'data>>, WinIpcError> {
        const HEADER_LEN: usize = 8;
        if bytes.len() < HEADER_LEN {
            return Ok(None);
        }
        // The old parser formed an aligned reference into an arbitrary byte
        // buffer. Read the two native-endian fields explicitly.
        let data_len = u32::from_ne_bytes(bytes[0..4].try_into().unwrap()) as usize;
        let oob_len = u32::from_ne_bytes(bytes[4..8].try_into().unwrap()) as usize;
        let total = HEADER_LEN.checked_add(data_len).and_then(|n| n.checked_add(oob_len))
            .ok_or_else(|| invalid_ipc("IPC frame length overflow"))?;
        if total > PIPE_BUFFER_SIZE {
            return Err(invalid_ipc("IPC inline frame exceeds pipe buffer").into());
        }
        if bytes.len() < total {
            return Ok(None);
        }
        Ok(Some(Message { data_len, oob_len, bytes: &bytes[..total] }))
    }

""")
    s = once(s, "Message::from_bytes(&self.read_buf) {", "Message::from_bytes(&self.read_buf)? {")
    s = once(s, "        oob.recover_handles()?;", """        let valid_size = |n: u64| n > 0 && n <= u32::MAX as u64;
        if oob.channel_handles.iter().any(|&h| !valid_wire_handle(h))
            || oob.shmem_handles.iter().any(|&(h, n)| !valid_wire_handle(h) || !valid_size(n))
            || oob.big_data_receiver_handle.is_some_and(|(h, n)|
                !valid_wire_handle(h) || n == 0 || n > MAX_FRAGMENTED_MESSAGE as u64) {
            return Err(invalid_ipc("Invalid IPC attachment handle or size").into());
        }
        oob.recover_handles()?;""")
    s = region(s, "    fn recover_handles(&mut self) -> Result<(), WinError> {",
        "}\n\nimpl serde_core::Serialize for OutOfBandMessage", read(HERE / "recovery.rs.inc"))
    s = region(s, "            if let Some(oob) = message.oob_data()? {",
        "            let buf_data = big_data.unwrap_or_else", read(HERE / "receive.rs.inc"))
    s = once(s, "MapViewOfFile(handle.as_raw(), FILE_MAP_ALL_ACCESS, 0, 0, 0)",
        "MapViewOfFile(handle.as_raw(), FILE_MAP_WRITE, 0, 0, length)")
    s = once(s, "        self.read_buf.reserve(size);", """        if size == 0 || size > MAX_FRAGMENTED_MESSAGE {
            return Err(invalid_ipc("IPC fragmented message size outside development limit").into());
        }
        self.read_buf.try_reserve(size)
            .map_err(|_| invalid_ipc("IPC fragmented message allocation failed"))?;""")
    s = once(s, "        Ok(std::mem::take(&mut self.read_buf))",
        """        if self.read_buf.len() != size {
            return Err(invalid_ipc("IPC fragmented message length mismatch").into());
        }
        Ok(std::mem::take(&mut self.read_buf))""")
    s = once(s, """        {
            let header_bytes = unsafe {
                slice::from_raw_parts(&header as *const _ as *const u8, mem::size_of_val(&header))
            };
            full_message.extend_from_slice(header_bytes);
        }""", """        full_message.extend_from_slice(&header.data_len.to_ne_bytes());
        full_message.extend_from_slice(&header.oob_len.to_ne_bytes());""")
    s = once(s, "        assert!(data.len() <= u32::MAX as usize);", """        if data.len() > MAX_FRAGMENTED_MESSAGE {
            return Err(invalid_ipc("IPC message exceeds development limit").into());
        }""")
    # On untrusted deserialization failure, unused opaque handles must be
    # closed by their owned fields instead of triggering a debug panic.
    s = region(s, "impl Drop for OsOpaqueIpcChannel {",
        "impl OsOpaqueIpcChannel {", "")
    s = once(s, "impl OsOpaqueIpcChannel {\n", """impl OsOpaqueIpcChannel {
    pub fn is_available(&self) -> bool {
        self.handle.is_valid()
    }

""")
    return s

def patch_typed(s):
    for kind in ("sender", "receiver"):
        old = f"""        // FIXME(pcwalton): This could panic if the data was corrupt and the index was out of
        // bounds. We should return an \`Err\` result instead.
        Ok(os_ipc_channels_for_deserialization.borrow_mut()[index].to_{kind}())"""
        new = f"""        let mut channels = os_ipc_channels_for_deserialization.borrow_mut();
        let channel = channels.get_mut(index)
            .ok_or_else(|| D::Error::custom("IPC attachment index out of bounds"))?;
        #[cfg(all(target_os = "windows", not(feature = "force-inprocess")))]
        if !channel.is_available() {{
            return Err(D::Error::custom("IPC attachment already consumed"));
        }}
        Ok(channel.to_{kind}())"""
        s = once(s, old, new)
    return s

def patch_lock(s):
    expected = copy.deepcopy(tomllib.loads(s))
    pkgs = expected["package"]
    sandbox = [p for p in pkgs if p["name"] == "urn-engine-sandbox"]
    require(len(sandbox) == 1, "Ambiguous sandbox lock entry")
    require(any(p["name"] == "postcard" and p["version"] == "1.1.3" for p in pkgs)
            and any(p["name"] == "serde_core" and p["version"] == "1.0.229" for p in pkgs),
            "Existing pinned test dependencies missing")
    require("postcard" not in sandbox[0]["dependencies"] and "serde_core" not in sandbox[0]["dependencies"],
            "Test dependencies already added")
    sandbox[0]["dependencies"] += ["postcard", "serde_core"]
    sandbox[0]["dependencies"].sort()
    blocks = s.split("[[package]]")
    ids = [i for i, b in enumerate(blocks) if re.search(r'^name = "urn-engine-sandbox"$', b, re.M)]
    require(len(ids) == 1, "Unexpected lock entry")
    i = ids[0]
    blocks[i] = once(blocks[i], ' "ipc-channel",\n', ' "ipc-channel",\n "postcard",\n "serde_core",\n')
    out = "[[package]]".join(blocks)
    require(tomllib.loads(out) == expected, "Unexpected lockfile change")
    return out

def patch_policy(s):
    s = once(s, "#[test]\nfn actual_redirect_targets_are_checked() {",
        """#[test]
fn actual_redirect_targets_are_checked() {
    run_fixture(false);
}

pub fn run_fixture(experimental_multiprocess: bool) {""")
    s = once(s, "        EngineConfig {\n            policy,", "        EngineConfig {\n            policy,\n            experimental_multiprocess,")
    s = once(s, "    let id = session.create_view(viewport).unwrap();",
        """    assert_eq!(session.capabilities().renderer_out_of_process, experimental_multiprocess);
    let id = session.create_view(viewport).unwrap();""")
    return s

def patch_multiprocess(s):
    s = once(s, "#[cfg(windows)]\nfn main() {",
        '#[cfg(windows)]\n#[path = "redirect_policy.rs"]\nmod redirect_policy;\n\n#[cfg(windows)]\nfn main() {')
    s = once(s, '    windows::content_process_loads_script_and_paints(false);',
        '''    if args.first().map(String::as_str) == Some("--multiprocess-policy-fixture") {
        redirect_policy::run_fixture(true);
        println!("multiprocess_redirect_and_content_policy: passed");
        return;
    }
    windows::content_process_loads_script_and_paints(false);''')
    s = once(s, "    windows::host_death_reaps_content();", """    windows::host_death_reaps_content();
    windows::multiprocess_policy();""")
    s = once(s, "    pub fn host_death_reaps_content() {", """    pub fn multiprocess_policy() {
        // The verified single-process fixture is reused unchanged except for
        // the runtime selection. Use a fresh host for Servo and filter globals.
        let mut host = HostGuard(Command::new(std::env::current_exe().unwrap())
            .arg("--multiprocess-policy-fixture")
            .spawn().expect("start multiprocess policy host"));
        let pid = host.0.id();
        let deadline = Instant::now() + Duration::from_secs(90);
        loop {
            if let Some(status) = host.0.try_wait().unwrap() {
                assert!(status.success(), "multiprocess policy fixture failed: {status}");
                break;
            }
            assert!(Instant::now() < deadline, "multiprocess policy fixture timed out");
            thread::sleep(Duration::from_millis(25));
        }
        assert!(content_children(pid).is_empty(), "policy fixture left renderer processes");
    }

    pub fn host_death_reaps_content() {""")
    return s

def patch_mask(s):
    # Preserve existing smoke test while making the known incompatibility an
    # explicit strict gate. Exact themed background is tested against the
    # same element's unpainted adjacent background.
    marker = "        println!(\n            \"Urn mask right-side pixels"
    require(s.count(marker) == 1, "Mask regression fixture missing")
    start = s.index(marker)
    end = s.index("        true\n", start)
    replacement = """        let observed = [pixel(77, 235), pixel(269, 235), pixel(461, 235), pixel(269, 484)];
        let expected = [tile, tile, tile, pixel(290, 484)];
        let mask_ok = observed == expected && expected[3] != [242, 246, 251, 255];
        println!("Urn mask right-side pixels (gradient, image, fragment, themed icon): {:?}", observed);
        println!("URN_CSS_MASK_GATE={}", if mask_ok { "PASS" } else { "FAIL" });
        if std::env::var_os("URN_REQUIRE_CSS_MASK").is_some() {
            assert!(mask_ok, "CSS masking release gate: expected {expected:?}, got {observed:?}");
        }
"""
    return s[:start] + replacement + s[end:]

def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--repo", type=Path, required=True)
    ap.add_argument("--apply", action="store_true")
    args = ap.parse_args()
    root = args.repo.resolve()
    require(tomllib.loads(read(root/"upstream/servo.lock"))["revision"] ==
        "4e136d8ef31b7c4748fbfac606ca463f3efd7537", "Unexpected Servo pin")
    require(tomllib.loads(read(root/"Cargo.toml"))["patch"]["crates-io"]["ipc-channel"]["path"] == VENDOR,
        "IPC registry override not present")
    home = Path(os.environ.get("CARGO_HOME", str(Path.home()/".cargo")))
    require(any(hashlib.sha256(p.read_bytes()).hexdigest() == CHECKSUM
        for p in (home/"registry"/"cache").glob("*/ipc-channel-0.23.1.crate")), "Pinned cached archive missing")
    win = root/VENDOR/"src/platform/windows/mod.rs"
    typed = root/VENDOR/"src/ipc.rs"
    manifest = root/"crates/urn-engine-sandbox/Cargo.toml"
    lock = root/"Cargo.lock"
    policy = root/"crates/urn-engine/tests/redirect_policy.rs"
    multi = root/"crates/urn-engine/tests/multiprocess.rs"
    mask = root/"crates/urn-engine/tests/offscreen.rs"
    test = root/"crates/urn-engine-sandbox/tests/ipc_validation.rs"
    require(not test.exists(), "Batch already installed")
    paths = [win, typed, manifest, lock, policy, multi, mask]
    originals = {p: p.read_bytes() for p in paths}
    m = read(manifest)
    m = once(m, '    "Win32_System_JobObjects",', '    "Win32_System_JobObjects",\n    "Win32_System_Memory",')
    m = once(m, 'ipc-channel = "=0.23.1"', 'ipc-channel = "=0.23.1"\npostcard = { version = "=1.1.3", default-features = false, features = ["use-std"] }\nserde_core = "=1.0.229"')
    tomllib.loads(m)
    updates = {win: patch_windows(read(win)), typed: patch_typed(read(typed)),
        manifest: m, lock: patch_lock(read(lock)), policy: patch_policy(read(policy)),
        multi: patch_multiprocess(read(multi)), mask: patch_mask(read(mask))}
    print("Verified all patch anchors and existing dependency versions.")
    if not args.apply:
        return
    require(all(p.read_bytes() == data for p,data in originals.items()), "Source changed during preflight")
    backup = Path(tempfile.mkdtemp(prefix="urn-phase1-acceptance-"))
    for p,data in originals.items():
        dst = backup/p.relative_to(root)
        dst.parent.mkdir(parents=True, exist_ok=True)
        dst.write_bytes(data)
    created = False
    try:
        for p,data in updates.items():
            write(p,data)
        with test.open("x", encoding="utf-8", newline="\n") as f:
            created = True
            f.write(read(HERE/"ipc_validation.rs.inc"))
        expected_lock = lock.read_bytes()
        r = subprocess.run(["cargo","metadata","--locked","--offline","--format-version","1",
            "--filter-platform","x86_64-pc-windows-msvc"], cwd=root,
            stdout=subprocess.DEVNULL,stderr=subprocess.PIPE,text=True,encoding="utf-8",errors="replace")
        require(r.returncode == 0, "Locked metadata rejected:\n"+r.stderr)
        require(lock.read_bytes() == expected_lock, "Unexpected lockfile mutation")
    except BaseException:
        for p,data in originals.items():
            p.write_bytes(data)
        if created:
            test.unlink()
        print(f"Rolled back batch. Backup: {backup}", file=sys.stderr)
        raise
    print(f"Applied Phase 1 batch. Backup: {backup}")

if __name__ == "__main__":
    try:
        main()
    except Exception as e:
        print(f"ERROR: {e}", file=sys.stderr)
        sys.exit(1)
