#!/usr/bin/env python3
# SPDX-License-Identifier: MPL-2.0
"""Native development preview: build once, stage checksums, verify real Win32 controls.
Only loopback content and the process launched by this script are used.
"""
import argparse
import ctypes
from ctypes import wintypes
from datetime import datetime, timezone
import hashlib
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import threading
import time

ROOT = Path(__file__).resolve().parents[1]
FEATURES = "servo-multiprocess,brave-content-blocking"

def require(condition, message):
    if not condition:
        raise RuntimeError(message)

def sha(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()

def build(log, profile):
    cmd = ["cargo", "xtask", "build", "--features", FEATURES]
    if profile != "dev":
        cmd += ["--profile", profile]
    print(" ".join(cmd), flush=True)
    exe = None
    with log.open("w", encoding="utf-8") as f:
        p = subprocess.Popen(cmd, cwd=ROOT, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
            text=True, encoding="utf-8", errors="replace")
        for line in p.stdout:
            print(line, end="", flush=True)
            f.write(line)
            if line.startswith("Built "):
                exe = Path(line.strip()[6:])
        code = p.wait()
    require(code == 0 and exe is not None and exe.is_file(), "Native build failed")
    return exe

def stage(exe, destination, profile, built_in_session=True):
    destination.mkdir()
    files = [exe, exe.parent/"libEGL.dll", exe.parent/"libGLESv2.dll",
        ROOT/"LICENSE", ROOT/"SECURITY.md", ROOT/"THIRD_PARTY_NOTICES.md",
        ROOT/"Cargo.lock", ROOT/"upstream/servo.lock"]
    for path in files:
        require(path.is_file(), f"Missing preview resource: {path.name}")
        shutil.copy2(path, destination/path.name)
    ipc = ROOT/"upstream/vendor/ipc-channel-0.23.1"
    for name in ("LICENSE-MIT", "LICENSE-APACHE", "COPYRIGHT"):
        source = ipc/name
        if source.is_file():
            shutil.copy2(source, destination/f"ipc-channel-{name}")
    require((destination/"ipc-channel-LICENSE-MIT").is_file()
        and (destination/"ipc-channel-LICENSE-APACHE").is_file(),
        "Pinned IPC license files are missing")
    (destination/"DEVELOPMENT_ONLY.txt").write_text(
        "Controlled local development preview only.\n"
        "Renderer tokens are NOT sandboxed. Do not browse untrusted websites,\n"
        "sign in, enter credentials, or redistribute this incomplete inventory.\n"
        "The bundled engine uses Servo's dummy media backend. CSS masking remains open.\n",
        encoding="utf-8")
    manifest = {
        "scope":"local development preview; not a release distribution",
        "profile":profile,"features":FEATURES.split(",") if built_in_session else None,
        "revision":subprocess.check_output(["git","--no-pager","rev-parse","HEAD"],cwd=ROOT,text=True).strip() if built_in_session else None,
        "checkout_revision":subprocess.check_output(["git","--no-pager","rev-parse","HEAD"],cwd=ROOT,text=True).strip(),
        "binary_built_in_session":built_in_session,
        "source_binary_sha256":sha(exe),
        "dirty_checkout":bool(subprocess.check_output(["git","status","--porcelain"],cwd=ROOT).strip()),
        "files":{p.name:sha(p) for p in sorted(destination.iterdir()) if p.is_file()},
    }
    (destination/"manifest.json").write_text(json.dumps(manifest,indent=2),encoding="utf-8")
    for name,digest in manifest["files"].items():
        require(sha(destination/name)==digest, f"Checksum mismatch: {name}")
    return destination/exe.name

def native_smoke(exe, evidence):
    user = ctypes.WinDLL("user32", use_last_error=True)
    # Explicit ctypes signatures are necessary on x64, especially HWND and LPARAM.
    callback_type = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    user.EnumWindows.argtypes = [callback_type, wintypes.LPARAM]
    user.EnumWindows.restype = wintypes.BOOL
    user.GetWindowThreadProcessId.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.DWORD)]
    user.GetWindowThreadProcessId.restype = wintypes.DWORD
    user.GetDlgItem.argtypes = [wintypes.HWND, ctypes.c_int]
    user.GetDlgItem.restype = wintypes.HWND
    user.IsWindowVisible.argtypes = [wintypes.HWND]
    user.IsWindowVisible.restype = wintypes.BOOL
    user.IsWindowEnabled.argtypes = [wintypes.HWND]
    user.IsWindowEnabled.restype = wintypes.BOOL
    user.GetWindowTextW.argtypes = [wintypes.HWND, wintypes.LPWSTR, ctypes.c_int]
    user.GetWindowTextW.restype = ctypes.c_int
    user.SendMessageTimeoutW.argtypes = [wintypes.HWND, wintypes.UINT,
        wintypes.WPARAM, wintypes.LPARAM, wintypes.UINT, wintypes.UINT,
        ctypes.POINTER(ctypes.c_size_t)]
    user.SendMessageTimeoutW.restype = ctypes.c_ssize_t
    user.PostMessageW.argtypes = [wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM]
    user.PostMessageW.restype = wintypes.BOOL
    WM_SETTEXT, WM_GETTEXT, WM_COMMAND, WM_CLOSE = 0x000C, 0x000D, 0x0111, 0x0010
    CB_GETCOUNT, CB_GETCURSEL, CB_GETLBTEXT, CB_SETCURSEL = 0x146, 0x147, 0x148, 0x14E
    html = (ROOT/"tests/fixtures/native-browser.html").read_bytes()
    counts = {"/a":0,"/b":0}
    counter_lock = threading.Lock()
    class Handler(BaseHTTPRequestHandler):
        def do_GET(self):
            path = self.path.split("?",1)[0]
            if path not in counts:
                self.send_error(404)
                return
            with counter_lock:
                counts[path] += 1
            self.send_response(200)
            self.send_header("Content-Type","text/html; charset=utf-8")
            self.send_header("Cache-Control","no-store")
            self.send_header("Content-Length",str(len(html)))
            self.end_headers()
            self.wfile.write(html)
        def log_message(self, *_):
            pass
    server = ThreadingHTTPServer(("127.0.0.1",0), Handler)
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    base = f"http://127.0.0.1:{server.server_port}"
    env = os.environ.copy()
    env["URN_EXPERIMENTAL_MULTIPROCESS"]="1"
    env.pop("URN_ADBLOCK_FILTERS",None)
    proc = None
    parent = None
    results = []
    def passed(name):
        results.append(name)
        print(name + ": passed",flush=True)
    def wait_for(name, predicate, seconds=30):
        end = time.monotonic()+seconds
        while time.monotonic()<end:
            require(proc.poll() is None, f"Host exited early: {proc.returncode}")
            value = predicate()
            if value:
                return value
            time.sleep(.05)
        raise RuntimeError("Timed out: "+name)
    def send(hwnd,msg,wparam=0,lparam=0):
        result = ctypes.c_size_t()
        # SMTO_ABORTIFHUNG | SMTO_BLOCK; avoid unbounded cross-process waits.
        status = user.SendMessageTimeoutW(hwnd,msg,wparam,lparam,3,2000,ctypes.byref(result))
        require(status != 0, f"Native message {msg:#x} failed: {ctypes.get_last_error()}")
        return ctypes.c_ssize_t(result.value).value
    def title(hwnd):
        buf=ctypes.create_unicode_buffer(512)
        user.GetWindowTextW(hwnd,buf,len(buf))
        return buf.value
    def own_window():
        found=[]
        @callback_type
        def visit(hwnd,_):
            pid=wintypes.DWORD()
            user.GetWindowThreadProcessId(hwnd,ctypes.byref(pid))
            if pid.value==proc.pid and user.IsWindowVisible(hwnd) and user.GetDlgItem(hwnd,9):
                found.append(hwnd)
            return True
        user.EnumWindows(visit,0)
        return found[0] if found else None
    def control(cid):
        hwnd=user.GetDlgItem(parent,cid)
        require(hwnd, f"Missing native control {cid}")
        return hwnd
    def text_of(hwnd):
        buf=ctypes.create_unicode_buffer(16385)
        send(hwnd,WM_GETTEXT,len(buf),ctypes.addressof(buf))
        return buf.value
    def command(cid, notification=0):
        # Drive the real toolbar's WM_COMMAND route. This is not physical
        # keyboard/mouse input and does not claim IME or clipboard coverage.
        send(parent,WM_COMMAND,cid|(notification<<16),control(cid))
    def address(path):
        buf=ctypes.create_unicode_buffer(path)
        require(send(control(9),WM_SETTEXT,0,ctypes.addressof(buf))!=0,"Address edit failed")
        command(5)
    def page(name):
        return wait_for("page "+name,lambda: ("URN Native "+name) in title(parent))
    def combo_label(index):
        # Labels are bounded to 80 Unicode scalar values by the host.
        buf=ctypes.create_unicode_buffer(256)
        require(send(control(8),CB_GETLBTEXT,index,ctypes.addressof(buf))>=0,"Combo label unavailable")
        return buf.value
    def select(index):
        require(send(control(8),CB_SETCURSEL,index)>=0,"Tab selection failed")
        command(8,1)
    try:
        with (evidence/"native-host.log").open("w",encoding="utf-8") as log:
            proc=subprocess.Popen([str(exe),base+"/a"],cwd=exe.parent,env=env,
                stdout=log,stderr=subprocess.STDOUT)
            parent=wait_for("native parent window",own_window)
            page("A")
            wait_for("first tab label",lambda: combo_label(0)=="URN Native A")
            passed("staged_native_startup_javascript_title")
            address(base+"/b")
            page("B")
            wait_for("back button enabled",lambda:user.IsWindowEnabled(control(1)))
            command(1)
            page("A")
            wait_for("forward button enabled",lambda:user.IsWindowEnabled(control(2)))
            command(2)
            page("B")
            passed("native_address_back_forward")
            command(6)
            wait_for("second tab",lambda:send(control(8),CB_GETCOUNT)==2
                and send(control(8),CB_GETCURSEL)==1)
            address(base+"/a")
            page("A")
            wait_for("second label",lambda:combo_label(1)=="URN Native A")
            select(0)
            page("B")
            wait_for("first tab URL",lambda:text_of(control(9))==base+"/b")
            select(1)
            page("A")
            wait_for("second tab URL",lambda:text_of(control(9))==base+"/a")
            passed("native_tab_identity_switching_and_titles")
            command(7)
            wait_for("closed tab",lambda:send(control(8),CB_GETCOUNT)==1)
            page("B")
            passed("native_close_tab_restores_previous")
            address("file:///C:/URN_TEST_NOT_A_REAL_FILE")
            wait_for("privileged scheme rejected",lambda:"denied" in text_of(control(10)).lower())
            require("URN Native B" in title(parent),"Rejected address changed page")
            passed("native_privileged_address_rejected")
            # Reload is a real command; no-store makes a fresh request observable.
            with counter_lock:
                before=counts["/b"]
            command(3)
            wait_for("reload request",lambda:counts["/b"]>before)
            page("B")
            passed("native_reload_request")
            require(user.PostMessageW(parent,WM_CLOSE,0,0),"Close message failed")
            require(proc.wait(timeout=30)==0,"Native host did not exit cleanly")
            passed("native_graceful_shutdown")
    finally:
        if proc is not None and proc.poll() is None:
            # Terminate only this Popen object; renderer job cleanup is tested separately.
            proc.kill()
            proc.wait(timeout=10)
        server.shutdown()
        server.server_close()
        thread.join(timeout=5)
        (evidence/"native-results.json").write_text(json.dumps({
            "passed":results,"request_counts":counts,
            "manual_gates":["physical input","clipboard","IME","cross-monitor DPI","real-site compatibility"],
            "scope":"native control message routing and loopback navigation only"
        },indent=2),encoding="utf-8")

def main():
    ap=argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--profile",choices=["dev","dev-optimized"],default="dev")
    ap.add_argument("--existing-exe", type=Path, help="Explicitly reuse a previously built native demo and its adjacent DLLs; do not assert source provenance")
    args=ap.parse_args()
    require(os.name=="nt" and ctypes.sizeof(ctypes.c_void_p)==8,"Windows x64 Python required")
    stamp=datetime.now(timezone.utc).strftime("%Y%m%d-%H%M%S-%f")
    evidence=ROOT/"target/verification"/("native-preview-"+stamp)
    evidence.mkdir(parents=True)
    preview=ROOT/"target/preview"/("urn-development-"+stamp)
    preview.parent.mkdir(parents=True,exist_ok=True)
    try:
        if args.existing_exe is None:
            exe=build(evidence/"build.log",args.profile)
            profile=args.profile
        else:
            exe=args.existing_exe.resolve()
            require(exe.is_file() and exe.name.lower()=="urn-engine-demo.exe",
                    "Select an existing urn-engine-demo.exe")
            profile="unknown-existing-binary"
            print("Reusing existing executable; its source revision and build flags are not established.")
        staged=stage(exe,preview,profile,built_in_session=args.existing_exe is None)
        native_smoke(staged,evidence)
        print("Native development preview:",preview)
        print("Verification evidence:",evidence)
        print("Not a release: renderer sandbox and CSS compatibility gates remain open.")
        return 0
    except Exception as error:
        print("Native preview verification FAILED:",error,file=sys.stderr)
        print("Evidence:",evidence,file=sys.stderr)
        return 1

if __name__=="__main__":
    sys.exit(main())
