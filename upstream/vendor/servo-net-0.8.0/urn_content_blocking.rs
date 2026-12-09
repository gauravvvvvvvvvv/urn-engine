// SPDX-License-Identifier: MPL-2.0
//! URN integration of Brave's adblock-rust network matcher. The matcher itself
//! is not implemented here. Browser-owned filter text is installed once before
//! Servo starts; each request uses the Fetch origin and current redirect URL.

use std::sync::OnceLock;

use adblock::{Engine, FilterSet, request::Request as FilterRequest};
use content_security_policy::Destination;
use net_traits::request::{InternalRequest, Origin, Request};

static BLOCKER: OnceLock<Engine> = OnceLock::new();

/// Limit user-supplied filter text before compiling it.
pub const MAX_FILTER_BYTES: usize = 16 * 1024 * 1024;

/// Install a trusted local list once per process, before Servo initialization.
pub fn install(list: String) -> Result<(), &'static str> {
    if list.len() > MAX_FILTER_BYTES {
        return Err("content filter list exceeds 16 MiB");
    }
    if list.trim().is_empty() {
        return Err("content filter list is empty");
    }
    let mut set = FilterSet::new(false);
    set.add_filter_list(list, Default::default());
    BLOCKER
        .set(Engine::new_with_filter_set(set))
        .map_err(|_| "content filter engine already initialized")
}

pub(crate) fn should_block(request: &Request) -> bool {
    let Some(blocker) = BLOCKER.get() else {
        return false;
    };
    // Do not block browser-internal requests or top-level documents in this
    // initial implementation. Never guess the initiator from Referer.
    if request.is_internal_request == InternalRequest::Yes
        || request.destination == Destination::Document
    {
        return false;
    }
    let current = request.current_url();
    if !matches!(current.scheme(), "http" | "https") {
        return false;
    }
    let Origin::Origin(origin) = &request.origin else {
        return false;
    };
    if request.origin.is_opaque() {
        return false;
    }
    let source = origin.ascii_serialization();
    if !(source.starts_with("http://") || source.starts_with("https://")) {
        return false;
    }
    let resource = match request.destination {
        Destination::Image => "image",
        Destination::Script => "script",
        Destination::Style => "stylesheet",
        Destination::Font => "font",
        Destination::Audio | Destination::Video => "media",
        Destination::Frame | Destination::IFrame => "subdocument",
        Destination::Object | Destination::Embed => "object",
        Destination::None => "xmlhttprequest",
        _ => "other",
    };
    FilterRequest::new(
        current.as_url().as_str(),
        source.as_ref(),
        resource,
        request.method.as_str(),
    )
    .is_ok_and(|candidate| blocker.check_network_request(&candidate).should_block())
}
