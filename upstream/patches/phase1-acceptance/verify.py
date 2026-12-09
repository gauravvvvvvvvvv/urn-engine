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
    parser.add_argument("--audit", action="store_true")
    parser.add_argument("--skip-native-build", action="store_true")
    args = parser.parse_args()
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
        "results": [],
        "gates": {"css_masking": "not_run", "restricted_renderer_tokens": "blocked",
                  "individual_handle_ownership_and_broker": "blocked",
                  "live_renderer_crash_recovery": "not_verified",
                  "native_input_and_release_packaging": "not_verified"},
        "phase1_release_ready": False,
    }
    env = os.environ.copy()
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
        if not run("full-engine", ["cargo","xtask","test","--features",features,"--","--nocapture"],
                {"URN_ENGINE_STRESS":"1"} if args.stress else {}):
            return 1
        logs = (out/"full-engine.log").read_text(encoding="utf-8")
        report["gates"]["css_masking"] = ("passed" if "URN_CSS_MASK_GATE=PASS" in logs
            and "URN_CSS_MASK_GATE=FAIL" not in logs else "blocked")
        report["gates"]["multiprocess_policy"] = ("passed" if
            "multiprocess_redirect_and_content_policy: passed" in logs else "missing_evidence")
        if report["gates"]["multiprocess_policy"] != "passed":
            return 1
        if not run("appcontainer-probe", ["cargo","xtask","security"]):
            return 1
        if not args.skip_native_build:
            if not run("native-build",["cargo","xtask","build","--features",features]):
                return 1
        if args.audit:
            if not run("dependency-audit",["cargo","xtask","audit"]):
                report["gates"]["dependency_audit"]="blocked"
                return 1
            report["gates"]["dependency_audit"]="passed"
        else:
            report["gates"]["dependency_audit"]="not_run"
        report["development_checks_passed"]=True
        # A successful development run is not a full Phase 1 release approval.
        return 0
    finally:
        (out/"report.json").write_text(json.dumps(report,indent=2),encoding="utf-8")
        print("\nEvidence:",out)
        print("Release gates:",json.dumps(report["gates"],indent=2))
        print("Phase 1 release readiness: BLOCKED (see gates)")

if __name__ == "__main__":
    sys.exit(main())
