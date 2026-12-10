#!/usr/bin/env python3
# SPDX-License-Identifier: MPL-2.0
"""Guarded pinned ipc-channel 0.23.1 Windows bootstrap peer verification."""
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

HERE = Path(__file__).resolve().parent
NAME = "ipc-channel"
VERSION = "0.23.1"
CHECKSUM = "cf1d9c442a2ec790209da8a49f99f7dae0fad31ba24c9947b01ce5e8de8bddcb"
REGISTRY = "registry+https://github.com/rust-lang/crates.io-index"
VENDOR = "upstream/vendor/ipc-channel-0.23.1"
SERVO = "4e136d8ef31b7c4748fbfac606ca463f3efd7537"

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
    choices = [Path(explicit).expanduser()] if explicit else sorted(
        (home / "registry" / "cache").glob(f"*/{NAME}-{VERSION}.crate"))
    for archive in choices:
        if archive.is_file() and hashlib.sha256(archive.read_bytes()).hexdigest() == CHECKSUM:
            return archive
    raise RuntimeError("Verified cached ipc-channel archive not found")

def extract(archive, directory):
    with tarfile.open(archive, "r:gz") as tar:
        for member in tar:
            parts = PurePosixPath(member.name).parts
            require(parts and parts[0] == f"{NAME}-{VERSION}" and
                    not any(p in (".", "..") or ":" in p or "\\" in p for p in parts),
                    "Unexpected archive path")
            dest = directory.joinpath(*parts[1:])
            if member.isdir():
                dest.mkdir(parents=True, exist_ok=True)
            else:
                require(member.isfile(), "Unexpected archive member")
                dest.parent.mkdir(parents=True, exist_ok=True)
                with tar.extractfile(member) as source, dest.open("xb") as out:
                    shutil.copyfileobj(source, out)

def lock_patch(original):
    expected = copy.deepcopy(tomllib.loads(original))
    packages = expected["package"]
    ipc = [p for p in packages if p["name"] == NAME]
    sandbox = [p for p in packages if p["name"] == "urn-engine-sandbox"]
    require(len(ipc) == len(sandbox) == 1, "Unexpected lockfile packages")
    ipc = ipc[0]
    sandbox = sandbox[0]
    require(ipc["version"] == VERSION and ipc.get("source") == REGISTRY
            and ipc.get("checksum") == CHECKSUM, "Unexpected IPC pin")
    require(NAME not in sandbox["dependencies"], "Sandbox IPC dependency already present")
    ipc.pop("source")
    ipc.pop("checksum")
    sandbox["dependencies"].append(NAME)
    sandbox["dependencies"].sort()
    blocks = original.split("[[package]]")
    def index(name):
        matches = [i for i, block in enumerate(blocks[1:], 1)
                   if re.search(r'^name = "' + re.escape(name) + r'"$', block, re.M)]
        require(len(matches) == 1, f"Ambiguous lock entry {name}")
        return matches[0]
    i = index(NAME)
    blocks[i] = replace_once(blocks[i], f'source = "{REGISTRY}"\n', "")
    blocks[i] = replace_once(blocks[i], f'checksum = "{CHECKSUM}"\n', "")
    i = index("urn-engine-sandbox")
    blocks[i] = replace_once(blocks[i], "dependencies = [\n",
                             'dependencies = [\n "ipc-channel",\n')
    result = "[[package]]".join(blocks)
    require(tomllib.loads(result) == expected, "Unexpected dependency resolution change")
    return result

def patch_upstream(stage):
    parsed = tomllib.loads(read(stage / "Cargo.toml"))
    require(parsed["package"]["name"] == NAME and parsed["package"]["version"] == VERSION,
            "Unexpected archive manifest")
    windows = stage / "src/platform/windows/mod.rs"
    text = read(windows)
    text = replace_once(text, "ERROR_BROKEN_PIPE, ERROR_IO_INCOMPLETE,",
                        "ERROR_ACCESS_DENIED, ERROR_BROKEN_PIPE, ERROR_IO_INCOMPLETE,")
    text = replace_once(text, "ConnectNamedPipe, CreateNamedPipeA, GetNamedPipeServerProcessId,",
                        "ConnectNamedPipe, CreateNamedPipeA, GetNamedPipeClientProcessId, GetNamedPipeServerProcessId,")
    anchor = """    pub fn accept(self) -> Result<(OsIpcReceiver, IpcMessage), WinIpcError> {
        let receiver = self.receiver;
        receiver.accept()?;
        let ipc_message = receiver.recv()?;
        Ok((receiver, ipc_message))
    }
"""
    text = replace_once(text, anchor, anchor + read(HERE / "windows.rs.inc"))
    write(windows, text)
    typed = stage / "src/ipc.rs"
    text = read(typed)
    anchor = """    pub fn accept(self) -> Result<(IpcReceiver<T>, T), IpcError> {
        let (os_receiver, ipc_message) = self.os_server.accept()?;
        Ok((
            IpcReceiver {
                os_receiver,
                phantom: PhantomData,
            },
            ipc_message.to()?,
        ))
    }
"""
    write(typed, replace_once(text, anchor, anchor + read(HERE / "ipc.rs.inc")))
    (stage / "Cargo.lock").unlink(missing_ok=True)


def root_patch(root_text):
    expected = tomllib.loads(root_text)
    excluded = expected["workspace"]["exclude"]
    patches = expected["patch"]["crates-io"]
    require(VENDOR not in excluded and NAME not in patches, "IPC override already declared")
    anchor = re.search(r'^exclude = \[[^\n]+\]$', root_text, re.M)
    require(anchor is not None, "Expected a one-line workspace exclude")
    root_text = replace_once(root_text, anchor[0], anchor[0][:-1] + f', "{VENDOR}"]')
    root_text = root_text.rstrip() + f'\n{NAME} = {{ path = "{VENDOR}" }}\n'
    excluded.append(VENDOR)
    patches[NAME] = {"path": VENDOR}
    require(tomllib.loads(root_text) == expected, "Unexpected root manifest change")
    return root_text


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", required=True, type=Path)
    parser.add_argument("--archive")
    parser.add_argument("--apply", action="store_true")
    args = parser.parse_args()
    root = args.repo.resolve()
    require(tomllib.loads(read(root / "upstream/servo.lock")).get("revision") == SERVO,
            "Servo revision differs")
    vendor = root / VENDOR
    test = root / "crates/urn-engine-sandbox/tests/ipc_bootstrap.rs"
    require(not vendor.exists() and not test.exists(), "Override or test already exists")
    manifest = root / "Cargo.toml"
    lock = root / "Cargo.lock"
    sandbox = root / "crates/urn-engine-sandbox/Cargo.toml"
    launcher = root / "upstream/vendor/servo-constellation-0.8.0/sandboxing.rs"
    originals = {p: p.read_bytes() for p in (manifest, lock, sandbox, launcher)}
    root_text = root_patch(read(manifest))
    sandbox_text = read(sandbox).rstrip() + """

[target.'cfg(windows)'.dev-dependencies]
ipc-channel = "=0.23.1"

[[test]]
name = "ipc_bootstrap"
path = "tests/ipc_bootstrap.rs"
harness = false
"""
    tomllib.loads(sandbox_text)
    launcher_text = replace_once(read(launcher),
        "let result = server.accept().and_then(|(_receiver, sender)| sender.send(content));",
        "let result = server.accept_from_pid(child.id()).and_then(|(_receiver, sender)| sender.send(content));")
    updated = {manifest: root_text, lock: lock_patch(read(lock)), sandbox: sandbox_text,
               launcher: launcher_text}
    archive = archive_path(args.archive)
    with tempfile.TemporaryDirectory(prefix="urn-ipc-bootstrap-") as temporary:
        stage = Path(temporary) / NAME
        stage.mkdir()
        extract(archive, stage)
        patch_upstream(stage)
        print("Verified pinned archive, patch anchors, and lockfile delta.")
        if not args.apply:
            return
        require(all(p.read_bytes() == data for p, data in originals.items()),
                "Workspace changed during preflight")
        backup = Path(tempfile.mkdtemp(prefix="urn-ipc-bootstrap-backup-"))
        for p, data in originals.items():
            dest = backup / p.relative_to(root)
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_bytes(data)
        created = False
        test_created = False
        try:
            vendor.mkdir()
            created = True
            shutil.copytree(stage, vendor, dirs_exist_ok=True)
            for p, value in updated.items():
                write(p, value)
            test.parent.mkdir(parents=True, exist_ok=True)
            with test.open("x", encoding="utf-8", newline="\n") as stream:
                test_created = True
                stream.write(read(HERE / "ipc_bootstrap.rs.inc"))
            expected_lock = lock.read_bytes()
            result = subprocess.run(
                ["cargo", "metadata", "--locked", "--offline", "--format-version", "1",
                 "--filter-platform", "x86_64-pc-windows-msvc"],
                cwd=root, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE,
                text=True, encoding="utf-8", errors="replace")
            require(result.returncode == 0, "Cargo rejected locked override:\n" + result.stderr)
            require(lock.read_bytes() == expected_lock, "Cargo changed the lockfile")
        except BaseException:
            for p, data in originals.items():
                p.write_bytes(data)
            if test_created:
                test.unlink()
            if created:
                shutil.rmtree(vendor)
            print(f"Rolled back workspace files. Backup: {backup}", file=sys.stderr)
            raise
        print(f"Applied verified IPC bootstrap override. Backup: {backup}")

if __name__ == "__main__":
    try:
        main()
    except Exception as error:
        print(f"ERROR: {error}", file=sys.stderr)
        sys.exit(1)
