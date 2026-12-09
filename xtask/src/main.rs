// SPDX-License-Identifier: MPL-2.0

use std::env;
use std::error::Error;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

use serde_json::Value;
use sha2::{Digest, Sha256};

const SERVO: &str = include_str!("../../upstream/servo.lock");
const ANGLE_DLLS: [&str; 2] = ["libEGL.dll", "libGLESv2.dll"];

fn pin(key: &str) -> &str {
    SERVO
        .lines()
        .filter_map(|line| line.split_once('='))
        .find_map(|(name, value)| (name.trim() == key).then(|| value.trim().trim_matches('"')))
        .expect("required Servo pin field")
}

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("workspace root")
}

fn checkout() -> PathBuf {
    root().join(
        env::var_os("URN_SERVO_CHECKOUT")
            .unwrap_or_else(|| OsString::from(format!("../servo-urn-{}", pin("tag")))),
    )
}

fn run(command: &mut Command) -> Result<(), Box<dyn Error>> {
    let status = command.status()?;
    if !status.success() {
        return Err(format!("{:?} exited with {status}", command.get_program()).into());
    }
    Ok(())
}

fn cargo(args: &[&str]) -> Command {
    let mut command = Command::new(env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
    command.current_dir(root()).args(args);
    command
}

fn verify_upstream() -> Result<PathBuf, Box<dyn Error>> {
    let directory = checkout();
    let commit = Command::new("git")
        .current_dir(&directory)
        .args(["rev-parse", "HEAD"])
        .output()?;
    let actual = std::str::from_utf8(&commit.stdout)?.trim();
    if !commit.status.success() || actual != pin("revision") {
        return Err(format!(
            "expected Servo {} at {}",
            pin("revision"),
            directory.display()
        )
        .into());
    }
    let status = Command::new("git")
        .current_dir(&directory)
        .args(["status", "--porcelain", "--untracked-files=normal"])
        .output()?;
    if !status.status.success() || !status.stdout.is_empty() {
        return Err("the baseline requires a clean Servo checkout".into());
    }
    println!("Verified Servo {actual} at {}", directory.display());
    Ok(directory)
}

fn mach(
    arguments: &[&str],
    extra: impl IntoIterator<Item = OsString>,
) -> Result<(), Box<dyn Error>> {
    let directory = verify_upstream()?;
    run(Command::new("uv")
        .current_dir(directory)
        .args(["run", "--frozen", "python", "mach"])
        .args(arguments)
        .args(extra))
}

fn doctor() -> Result<(), Box<dyn Error>> {
    let mut missing = Vec::new();
    let tools: &[(&str, &[&str])] = &[
        ("git", &["--version"]),
        ("rustc", &["-Vv"]),
        ("cargo", &["-V"]),
        ("uv", &["--version"]),
        ("cmake", &["--version"]),
        ("ninja", &["--version"]),
        ("clang-cl", &["--version"]),
    ];
    for (tool, args) in tools {
        if run(Command::new(tool).args(*args)).is_err() {
            eprintln!("{tool} unavailable on PATH");
            missing.push(*tool);
        }
    }
    if !missing.is_empty() {
        return Err(format!("tools missing: {}", missing.join(", ")).into());
    }
    Ok(())
}

fn build_demo(args: impl IntoIterator<Item = OsString>) -> Result<PathBuf, Box<dyn Error>> {
    if !cfg!(all(windows, target_arch = "x86_64")) {
        return Err("the native build requires Windows x64".into());
    }
    let mut build = cargo(&[
        "build",
        "--locked",
        "-p",
        "urn-engine-demo",
        "--message-format=json-render-diagnostics",
    ])
    .args(args)
    .stdout(Stdio::piped())
    .spawn()?;
    let mut executable = None;
    let mut angle = None;
    for line in BufReader::new(build.stdout.take().expect("Cargo stdout")).lines() {
        let line = line?;
        let Ok(message) = serde_json::from_str::<Value>(&line) else {
            println!("{line}");
            continue;
        };
        match message["reason"].as_str() {
            Some("compiler-message") => {
                if let Some(rendered) = message["message"]["rendered"].as_str() {
                    eprint!("{rendered}");
                }
            }
            Some("compiler-artifact") if message["target"]["name"] == "urn-engine-demo" => {
                executable = message["executable"].as_str().map(PathBuf::from);
            }
            Some("build-script-executed")
                if message["package_id"].as_str().is_some_and(|id| {
                    id.rsplit_once('#')
                        .is_some_and(|(_, name)| name.starts_with("mozangle@"))
                }) =>
            {
                angle = message["out_dir"].as_str().map(PathBuf::from);
            }
            _ => {}
        }
    }
    let status = build.wait()?;
    if !status.success() {
        return Err(format!("Cargo build exited with {status}").into());
    }
    let executable = executable.ok_or("Cargo reported no demo executable")?;
    let build_dir = executable
        .parent()
        .ok_or("demo executable has no output directory")?;
    let angle = angle.ok_or("Cargo reported no ANGLE build directory")?;
    for dll in ANGLE_DLLS {
        fs::copy(angle.join(dll), build_dir.join(dll))?;
    }
    println!("Built {}", executable.display());
    Ok(executable)
}

fn test_engine(args: impl IntoIterator<Item = OsString>) -> Result<(), Box<dyn Error>> {
    // Compile the requested tests rather than a differently configured demo.
    let args: Vec<_> = args.into_iter().collect();
    let cargo_end = args
        .iter()
        .position(|arg| arg == "--")
        .unwrap_or(args.len());
    let base = [
        "test",
        "--locked",
        "--workspace",
        "--features",
        "urn-engine/servo-backend",
    ];
    let mut compile = cargo(&base)
        .args(["--no-run", "--message-format=json-render-diagnostics"])
        .args(&args[..cargo_end])
        .stdout(Stdio::piped())
        .spawn()?;
    let mut angle = None;
    for line in BufReader::new(compile.stdout.take().expect("Cargo stdout")).lines() {
        let line = line?;
        let Ok(message) = serde_json::from_str::<Value>(&line) else {
            println!("{line}");
            continue;
        };
        match message["reason"].as_str() {
            Some("compiler-message") => {
                if let Some(rendered) = message["message"]["rendered"].as_str() {
                    eprint!("{rendered}");
                }
            }
            Some("build-script-executed")
                if message["package_id"].as_str().is_some_and(|id| {
                    id.rsplit_once('#')
                        .is_some_and(|(_, name)| name.starts_with("mozangle@"))
                }) =>
            {
                angle = message["out_dir"].as_str().map(PathBuf::from);
            }
            _ => {}
        }
    }
    let status = compile.wait()?;
    if !status.success() {
        return Err(format!("Cargo test compilation exited with {status}").into());
    }
    let runtime = angle.ok_or("Cargo reported no ANGLE build directory")?;
    for dll in ANGLE_DLLS {
        if !runtime.join(dll).is_file() {
            return Err(format!("Missing ANGLE runtime {}", runtime.join(dll).display()).into());
        }
    }
    let current_path = env::var_os("PATH").unwrap_or_default();
    let search_path =
        env::join_paths(std::iter::once(runtime).chain(env::split_paths(&current_path)))?;
    run(cargo(&base).env("PATH", search_path).args(args))
}

fn package(args: impl IntoIterator<Item = OsString>) -> Result<(), Box<dyn Error>> {
    let demo = build_demo(
        ["--release", "--target=x86_64-pc-windows-msvc"]
            .into_iter()
            .map(OsString::from)
            .chain(args),
    )?;
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_millis();
    let preview_root = root().join("target").join("preview");
    fs::create_dir_all(&preview_root)?;
    let destination = preview_root.join(format!(
        "urn-engine-{}-windows-x64-{timestamp}",
        env!("CARGO_PKG_VERSION")
    ));
    // A new directory prevents stale binaries or evidence from older builds.
    fs::create_dir(&destination)?;
    let demo_dir = demo
        .parent()
        .ok_or("demo executable has no output directory")?;
    let mut checksums = String::new();
    for (directory, file) in [
        (demo_dir, "urn-engine-demo.exe"),
        (demo_dir, ANGLE_DLLS[0]),
        (demo_dir, ANGLE_DLLS[1]),
        (root(), "LICENSE"),
        (root(), "THIRD_PARTY_NOTICES.md"),
        (root(), "Cargo.lock"),
        (root(), "README.md"),
        (root(), "SECURITY.md"),
        (&root().join("upstream"), "servo.lock"),
    ] {
        let artifact = destination.join(file);
        fs::copy(directory.join(file), &artifact)?;
        let mut digest = Sha256::new();
        io::copy(&mut File::open(artifact)?, &mut digest)?;
        checksums.push_str(&format!("{:x}  {file}\n", digest.finalize()));
    }
    fs::write(destination.join("checksums.sha256"), checksums)?;
    println!("Packaged {}", destination.display());
    Ok(())
}

fn execute() -> Result<(), Box<dyn Error>> {
    let mut args = env::args_os().skip(1);
    match args.next().as_deref().and_then(|arg| arg.to_str()) {
        Some("doctor") => doctor(),
        Some("upstream") => verify_upstream().map(|_| ()),
        Some("bootstrap") => {
            let directory = checkout();
            if !directory.exists() {
                run(Command::new("git")
                    .args(["-c", "core.longpaths=true", "clone", "--depth", "1", "--branch", pin("tag"), pin("repository")])
                    .arg(directory))?;
            }
            mach(&["bootstrap"], args)
        }
        Some("baseline") => mach(&["build", "-d", "--media-stack", "dummy", "--locked"], args),
        Some("build") => build_demo(args).map(|_| ()),
        Some("demo") => {
            let executable = build_demo(std::iter::empty())?;
            run(Command::new(executable).current_dir(root()).args(args))
        }
        Some("check") => {
            run(&mut cargo(&["fmt", "--all", "--", "--check"]))?;
            run(&mut cargo(&["clippy", "--locked", "--all-targets", "--", "-D", "warnings"]))
        }
        Some("check-engine") => run(&mut cargo(&[
            "clippy", "--locked", "--workspace", "--all-targets", "--", "-D", "warnings",
        ])),
        Some("test") => test_engine(args),
        Some("wpt") => mach(&["test-wpt", "-d"], args),
        Some("security") => run(cargo(&["run", "--locked", "-p", "urn-engine-sandbox"]).args(args)),
        Some("audit") => run(cargo(&["deny", "check"]).args(args)),
        Some("package") => package(args),
        _ => Err("usage: cargo xtask <doctor|bootstrap|upstream|baseline|build|demo|check|check-engine|test|wpt|security|audit|package>".into()),
    }
}

fn main() -> ExitCode {
    if let Err(error) = execute() {
        eprintln!("{error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
