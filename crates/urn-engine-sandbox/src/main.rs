// SPDX-License-Identifier: MPL-2.0

#[cfg(windows)]
mod app_container;
#[cfg(windows)]
mod protocol;

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    match app_container::run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Urn AppContainer probe: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}

#[cfg(not(windows))]
fn main() -> std::process::ExitCode {
    eprintln!("Urn AppContainer probe requires Windows.");
    std::process::ExitCode::FAILURE
}

#[cfg(windows)]
mod image_acl;
