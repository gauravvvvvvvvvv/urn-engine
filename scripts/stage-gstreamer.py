#!/usr/bin/env python3
# SPDX-License-Identifier: MPL-2.0
"""Stage a controlled media preview using exact Servo v0.8.0 packaging inventories.

Reads the pinned upstream Git objects as data, never executes upstream scripts,
downloads binaries, changes the build cache, or publishes a release.
"""
import argparse
import ast
from datetime import datetime, timezone
import hashlib
import json
from pathlib import Path
import re
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
PIN = "4e136d8ef31b7c4748fbfac606ca463f3efd7537"
GST_VERSION = "1.22.8"


def require(ok, message):
    if not ok:
        raise RuntimeError(message)


def source(checkout, path):
    return subprocess.check_output(
        ["git", "--no-pager", "-C", str(checkout), "show", f"{PIN}:{path}"],
        text=True, encoding="utf-8",
    )


def names(value):
    require(isinstance(value, list) and all(isinstance(name, str) and
            re.fullmatch(r"[A-Za-z0-9_.-]+", name) and name not in (".", "..")
            for name in value), "Unexpected upstream packaging inventory")
    return value


def runtime_inventory(checkout):
    tree = ast.parse(source(checkout, "python/servo/gstreamer.py"))
    constants = {}
    for item in tree.body:
        if isinstance(item, ast.Assign):
            for target in item.targets:
                if isinstance(target, ast.Name) and target.id in (
                    "GSTREAMER_BASE_LIBS", "GSTREAMER_WIN_DEPENDENCY_LIBS",
                ):
                    constants[target.id] = names(ast.literal_eval(item.value))
    libraries = constants["GSTREAMER_WIN_DEPENDENCY_LIBS"] + [
        f"{name}-1.0-0.dll" for name in constants["GSTREAMER_BASE_LIBS"]
    ]
    plugins = []
    for filename in ("common.rs.in", "windows.rs.in"):
        raw = source(checkout, f"components/servo/gstreamer_plugin_lists/{filename}")
        clean = "\n".join(line for line in raw.splitlines()
                          if line.strip() and not line.strip().startswith("//"))
        plugins.extend(f"{name}.dll" for name in names(ast.literal_eval(clean)))
    require(len(set(libraries + plugins)) == len(libraries + plugins), "Duplicate runtime filenames")
    return libraries, plugins


def sha(path):
    with path.open("rb") as file:
        return hashlib.file_digest(file, "sha256").hexdigest()


def browser_runtime_files(checkout, gst):
    """Resolve and verify the pinned Windows media runtime before browser compilation.

    Return a flat filename-to-source map using the exact upstream plugin inventory.
    No downloads or execution of upstream packaging code.
    """
    checkout, gst = checkout.resolve(strict=True), gst.resolve(strict=True)
    inspector = gst / "bin/gst-inspect-1.0.exe"
    require(inspector.is_file(), "Missing gst-inspect-1.0.exe")
    version = subprocess.check_output([str(inspector), "--version"], text=True,
                                      cwd=inspector.parent, timeout=20)
    require(re.search(r"(?m)^GStreamer " + re.escape(GST_VERSION) + r"\s*$", version),
            "Runtime differs from the pinned 1.22.8 inventory; review SDK and DLL lists together")
    libraries, plugins = runtime_inventory(checkout)
    files = {name: gst / "bin" / name for name in libraries}
    files.update({name: gst / "lib/gstreamer-1.0" / name for name in plugins})
    missing = [name for name, path in files.items() if not path.is_file()]
    require(not missing, "Missing GStreamer files: " + ", ".join(missing))
    return files


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--exe", required=True, type=Path,
                        help="Existing feature-enabled urn-engine-demo.exe")
    parser.add_argument("--servo-checkout", required=True, type=Path)
    parser.add_argument("--gst-root", required=True, type=Path,
                        help="Trusted local x64 MSVC GStreamer runtime/development installation")
    args = parser.parse_args()
    require(sys.platform == "win32" and sys.maxsize > 2**32, "Windows x64 Python required")
    exe, checkout, gst = (path.resolve() for path in
                          (args.exe, args.servo_checkout, args.gst_root))
    require(exe.is_file() and exe.name.lower() == "urn-engine-demo.exe", "Select an existing engine demo executable")
    inspector = gst / "bin/gst-inspect-1.0.exe"
    require(inspector.is_file(), "Missing gst-inspect-1.0.exe")
    version = subprocess.check_output([str(inspector), "--version"], text=True,
                                      cwd=inspector.parent, timeout=20)
    require(re.search(r"(?m)^GStreamer " + re.escape(GST_VERSION) + r"\s*$", version),
            "Runtime differs from the pinned 1.22.8 inventory; review SDK and DLL lists together")
    libraries, plugins = runtime_inventory(checkout)
    files = {
        exe.name: exe,
        "libEGL.dll": exe.parent / "libEGL.dll",
        "libGLESv2.dll": exe.parent / "libGLESv2.dll",
        "LICENSE": ROOT / "LICENSE",
        "THIRD_PARTY_NOTICES.md": ROOT / "THIRD_PARTY_NOTICES.md",
        "SECURITY.md": ROOT / "SECURITY.md",
        "servo.lock": ROOT / "upstream/servo.lock",
        "Cargo.lock": ROOT / "Cargo.lock",
    }
    for name in libraries:
        files[name] = gst / "bin" / name
    for name in plugins:
        files[name] = gst / "lib/gstreamer-1.0" / name
    missing = [name for name, path in files.items() if not path.is_file()]
    require(not missing, "Missing runtime or source inventory files: " + ", ".join(missing))
    destination = ROOT / "target/media-preview" / datetime.now(timezone.utc).strftime("%Y%m%d-%H%M%S-%f")
    destination.mkdir(parents=True)
    for name, path in files.items():
        shutil.copy2(path, destination / name)
    (destination / "DEVELOPMENT_ONLY.txt").write_text(
        "Controlled local media experiment only. No security or redistribution claim.\n"
        "The supplied executable's build features and revision are not independently established.\n"
        "The pinned SDK contains legacy dependencies; do not redistribute until audited.\n",
        encoding="utf-8",
    )
    hashes = {path.name: sha(path) for path in sorted(destination.iterdir()) if path.is_file()}
    manifest = {
        "scope": "local media experiment", "servo_inventory_revision": PIN,
        "gstreamer_version": GST_VERSION, "binary_build_features": None,
        "sha256": hashes,
    }
    (destination / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    for name, checksum in hashes.items():
        require(sha(destination / name) == checksum, f"Checksum mismatch: {name}")
    print(destination / exe.name)
    print("Stage complete; actual runtime and codec verification are still required.")


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, KeyError, RuntimeError, subprocess.SubprocessError) as error:
        print(f"Media preview: {error}", file=sys.stderr)
        sys.exit(1)
