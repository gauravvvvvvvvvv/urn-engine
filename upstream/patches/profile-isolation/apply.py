#!/usr/bin/env python3
# SPDX-License-Identifier: MPL-2.0
"""Guarded servo-storage 0.8.0 profile isolation adaptation.

Use the verified local registry archive. No downloads or unrelated lock changes.
Dry run by default; --apply backs up and restores originals on failure.
"""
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

NAME = "servo-storage"
VERSION = "0.8.0"
CHECKSUM = "346be02eac3b3be12d17a806b56076f2cb706adbe2aa1b3331964a77ec3a5856"
REGISTRY = "registry+https://github.com/rust-lang/crates.io-index"
VENDOR = "upstream/vendor/servo-storage-0.8.0"
SERVO = "4e136d8ef31b7c4748fbfac606ca463f3efd7537"
FEATURE = "urn-profile-isolation"
OLD_PRIVATE = '''    let private_storage_threads = new_storage_thread_group(
        mem_profiler_chan.clone(),
        config_dir.clone(),
        temporary_storage,
        "private",
    );'''
NEW_PRIVATE = '''    // Private resources must never open the public profile's SQLite files
    // or origin metadata. Use independent temporary stores regardless of the
    // public profile configuration. This is not a complete private mode.
    let private_storage_threads =
        new_storage_thread_group(mem_profiler_chan.clone(), None, true, "private");'''


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def once(text, old, new):
    require(text.count(old) == 1, f"Unexpected patch anchor: {old!r}")
    return text.replace(old, new, 1)


def read(path):
    return path.read_text(encoding="utf-8")


def write(path, text):
    path.write_text(text, encoding="utf-8", newline="\n")


def archive_path(explicit):
    home = Path(os.environ.get("CARGO_HOME", str(Path.home() / ".cargo")))
    choices = [Path(explicit).expanduser()] if explicit else sorted(
        (home / "registry/cache").glob(f"*/{NAME}-{VERSION}.crate"))
    for archive in choices:
        if archive.is_file():
            with archive.open("rb") as stream:
                if hashlib.file_digest(stream, "sha256").hexdigest() == CHECKSUM:
                    return archive
    raise RuntimeError("Verified cached servo-storage archive not found")


def extract(archive, directory):
    with tarfile.open(archive, "r:gz") as tar:
        for member in tar:
            parts = PurePosixPath(member.name).parts
            require(parts and parts[0] == f"{NAME}-{VERSION}" and not any(
                p in (".", "..") or ":" in p or "\\" in p for p in parts),
                "Unexpected archive path")
            destination = directory.joinpath(*parts[1:])
            if member.isdir():
                destination.mkdir(parents=True, exist_ok=True)
            else:
                require(member.isfile(), "Unexpected archive member")
                destination.parent.mkdir(parents=True, exist_ok=True)
                with tar.extractfile(member) as source, destination.open("xb") as output:
                    shutil.copyfileobj(source, output)


def lock_patch(text):
    expected = copy.deepcopy(tomllib.loads(text))
    packages = expected["package"]

    def find(name):
        matches = [item for item in packages if item["name"] == name]
        require(len(matches) == 1, f"Ambiguous lock entry: {name}")
        return matches[0]

    storage = find(NAME)
    engine = find("urn-engine")
    require(storage["version"] == VERSION and storage.get("source") == REGISTRY
            and storage.get("checksum") == CHECKSUM, "Unexpected storage pin")
    require(NAME not in engine["dependencies"], "Engine storage dependency already installed")
    storage.pop("source")
    storage.pop("checksum")
    engine["dependencies"].append(NAME)
    engine["dependencies"].sort()

    blocks = text.split("[[package]]")
    for index, block in enumerate(blocks[1:], 1):
        if re.search(r'^name = "servo-storage"$', block, re.M):
            blocks[index] = once(once(block, f'source = "{REGISTRY}"\n', ""),
                                 f'checksum = "{CHECKSUM}"\n', "")
        elif re.search(r'^name = "urn-engine"$', block, re.M):
            blocks[index] = once(block, ' "servo-net",\n', ' "servo-net",\n "servo-storage",\n')
    result = "[[package]]".join(blocks)
    require(tomllib.loads(result) == expected, "Unexpected lockfile graph change")
    return result


def root_patch(text):
    expected = copy.deepcopy(tomllib.loads(text))
    excludes = expected["workspace"].get("exclude", [])
    patches = expected["patch"]["crates-io"]
    require(VENDOR not in excludes and NAME not in patches, "Storage override already exists")
    require("servo-net" in patches and "servo-constellation" in patches,
            "Missing existing URN Servo overrides")
    expected["workspace"]["exclude"] = excludes + [VENDOR]
    expected["patch"]["crates-io"][NAME] = {"path": VENDOR}
    match = re.search(r'^exclude = \[([^\n]*)\]$', text, re.M)
    require(match is not None, "Expected one-line workspace exclude; review manually")
    old = match.group(0)
    new = old[:-1] + (", " if match.group(1).strip() else "") + f'"{VENDOR}"]'
    result = once(text, old, new)
    result = once(result, "[patch.crates-io]\n", f'[patch.crates-io]\n{NAME} = {{ path = "{VENDOR}" }}\n')
    require(tomllib.loads(result) == expected, "Unexpected root manifest change")
    return result


def verify_preserved_registry_pins(before, after):
    def pins(text):
        return {
            (package["name"], package["version"], package["source"], package.get("checksum"))
            for package in tomllib.loads(text)["package"]
            if package.get("source", "").startswith("registry+")
        }

    missing = pins(before) - pins(after)
    require(not missing, "Lock refresh changed existing registry pins: " + ", ".join(
        f"{name} {version}" for name, version, _, _ in sorted(missing)
    ))


def patch_source(directory):
    manifest = directory / "Cargo.toml"
    text = read(manifest)
    parsed = tomllib.loads(text)
    require(parsed["package"]["name"] == NAME and parsed["package"]["version"] == VERSION,
            "Wrong storage package")
    require(FEATURE not in parsed.get("features", {}), "Unexpected upstream feature marker")
    if "[features]\n" in text:
        text = once(text, "[features]\n", f"[features]\n{FEATURE} = []\n")
    else:
        text += f"\n[features]\n{FEATURE} = []\n"
    require(tomllib.loads(text)["features"][FEATURE] == [], "Invalid marker")
    write(manifest, text)
    source = directory / "storage_thread.rs"
    write(source, once(read(source), OLD_PRIVATE, NEW_PRIVATE))
    # Preserve upstream license files; do not use its separate package lock.
    (directory / "Cargo.lock").unlink(missing_ok=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", required=True, type=Path)
    parser.add_argument("--archive")
    parser.add_argument("--apply", action="store_true")
    parser.add_argument("--refresh-lock", action="store_true",
                        help="reconcile consolidated manifests while preserving existing registry pins")
    parser.add_argument("--allow-network", action="store_true",
                        help="allow Cargo to fill missing registry entries")
    args = parser.parse_args()
    root = args.repo.resolve()
    require(tomllib.loads(read(root / "upstream/servo.lock")).get("revision") == SERVO,
            "Servo revision differs")
    engine = tomllib.loads(read(root / "crates/urn-engine/Cargo.toml"))
    require(FEATURE in engine["target"]["cfg(windows)"]["dependencies"]["servo_storage"]["features"],
            "Use the profile-zoom engineering branch")
    vendor = root / VENDOR
    require(not vendor.exists(), "Storage override exists; inspect rather than overwrite")
    manifest, lock = root / "Cargo.toml", root / "Cargo.lock"
    originals = {path: path.read_bytes() for path in (manifest, lock)}
    updated = {manifest: root_patch(read(manifest)), lock: lock_patch(read(lock))}
    archive = archive_path(args.archive)
    with tempfile.TemporaryDirectory(prefix="urn-storage-patch-") as temporary:
        stage = Path(temporary) / NAME
        stage.mkdir()
        extract(archive, stage)
        patch_source(stage)
        print("Verified storage archive, exact private-group patch and lockfile delta.")
        if not args.apply:
            return
        require(all(path.read_bytes() == value for path, value in originals.items()),
                "Workspace changed during preflight")
        backup = Path(tempfile.mkdtemp(prefix="urn-storage-backup-"))
        for path, value in originals.items():
            (backup / path.name).write_bytes(value)
        created = False
        try:
            vendor.mkdir()
            created = True
            shutil.copytree(stage, vendor, dirs_exist_ok=True)
            for path, value in updated.items():
                write(path, value)
            expected_lock = lock.read_bytes()
            command = ["cargo", "metadata", "--format-version", "1",
                       "--filter-platform", "x86_64-pc-windows-msvc",
                       "--features", "urn-engine/persistent-profile"]
            if not args.allow_network:
                command.append("--offline")
            if not args.refresh_lock:
                command.append("--locked")
            result = subprocess.run(command, cwd=root, capture_output=True, text=True,
                                    encoding="utf-8", errors="replace")
            require(result.returncode == 0, "Cargo rejected storage override:\n" + result.stderr)
            if args.refresh_lock:
                verify_preserved_registry_pins(expected_lock.decode("utf-8"), read(lock))
                result = subprocess.run(command + ["--locked", "--offline"] if args.allow_network
                                        else command + ["--locked"], cwd=root, capture_output=True,
                                        text=True, encoding="utf-8", errors="replace")
                require(result.returncode == 0, "Locked offline verification failed:\n" + result.stderr)
            else:
                require(lock.read_bytes() == expected_lock, "Cargo changed the lockfile")
        except BaseException:
            for path, value in originals.items():
                path.write_bytes(value)
            if created:
                shutil.rmtree(vendor)
            print(f"Rolled back workspace changes. Backup: {backup}", file=sys.stderr)
            raise
        print(f"Applied verified storage override. Backup: {backup}")


if __name__ == "__main__":
    try:
        main()
    except Exception as error:
        print(f"ERROR: {error}", file=sys.stderr)
        sys.exit(1)
