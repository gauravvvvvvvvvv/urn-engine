#!/usr/bin/env python3
# SPDX-License-Identifier: MPL-2.0
"""Extend the already-installed pinned IPC patch. No downloads or lock changes."""
import argparse
import hashlib
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import tomllib

HERE = Path(__file__).resolve().parent
VERSION = "0.23.1"
CHECKSUM = "cf1d9c442a2ec790209da8a49f99f7dae0fad31ba24c9947b01ce5e8de8bddcb"
VENDOR = "upstream/vendor/ipc-channel-0.23.1"

def require(value, message):
    if not value:
        raise RuntimeError(message)

def once(text, old, new):
    require(text.count(old) == 1, f"Expected one exact anchor: {old!r}")
    return text.replace(old, new, 1)

def read(path):
    return path.read_text(encoding="utf-8")

def write(path, data):
    path.write_text(data, encoding="utf-8", newline="\n")

def local_channel(source):
    return once(source, """    let pipe_name = make_pipe_name(&pipe_id);

    let receiver = OsIpcReceiver::new_named(&pipe_name)?;""", r"""    // Both ends are created locally. Keep the host bootstrap name separate.
    let pipe_name = if std::env::var_os("URN_IPC_LOCAL_CHANNELS").as_deref() == Some(std::ffi::OsStr::new("1")) {
        CString::new(format!(r"\\.\pipe\LOCAL\rust-ipc-{pipe_id}")).unwrap()
    } else {
        make_pipe_name(&pipe_id)
    };

    let receiver = OsIpcReceiver::new_named(&pipe_name)?;""")

def upgrade_local_channel(root, apply):
    path = root / VENDOR / "src/platform/windows/mod.rs"
    original = path.read_bytes()
    source = read(path)
    digest = hashlib.sha256(source.encode()).hexdigest()
    target = "6b341b8b861507c4a4b212bfcc72d2262f699e6953ef9e2d0fe41a86abca7632"
    if digest == target:
        print("AppContainer local channel patch verified")
        return
    require(digest == "cd2ffd7fdce34277912d426f93eb29d7b523e33b56274c0447c15586916f5dec",
            "Unrecognized IPC registry source; refusing to modify it")
    updated = local_channel(source)
    require(hashlib.sha256(updated.encode()).hexdigest() == target, "Unexpected patch result")
    if not apply:
        print("Local channel update required. Repeat with --apply")
        return
    backup = Path(tempfile.mkdtemp(prefix="urn-local-channel-")) / "mod.rs"
    backup.write_bytes(original)
    print(f"Original stored at {backup}")
    require(path.read_bytes() == original, "IPC registry changed during preflight")
    write(path, updated)
    print("Installed AppContainer local channel patch")

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", type=Path, required=True)
    parser.add_argument("--apply", action="store_true")
    parser.add_argument("--upgrade-local-channel", action="store_true",
                        help="Update an existing reviewed Windows IPC registry installation")
    args = parser.parse_args()
    root = args.repo.resolve()
    require(tomllib.loads(read(root / "upstream/servo.lock"))["revision"] ==
        "4e136d8ef31b7c4748fbfac606ca463f3efd7537", "Unexpected Servo revision")
    if args.upgrade_local_channel:
        return upgrade_local_channel(root, args.apply)
    root_manifest = tomllib.loads(read(root / "Cargo.toml"))
    require(root_manifest["patch"]["crates-io"]["ipc-channel"]["path"] == VENDOR,
            "Apply the verified Windows IPC bootstrap patch first")
    lock = root / "Cargo.lock"
    lock_before = lock.read_bytes()
    pkgs = [p for p in tomllib.loads(read(lock))["package"] if p["name"] == "ipc-channel"]
    require(len(pkgs) == 1 and pkgs[0]["version"] == VERSION and "source" not in pkgs[0],
            "Unexpected IPC resolution")
    # Verify that the original pinned registry artifact is still available.
    cargo_home = Path(os.environ.get("CARGO_HOME", str(Path.home() / ".cargo")))
    require(any(hashlib.sha256(p.read_bytes()).hexdigest() == CHECKSUM
                for p in (cargo_home / "registry" / "cache").glob(
                    "*/ipc-channel-0.23.1.crate")), "Original pinned archive is missing")
    win = root / VENDOR / "src/platform/windows/mod.rs"
    platform = root / VENDOR / "src/platform/mod.rs"
    typed = root / VENDOR / "src/ipc.rs"
    launcher = root / "upstream/vendor/servo-constellation-0.8.0/sandboxing.rs"
    manager = root / "upstream/vendor/servo-constellation-0.8.0/process_manager.rs"
    process = root / "crates/urn-engine-sandbox/src/process.rs"
    manifest = root / "crates/urn-engine-sandbox/Cargo.toml"
    test = root / "crates/urn-engine-sandbox/tests/ipc_registry.rs"
    paths = [win, platform, typed, launcher, manager, process, manifest]
    originals = {p: p.read_bytes() for p in paths}
    updates = {}
    require(not test.exists(), "Registry test already exists")
    require("accept_from_pid" in read(win) and "accept_from_pid(child.id())" in read(launcher),
            "Verified bootstrap patch must be installed")
    s = read(win)
    s = local_channel(s)
    s = once(s, "ERROR_ACCESS_DENIED, ERROR_BROKEN_PIPE, ERROR_IO_INCOMPLETE,",
        "ERROR_ACCESS_DENIED, ERROR_INVALID_DATA, ERROR_BROKEN_PIPE, ERROR_IO_INCOMPLETE,")
    s = once(s, "CreateEventA, GetCurrentProcess, OpenProcess, ResetEvent, INFINITE,",
        "CreateEventA, GetCurrentProcess, GetProcessId, OpenProcess, ResetEvent, INFINITE,")
    anchor = "static CURRENT_PROCESS_HANDLE: LazyLock<WinHandle> =\n    LazyLock::new(|| WinHandle::new(unsafe { GetCurrentProcess() }));\n"
    s = once(s, anchor, anchor + read(HERE / "registry.rs.inc"))
    s = once(s, """        let target_process =
            unsafe { OpenProcess(PROCESS_DUP_HANDLE, false, self.target_process_id)? };""",
        """        let target_process = process_handle_for_pid(self.target_process_id)?;""")
    require(s.count("                    target_process,\n") == 3,
            "Unexpected handle recovery implementation")
    s = s.replace("                    target_process,\n", "                    target_process.as_raw(),\n")
    s = once(s, """        // Close process handle.
        unsafe { CloseHandle(target_process)? };
""", """        // The owned process handle closes on all return paths.
""")
    s = once(s, """            let raw_handle = OpenProcess(PROCESS_DUP_HANDLE, false, server_pid)?;

            Ok((WinHandle::new(raw_handle), server_pid))""",
        """            Ok((process_handle_for_pid(server_pid)?, server_pid))""")
    # The replacement no longer calls an unsafe Windows API in this function.
    s = once(s, """    fn get_pipe_server_process_handle_and_pid(&self) -> Result<(WinHandle, u32), WinError> {
        unsafe {
            let server_pid = self.get_pipe_server_process_id()?;
            if server_pid == *CURRENT_PROCESS_ID {
                return Ok((WinHandle::new(CURRENT_PROCESS_HANDLE.as_raw()), server_pid));
            }

            Ok((process_handle_for_pid(server_pid)?, server_pid))
        }
    }""", """    fn get_pipe_server_process_handle_and_pid(&self) -> Result<(WinHandle, u32), WinError> {
        let server_pid = self.get_pipe_server_process_id()?;
        Ok((process_handle_for_pid(server_pid)?, server_pid))
    }""")
    old = """    fn oob_data(&self) -> Option<OutOfBandMessage> {
        if self.oob_len > 0 {
            let mut oob = postcard::from_bytes::<OutOfBandMessage>(self.oob_bytes())
                .expect("Failed to deserialize OOB data");
            if let Err(e) = oob.recover_handles() {
                win32_trace!("Failed to recover handles: {:?}", e);
                return None;
            }
            Some(oob)
        } else {
            None
        }
    }
"""
    new = """    fn oob_data(&self) -> Result<Option<OutOfBandMessage>, WinIpcError> {
        if self.oob_len == 0 {
            return Ok(None);
        }
        let mut oob = postcard::from_bytes::<OutOfBandMessage>(self.oob_bytes())
            .map_err(|_| WinError::new(ERROR_INVALID_DATA.to_hresult(),
                "Invalid IPC handle metadata"))?;
        oob.recover_handles()?;
        Ok(Some(oob))
    }
"""
    s = once(s, old, new)
    s = once(s, "if let Some(oob) = message.oob_data() {",
        "if let Some(oob) = message.oob_data()? {")
    updates[win] = s
    export = """#[cfg(all(target_os = "windows", not(feature = "force-inprocess")))]
pub use self::os::{enable_registered_processes_only, register_process_handle, WindowsProcessRegistration};
"""
    updates[platform] = read(platform).rstrip() + "\n\n" + export
    updates[typed] = read(typed).rstrip() + "\n\n" + export.replace("self::os", "crate::platform")
    s = read(process)
    s = once(s, "use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};",
        "use std::os::windows::io::{AsHandle, AsRawHandle, BorrowedHandle, FromRawHandle, OwnedHandle};")
    s = once(s, "    pub fn id(&self) -> u32 {",
        """    /// Borrow the actual launched process object for trusted IPC registration.
    pub fn process_handle(&self) -> BorrowedHandle<'_> {
        self.process.as_handle()
    }

    pub fn id(&self) -> u32 {""")
    updates[process] = s
    s = read(launcher)
    s = once(s, "        let executable = env::current_exe().expect(\"Failed to get current executor.\");",
        """        ipc_channel::ipc::enable_registered_processes_only();
        let executable = env::current_exe().expect("Failed to get current executor.");""")
    s = once(s, "        // ipc-channel's synchronous accept has no timeout.",
        """        let registration = ipc_channel::ipc::register_process_handle(child.process_handle())
            .expect("Failed to register launched content process for IPC");
        // ipc-channel's synchronous accept has no timeout.""")
    s = once(s, "Ok(crate::process_manager::Process::WindowsSupervised(child))",
        """Ok(crate::process_manager::Process::WindowsSupervised {
            child,
            _registration: registration,
        })""")
    updates[launcher] = s
    s = read(manager)
    s = once(s, "WindowsSupervised(urn_engine_sandbox::process::ContentProcess),",
        """WindowsSupervised {
        child: urn_engine_sandbox::process::ContentProcess,
        _registration: ipc_channel::ipc::WindowsProcessRegistration,
    },""")
    require(s.count("Self::WindowsSupervised(child)") == 2, "Unexpected process manager")
    s = s.replace("Self::WindowsSupervised(child)", "Self::WindowsSupervised { child, .. }")
    updates[manager] = s
    require('name = "ipc_bootstrap"' in read(manifest), "Previous test missing")
    updates[manifest] = read(manifest).rstrip() + """

[[test]]
name = "ipc_registry"
path = "tests/ipc_registry.rs"
harness = false
"""
    tomllib.loads(updates[manifest])
    print("Verified local patch anchors and pinned dependency. No dependency changes.")
    if not args.apply:
        return
    require(all(p.read_bytes() == data for p, data in originals.items()),
            "Workspace changed during preflight")
    backup = Path(tempfile.mkdtemp(prefix="urn-ipc-registry-backup-"))
    for p, data in originals.items():
        dst = backup / p.relative_to(root)
        dst.parent.mkdir(parents=True, exist_ok=True)
        dst.write_bytes(data)
    created = False
    try:
        for p, data in updates.items():
            write(p, data)
        with test.open("x", encoding="utf-8", newline="\n") as stream:
            created = True
            stream.write(read(HERE / "ipc_registry.rs.inc"))
        check = subprocess.run(
            ["cargo", "metadata", "--locked", "--offline", "--format-version", "1",
             "--filter-platform", "x86_64-pc-windows-msvc"],
            cwd=root, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE,
            text=True, encoding="utf-8", errors="replace")
        require(check.returncode == 0, "Locked metadata failed:\n" + check.stderr)
        require(lock.read_bytes() == lock_before, "Cargo changed the lockfile")
    except BaseException:
        for p, data in originals.items():
            p.write_bytes(data)
        lock.write_bytes(lock_before)
        if created:
            test.unlink()
        print(f"Rolled back source changes. Backup: {backup}", file=sys.stderr)
        raise
    print(f"Applied IPC process registry. Backup: {backup}")

if __name__ == "__main__":
    try:
        main()
    except Exception as error:
        print(f"ERROR: {error}", file=sys.stderr)
        sys.exit(1)
