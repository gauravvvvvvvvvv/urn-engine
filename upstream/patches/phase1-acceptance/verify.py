#!/usr/bin/env python3
# SPDX-License-Identifier: MPL-2.0
"""Local-only consolidated development verification; never publish or claim release readiness."""
import argparse
from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import time

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", required=True, type=Path)
    parser.add_argument("--stress", action="store_true")
    parser.add_argument("--jobs", type=int, default=1, help="Limit concurrent Cargo builds; default 1 for Windows memory pressure")
    parser.add_argument("--audit", action="store_true")
    parser.add_argument("--skip-native-build", action="store_true")
    parser.add_argument("--native-preview", action="store_true", help="Build, stage and smoke-test the native browser from its preview directory")
    args = parser.parse_args()
    if args.jobs < 1:
        parser.error("--jobs must be positive")
    if args.skip_native_build and args.native_preview:
        parser.error('--native-preview builds the native host and conflicts with --skip-native-build')
    root = args.repo.resolve()
    if not (root/"crates/urn-engine-sandbox/tests/ipc_validation.rs").is_file():
        sys.exit("Apply the Phase 1 batch before verification.")
    stamp = datetime.now(timezone.utc).strftime("%Y%m%d-%H%M%S-%f")
    out = root/"target/verification"/("phase1-batch-"+stamp)
    out.mkdir(parents=True, exist_ok=False)
    report = {
        "revision": subprocess.check_output(["git","rev-parse","HEAD"], cwd=root,text=True).strip(),
        "lock_sha256": hashlib.sha256((root/"Cargo.lock").read_bytes()).hexdigest(),
        "stress_requested": args.stress,
        "cargo_build_jobs": args.jobs,
        "native_preview_requested": args.native_preview,
        "dirty_checkout": bool(subprocess.check_output(["git","status","--porcelain"], cwd=root).strip()),
        "results": [],
        "gates": {"css_masking": "not_run", "restricted_renderer_tokens": "blocked",
                  "individual_handle_ownership_and_broker": "blocked",
                  "live_renderer_crash_recovery": "not_verified",
                  "same_tab_crash_recovery_and_unaffected_tabs": "not_verified",
                  "native_input_and_release_packaging": "not_verified",
                  "native_preview_controls": "not_run"},
        "phase1_release_ready": False,
    }
    env = os.environ.copy()
    # Limit nested cargo invocations as well as direct test builds. No changes
    # to the user toolchain, target directory, profiles or cached artifacts.
    env["CARGO_BUILD_JOBS"] = str(args.jobs)
    env.pop("URN_REQUIRE_CSS_MASK", None)
    env.pop("URN_ENGINE_STRESS", None)
    def run(name, command, extra=None):
        print(f"\n== {name} ==", flush=True)
        start = time.monotonic()
        log = out/(name+".log")
        run_env = {**env, **(extra or {})}
        code = -1
        try:
            with log.open("w", encoding="utf-8") as f:
                p = subprocess.Popen(command,cwd=root,env=run_env,
                    stdout=subprocess.PIPE,stderr=subprocess.STDOUT,
                    text=True,encoding="utf-8",errors="replace")
                for line in p.stdout:
                    print(line,end="",flush=True)
                    f.write(line)
                code = p.wait()
        except OSError as e:
            log.write_text(str(e),encoding="utf-8")
            print(e, file=sys.stderr)
        finally:
            report["results"].append({"name":name,"exit_code":code,
                "status":"passed" if code==0 else "failed",
                "elapsed_ms":round((time.monotonic()-start)*1000),
                "log":log.name,"command":command})
            (out/"report.json").write_text(json.dumps(report,indent=2),encoding="utf-8")
        return code==0
    try:
        if not run("format", ["cargo","fmt","--all","--","--check"]):
            return 1
        if not run("ipc-validation", ["cargo","test","--locked","-p","urn-engine-sandbox",
                "--test","ipc_validation","--","--nocapture","--test-threads=1"]):
            return 1
        for test in ["ipc_bootstrap","ipc_registry"]:
            if not run(test, ["cargo","test","--locked","-p","urn-engine-sandbox",
                    "--test",test,"--","--nocapture"]):
                return 1
        features = "servo-multiprocess,brave-content-blocking"
        engine_ok = run("full-engine", ["cargo","xtask","test","--features",features,"--","--nocapture"],
                {"URN_ENGINE_STRESS":"1"} if args.stress else {})
        logs = (out/"full-engine.log").read_text(encoding="utf-8")
        if ("live_renderer_exit_notification: passed" in logs
                and "live_host_fresh_view_after_renderer_exit: passed" in logs
                and engine_ok):
            report["gates"]["live_renderer_crash_recovery"] = "fresh_view_verified"
        elif not engine_ok:
            report["gates"]["live_renderer_crash_recovery"] = "not_verified_engine_test_failed"
        report["gates"]["css_masking"] = ("passed" if "URN_CSS_MASK_GATE=PASS" in logs
            and "URN_CSS_MASK_GATE=FAIL" not in logs else ("blocked" if "URN_CSS_MASK_GATE=FAIL" in logs else "not_run"))
        report["gates"]["multiprocess_policy"] = ("passed" if
            "multiprocess_redirect_and_content_policy: passed" in logs else "missing_evidence")
        if not engine_ok or report["gates"]["multiprocess_policy"] != "passed":
            return 1
        if not run("appcontainer-probe", ["cargo","xtask","security"]):
            return 1
        if args.native_preview:
            if not run("native-preview", [sys.executable, str(root/"scripts/verify-native-preview.py")]):
                report["gates"]["native_preview_controls"] = "failed"
                return 1
            report["gates"]["native_preview_controls"] = "passed"
        elif not args.skip_native_build:
            if not run("native-build",["cargo","xtask","build","--features",features]):
                return 1
        report["development_checks_passed"] = True
        if args.audit:
            if not run("dependency-audit",["cargo","xtask","audit"]):
                report["gates"]["dependency_audit"]="blocked"
                return 1
            report["gates"]["dependency_audit"]="passed"
        else:
            report["gates"]["dependency_audit"]="not_run"
        # A successful development run is not a full Phase 1 release approval.
        return 0
    finally:
        (out/"report.json").write_text(json.dumps(report,indent=2),encoding="utf-8")
        print("\nEvidence:",out)
        print("Release gates:",json.dumps(report["gates"],indent=2))
        print("Phase 1 release readiness: BLOCKED (see gates)")

if __name__ == "__main__":
    sys.exit(main())
