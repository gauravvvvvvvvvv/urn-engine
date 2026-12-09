#!/usr/bin/env python3
# SPDX-License-Identifier: MPL-2.0
"""Route unexpected Windows script-process exits into Servo's existing crash handler."""
import argparse
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import tomllib

HERE = Path(__file__).resolve().parent

def require(ok, why):
    if not ok:
        raise RuntimeError(why)

def once(s, a, b):
    require(s.count(a) == 1, f"Expected one anchor: {a[:120]!r}")
    return s.replace(a, b, 1)

def regex_once(s, a, b):
    result, count = re.subn(a, lambda _: b, s)
    require(count == 1, f"Expected one pattern: {a[:120]!r}")
    return result

def read(p):
    return p.read_text(encoding="utf-8")

def patch_process(s):
    return once(s, "    /// Wait for normal exit, then terminate the entire job if needed.",
        """    /// Read the exit code only once the owned process has terminated.
    pub fn exit_code(&self) -> io::Result<u32> {
        // SAFETY: The process handle remains owned and valid.
        unsafe {
            if WaitForSingleObject(self.process.as_raw_handle(), 0) != WAIT_OBJECT_0 {
                return Err(io::Error::other("content process has not exited"));
            }
            let mut code = 0;
            ok(GetExitCodeProcess(self.process.as_raw_handle(), &mut code))?;
            Ok(code)
        }
    }

    /// Wait for normal exit, then terminate the entire job if needed.""")

def patch_manager(s):
    s = once(s, "use servo_base::generic_channel::SendError;", "use servo_base::generic_channel::SendError;\nuse servo_base::id::ScriptEventLoopId;")
    s = once(s, "    fn wait(&mut self) {", "    fn wait(&mut self) -> bool {")
    s = once(s, "                let _ = child.wait();", "                let _ = child.wait();\n                false")
    s = regex_once(s, r'                if let Err\(error\) = child\.wait\(\) \{\s*warn!\("Windows content process cleanup failed: \{error\}"\);\s*\}',
        """                if let Err(error) = child.wait() {
                    warn!("Windows content process cleanup failed: {error}");
                    return true;
                }
                match child.exit_code() {
                    Ok(0) => false,
                    Ok(code) => {
                        warn!("Windows content process exited with code {code}");
                        true
                    },
                    Err(error) => {
                        warn!("Could not query content process exit code: {error}");
                        true
                    },
                }""")
    s = once(s, '                warn!("wait() is not yet implemented for sandboxed processes.");',
        '                warn!("wait() is not yet implemented for sandboxed processes.");\n                false')
    s = once(s, "processes: Vec<(Process, ProcessReceiver)>,",
        "processes: Vec<(Process, ProcessReceiver, Option<ScriptEventLoopId>)>,")
    s = once(s, "pub fn add(&mut self, receiver: ProcessReceiver, process: Process) {",
        "pub fn add(&mut self, receiver: ProcessReceiver, process: Process, event_loop: Option<ScriptEventLoopId>) {")
    s = once(s, "self.processes.push((process, receiver));", "self.processes.push((process, receiver, event_loop));")
    s = once(s, "for (_, receiver) in &self.processes {", "for (_, receiver, _) in &self.processes {")
    s = once(s, "let (_, receiver) = &self.processes[index];", "let (_, receiver, _) = &self.processes[index];")
    s = once(s, "pub fn remove(&mut self, index: usize) {", "pub fn remove(&mut self, index: usize) -> Option<ScriptEventLoopId> {")
    s = once(s, "let (mut process, _) = self.processes.swap_remove(index);",
        "let (mut process, _, event_loop) = self.processes.swap_remove(index);")
    s = once(s, "        process.wait();", "        if process.wait() { event_loop } else { None }")
    return s

def patch_constellation(s):
    s = once(s, "self.process_manager.add(crossbeam_receiver, process);",
        "self.process_manager.add(crossbeam_receiver, process, None);")
    return once(s, "            Request::RemoveProcess(index) => self.process_manager.remove(index),",
        """            Request::RemoveProcess(index) => {
                if let Some(event_loop) = self.process_manager.remove(index) {
                    if self.shutting_down {
                        // There is no replacement during shutdown, but dead
                        // pipelines must not wait for acknowledgements.
                        let dead: Vec<_> = self.pipelines.values()
                            .filter(|pipeline| pipeline.event_loop.id() == event_loop)
                            .map(|pipeline| pipeline.id).collect();
                        for pipeline in dead {
                            self.handle_pipeline_exited(pipeline, PipelineExitSource::all());
                        }
                    } else if self.pipelines.values().any(|pipeline| pipeline.event_loop.id() == event_loop) {
                        // Reuse Servo's existing crash page and pipeline cleanup
                        // rather than introducing a second crash-recovery engine.
                        self.handle_panic(Some(event_loop), "Content process exited unexpectedly".to_owned(), None);
                    }
                }
            },""")

def patch_test(s):
    s = once(s, '        urn_engine::run_content_process(args[1].clone());',
        """        if let Some(path) = std::env::var_os("URN_TEST_RENDERER_EXIT_FILE") {
            // Test harness only: only an exact PID in the private fixture file
            // exits, and replacement processes have different PIDs.
            std::thread::spawn(move || {
                let pid = std::process::id().to_string();
                loop {
                    if let Ok(targets) = std::fs::read_to_string(&path) {
                        if targets.split_terminator('\\n').any(|target| target == pid) {
                            std::process::exit(86);
                        }
                    }
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
            });
        }
        urn_engine::run_content_process(args[1].clone());""")
    s = once(s, "windows::content_process_loads_script_and_paints(true);",
        "windows::content_process_loads_script_and_paints(true, false);")
    s = once(s, "    windows::content_process_loads_script_and_paints(false);",
        """    if args.first().map(String::as_str) == Some("--renderer-crash-fixture") {
        windows::content_process_loads_script_and_paints(false, true);
        return;
    }
    windows::content_process_loads_script_and_paints(false, false);""")
    s = once(s, "    windows::multiprocess_policy();", "    windows::multiprocess_policy();\n    windows::live_renderer_crash();")
    s = once(s, "pub fn content_process_loads_script_and_paints(abrupt_host: bool) {",
        "pub fn content_process_loads_script_and_paints(abrupt_host: bool, crash_renderer: bool) {")
    s = once(s, "        report_memory(&children);",
        """        report_memory(&children);
        if crash_renderer {
            exercise_live_crash(&mut session, id, viewport, &url, &children);
        }""")
    s = once(s, "    pub fn host_death_reaps_content() {",
        read(HERE / "live_crash.rs.inc") + "\n    pub fn host_death_reaps_content() {")
    return s

def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--repo", type=Path, required=True)
    ap.add_argument("--apply", action="store_true")
    args = ap.parse_args()
    root = args.repo.resolve()
    require(tomllib.loads(read(root/"upstream/servo.lock"))["revision"] ==
        "4e136d8ef31b7c4748fbfac606ca463f3efd7537", "Unexpected Servo revision")
    require((root/"crates/urn-engine-sandbox/tests/ipc_validation.rs").is_file(),
        "Install the verified Phase 1 acceptance batch first")
    vendor = root/"upstream/vendor/servo-constellation-0.8.0"
    process = root/"crates/urn-engine-sandbox/src/process.rs"
    manager = vendor/"process_manager.rs"
    event_loop = vendor/"event_loop.rs"
    constellation = vendor/"constellation.rs"
    multi = root/"crates/urn-engine/tests/multiprocess.rs"
    paths = [process, manager, event_loop, constellation, multi]
    originals = {p:p.read_bytes() for p in paths}
    event = once(read(event_loop), ".add(crossbeam_receiver, process);",
        ".add(crossbeam_receiver, process, Some(id));")
    updates = {process:patch_process(read(process)), manager:patch_manager(read(manager)),
        event_loop:event, constellation:patch_constellation(read(constellation)),
        multi:patch_test(read(multi))}
    lock = root/"Cargo.lock"
    lock_before = lock.read_bytes()
    print("Verified exact Servo process-lifecycle and fixture patch anchors.")
    if not args.apply:
        return
    require(all(p.read_bytes() == data for p,data in originals.items()), "Source changed during preflight")
    backup = Path(tempfile.mkdtemp(prefix="urn-live-crash-backup-"))
    for p,data in originals.items():
        dst = backup/p.relative_to(root)
        dst.parent.mkdir(parents=True,exist_ok=True)
        dst.write_bytes(data)
    try:
        for p,data in updates.items():
            p.write_text(data,encoding="utf-8",newline="\n")
        r = subprocess.run(["cargo","metadata","--locked","--offline","--format-version","1",
            "--filter-platform","x86_64-pc-windows-msvc"],cwd=root,stdout=subprocess.DEVNULL,
            stderr=subprocess.PIPE,text=True,encoding="utf-8",errors="replace")
        require(r.returncode == 0,"Locked metadata rejected:\n"+r.stderr)
        require(lock.read_bytes()==lock_before,"Unexpected lockfile mutation")
    except BaseException:
        for p,data in originals.items():
            p.write_bytes(data)
        lock.write_bytes(lock_before)
        print(f"Rolled back source files. Backup: {backup}",file=sys.stderr)
        raise
    print(f"Applied live crash routing. Backup: {backup}")

if __name__ == "__main__":
    try:
        main()
    except Exception as e:
        print(f"ERROR: {e}",file=sys.stderr)
        sys.exit(1)
