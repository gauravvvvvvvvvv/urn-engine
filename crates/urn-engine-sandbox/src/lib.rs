// SPDX-License-Identifier: MPL-2.0

#[cfg(windows)]
pub mod process;

// Compile the transport-independent policy on all targets.
pub mod broker_policy;
#[cfg(windows)]
pub mod handle_broker;

#[cfg(windows)]
mod mitigations;

#[cfg(windows)]
mod image_acl;

#[cfg(windows)]
mod renderer_container;
