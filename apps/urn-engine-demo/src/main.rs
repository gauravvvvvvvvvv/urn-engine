// SPDX-License-Identifier: MPL-2.0

#[cfg(windows)]
mod toolbar;
#[cfg(windows)]
mod windows;

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    match windows::run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Urn Engine Demo: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}

#[cfg(not(windows))]
fn main() -> std::process::ExitCode {
    eprintln!("Urn Engine Demo requires Windows.");
    std::process::ExitCode::FAILURE
}
