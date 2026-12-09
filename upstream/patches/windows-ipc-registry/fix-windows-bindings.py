#!/usr/bin/env python3
# SPDX-License-Identifier: MPL-2.0
"""Repair already-applied IPC registry code for windows-result 0.4.1."""
from pathlib import Path
import re
import sys

root = Path(__file__).resolve().parents[3]
path = root / "upstream/vendor/ipc-channel-0.23.1/src/platform/windows/mod.rs"
original = path.read_bytes()
text = original.decode("utf-8")
if "pub fn register_process_handle(" not in text:
    sys.exit("IPC registry patch not installed; use apply.py instead")
old = "WinError::from_win32()"
if text.count(old) == 1:
    text = text.replace(old, "WinError::from_thread()", 1)
elif old in text or "WinError::from_thread()" not in text:
    sys.exit("Unexpected Windows error constructor; inspect source")
pattern = r"(?m)^    fn get_pipe_server_process_handle_and_pid\(&self\) -> Result<\(WinHandle, u32\), WinError> \{\r?\n        unsafe \{\r?\n            let server_pid = self\.get_pipe_server_process_id\(\)\?;\r?\n            if server_pid == \*CURRENT_PROCESS_ID \{\r?\n                return Ok\(\(WinHandle::new\(CURRENT_PROCESS_HANDLE\.as_raw\(\)\), server_pid\)\);\r?\n            \}\r?\n\r?\n            Ok\(\(process_handle_for_pid\(server_pid\)\?, server_pid\)\)\r?\n        \}\r?\n    \}"
newline = "\r\n" if b"\r\n" in original else "\n"
replacement = newline.join([
    "    fn get_pipe_server_process_handle_and_pid(&self) -> Result<(WinHandle, u32), WinError> {",
    "        let server_pid = self.get_pipe_server_process_id()?;",
    "        Ok((process_handle_for_pid(server_pid)?, server_pid))",
    "    }",
])
text, count = re.subn(pattern, lambda _: replacement, text)
if count != 1 and replacement not in text:
    sys.exit("Unexpected IPC sender function; no changes written")
updated = text.encode("utf-8")
if updated != original:
    path.write_bytes(updated)
    print("Repaired Windows error constructor and sender process-handle lookup.")
else:
    print("IPC registry source already corrected.")
