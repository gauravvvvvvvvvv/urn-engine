// SPDX-License-Identifier: MPL-2.0

use std::env;
use std::error::Error;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const SERVO: &str = include_str!("../../upstream/servo.lock");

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
    run(Command::new("git")
        .current_dir(&directory)
        .args(["diff", "--quiet", "HEAD", "--"]))?;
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
        Some("build") => run(cargo(&["build", "--locked", "-p", "urn-engine-demo"]).args(args)),
        Some("demo") => run(cargo(&["run", "--locked", "-p", "urn-engine-demo", "--"]).args(args)),
        Some("check") => {
            run(&mut cargo(&["fmt", "--all", "--", "--check"]))?;
            run(&mut cargo(&["clippy", "--locked", "--all-targets", "--", "-D", "warnings"]))
        }
        Some("test") => run(cargo(&["test", "--locked", "-p", "urn-engine", "--features", "servo-backend"]).args(args)),
        Some("wpt") => mach(&["test-wpt", "-d"], args),
        Some("security") => run(cargo(&["run", "--locked", "-p", "urn-engine-sandbox"]).args(args)),
        Some("audit") => run(cargo(&["deny", "check"]).args(args)),
        _ => Err("usage: cargo xtask <doctor|bootstrap|upstream|baseline|build|demo|check|test|wpt|security|audit>".into()),
    }
}

fn main() -> ExitCode {
    if let Err(error) = execute() {
        eprintln!("{error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
