#!/usr/bin/env python3
# SPDX-License-Identifier: MPL-2.0
"""Apply the pinned Servo Windows job-launcher adaptation from a cached crate."""
import argparse
import copy
import hashlib
import os
from pathlib import Path, PurePosixPath
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import tomllib

NAME = "servo-constellation"
VERSION = "0.8.0"
REV = "4e136d8ef31b7c4748fbfac606ca463f3efd7537"
CHECKSUM = "327d28714f0dcbb946844c83995ca01926d103c2bcbf6c6797f3f09c7893b4ea"
REGISTRY = "registry+https://github.com/rust-lang/crates.io-index"
VENDOR = "upstream/vendor/servo-constellation-0.8.0"
HERE = Path(__file__).resolve().parent

def require(condition, message):
    if not condition:
        raise RuntimeError(message)

def replace_once(text, old, new):
    require(text.count(old) == 1, f"Expected one anchor: {old!r}")
    return text.replace(old, new, 1)

def read(path):
    return path.read_text(encoding="utf-8")

def write(path, value):
    path.write_text(value, encoding="utf-8", newline="\n")

def archive_path(explicit):
    home = Path(os.environ.get("CARGO_HOME", str(Path.home() / ".cargo")))
    candidates = [Path(explicit).expanduser()] if explicit else sorted(
        (home / "registry" / "cache").glob(f"*/{NAME}-{VERSION}.crate"))
    for path in candidates:
        if path.is_file() and hashlib.sha256(path.read_bytes()).hexdigest() == CHECKSUM:
            return path
    raise RuntimeError("Verified cached Servo constellation archive not found")

def extract(archive, directory):
    with tarfile.open(archive, "r:gz") as tar:
        for member in tar:
            parts = PurePosixPath(member.name).parts
            require(parts and parts[0] == f"{NAME}-{VERSION}" and
                    not any(p in (".", "..") or ":" in p or "\\" in p for p in parts),
                    "Unexpected archive path")
            path = directory.joinpath(*parts[1:])
            if member.isdir():
                path.mkdir(parents=True, exist_ok=True)
            else:
                require(member.isfile(), "Unexpected archive member")
                path.parent.mkdir(parents=True, exist_ok=True)
                with tar.extractfile(member) as source, path.open("xb") as dest:
                    shutil.copyfileobj(source, dest)

def lock_patch(original):
    before = tomllib.loads(original)
    expected = copy.deepcopy(before)
    packages = [p for p in expected["package"] if p["name"] == NAME]
    require(len(packages) == 1, "Ambiguous constellation package")
    package = packages[0]
    require(package["version"] == VERSION and package.get("source") == REGISTRY
            and package.get("checksum") == CHECKSUM, "Unexpected constellation pin")
    require("urn-engine-sandbox" not in package["dependencies"], "Already patched")
    require(any(p["name"] == "urn-engine-sandbox" for p in expected["package"]),
            "Existing local sandbox crate is missing from lockfile")
    package.pop("source")
    package.pop("checksum")
    package["dependencies"].append("urn-engine-sandbox")
    package["dependencies"].sort()
    blocks = original.split("[[package]]")
    indices = [i for i, block in enumerate(blocks[1:], 1)
               if re.search(r'^name = "servo-constellation"$', block, re.M)]
    require(len(indices) == 1, "Ambiguous text lock entry")
    idx = indices[0]
    block = replace_once(blocks[idx], f'source = "{REGISTRY}"\n', "")
    block = replace_once(block, f'checksum = "{CHECKSUM}"\n', "")
    block = replace_once(block, ' "stylo_traits",\n', ' "stylo_traits",\n "urn-engine-sandbox",\n')
    blocks[idx] = block
    result = "[[package]]".join(blocks)
    require(tomllib.loads(result) == expected, "Unexpected lock change")
    return result

def stage_patch(stage):
    manifest = stage / "Cargo.toml"
    parsed = tomllib.loads(read(manifest))
    require(parsed["package"]["name"] == NAME and parsed["package"]["version"] == VERSION,
            "Invalid archive manifest")
    write(manifest, read(manifest).rstrip() +
          "\n\n[target.'cfg(windows)'.dependencies.urn-engine-sandbox]\n"
          'path = "../../../crates/urn-engine-sandbox"\n')
    tomllib.loads(read(manifest))

    launcher = stage / "sandboxing.rs"
    s = read(launcher)
    start = '    let path_to_self = env::current_exe().expect("Failed to get current executor.");\n'
    end = "    Ok(crate::process_manager::Process::Unsandboxed(child))\n"
    first = s.index(start)
    last = s.index(end, first) + len(end)
    old = s[first:last]
    require(old.count("server.accept()") == 1 and old.count(".spawn()") == 1,
            "Unexpected Windows launcher")
    # Preserve the original fallback for other upstream platforms only.
    new = read(HERE / "launcher.rs.inc") + '\n    #[cfg(not(windows))]\n    {\n'
    new += "".join("    " + line if line.strip() else line for line in old.splitlines(keepends=True))
    new += "    }\n"
    write(launcher, replace_once(s, old, new))

    manager = stage / "process_manager.rs"
    s = read(manager)
    s = replace_once(s, "    Sandboxed(u32),\n",
        "    Sandboxed(u32),\n    #[cfg(windows)]\n"
        "    WindowsSupervised(urn_engine_sandbox::process::ContentProcess),\n")
    s = replace_once(s, "            Self::Sandboxed(pid) => *pid,\n",
        "            Self::Sandboxed(pid) => *pid,\n"
        "            #[cfg(windows)]\n"
        "            Self::WindowsSupervised(child) => child.id(),\n")
    s = replace_once(s, "            Self::Sandboxed(_pid) => {\n",
        "            #[cfg(windows)]\n"
        "            Self::WindowsSupervised(child) => {\n"
        '                if let Err(error) = child.wait() {\n'
        '                    warn!("Windows content process cleanup failed: {error}");\n'
        "                }\n"
        "            },\n"
        "            Self::Sandboxed(_pid) => {\n")
    write(manager, s)

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", type=Path, required=True)
    parser.add_argument("--archive")
    parser.add_argument("--apply", action="store_true")
    args = parser.parse_args()
    root = args.repo.resolve()
    require(tomllib.loads(read(root / "upstream/servo.lock")).get("revision") == REV,
            "Servo revision differs")
    vendor = root / VENDOR
    require(not vendor.exists(), "Vendor directory exists; do not apply twice")
    manifest, lock = root / "Cargo.toml", root / "Cargo.lock"
    original = {p: p.read_bytes() for p in (manifest, lock)}
    manifest_text = read(manifest)
    manifest_text = replace_once(manifest_text,
        'exclude = ["upstream/vendor/servo-net-0.8.0"]',
        f'exclude = ["upstream/vendor/servo-net-0.8.0", "{VENDOR}"]')
    require(VENDOR not in read(manifest), "Already overridden")
    manifest_text = manifest_text.rstrip() + f'\nservo-constellation = {{ path = "{VENDOR}" }}\n'
    require(tomllib.loads(manifest_text)["patch"]["crates-io"][NAME]["path"] == VENDOR,
            "Invalid root patch section")
    lock_text = lock_patch(read(lock))
    archive = archive_path(args.archive)
    with tempfile.TemporaryDirectory(prefix="urn-constellation-") as temporary:
        stage = Path(temporary) / NAME
        stage.mkdir()
        extract(archive, stage)
        stage_patch(stage)
        # A dependency crate's standalone lock is not used by our workspace.
        (stage / "Cargo.lock").unlink(missing_ok=True)
        print("Verified registry archive, patch anchors, and exact lockfile delta.")
        if not args.apply:
            return
        require(all(p.read_bytes() == data for p, data in original.items()),
                "Workspace changed during preflight")
        backup = Path(tempfile.mkdtemp(prefix="urn-content-job-backup-"))
        for path, data in original.items():
            (backup / path.name).write_bytes(data)
        created = False
        try:
            vendor.mkdir()
            created = True
            shutil.copytree(stage, vendor, dirs_exist_ok=True)
            write(manifest, manifest_text)
            write(lock, lock_text)
            pinned_bytes = lock.read_bytes()
            result = subprocess.run(
                ["cargo", "metadata", "--locked", "--offline", "--format-version", "1",
                 "--filter-platform", "x86_64-pc-windows-msvc"],
                cwd=root, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE,
                text=True, encoding="utf-8", errors="replace")
            require(result.returncode == 0, "Cargo rejected locked override:\n" + result.stderr)
            require(lock.read_bytes() == pinned_bytes, "Cargo changed the lockfile")
        except BaseException:
            for path, data in original.items():
                path.write_bytes(data)
            if created:
                shutil.rmtree(vendor)
            print(f"Rolled back workspace files. Backup: {backup}", file=sys.stderr)
            raise
        print(f"Applied Windows job launcher. Backup: {backup}")

if __name__ == "__main__":
    try:
        main()
    except Exception as error:
        print(f"ERROR: {error}", file=sys.stderr)
        sys.exit(1)
