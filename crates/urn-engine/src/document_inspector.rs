// SPDX-License-Identifier: MPL-2.0
//! Restricted local document inspection. No arbitrary actor dispatch.
use crate::{DocumentSources, ViewId};
use serde_json::{Value, json};

fn parse_sources(packet: &Value) -> Result<Vec<String>, &'static str> {
    let entries = packet["sources"]
        .as_array()
        .ok_or("invalid document sources")?;
    if entries.len() > 256 {
        return Err("document source list limit");
    }
    let mut sources = Vec::new();
    for entry in entries {
        let Some(raw) = entry["url"].as_str() else {
            continue;
        };
        if raw.len() > 4096 || raw.chars().any(char::is_control) {
            continue;
        }
        let Ok(mut url) = crate::Url::parse(raw) else {
            continue;
        };
        if !matches!(url.scheme(), "http" | "https") || url.host().is_none() {
            continue;
        }
        if url.set_username("").is_err() || url.set_password(None).is_err() {
            continue;
        }
        url.set_query(None);
        url.set_fragment(None);
        let clean = url.to_string();
        if clean.len() <= 1024 && !sources.contains(&clean) {
            sources.push(clean);
        }
    }
    Ok(sources)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Binding,
    Sources,
}
struct Pending {
    view: ViewId,
    stage: Stage,
    cancelled: bool,
}
#[derive(Default)]
struct Frontend {
    pending: Option<Pending>,
}
enum Outcome {
    Next(Value),
    Complete(DocumentSources),
    Discarded,
}

impl Frontend {
    fn begin(
        &mut self,
        view: ViewId,
        webview: Value,
        url: &crate::Url,
    ) -> Result<Value, &'static str> {
        if self.pending.is_some() {
            return Err("document inspection already outstanding");
        }
        if !matches!(url.scheme(), "http" | "https") {
            return Err("document inspection requires HTTP(S)");
        }
        self.pending = Some(Pending {
            view,
            stage: Stage::Binding,
            cancelled: false,
        });
        Ok(json!({"type":"urnBindDocument", "webview":webview, "url":url.as_str()}))
    }
    fn cancel(&mut self, view: Option<ViewId>) {
        if let Some(pending) = self.pending.as_mut() {
            if view.is_none() || view == Some(pending.view) {
                pending.cancelled = true;
            }
        }
    }
    fn response(&mut self, packet: &Value) -> Result<Outcome, &'static str> {
        let mut pending = self.pending.take().ok_or("unsolicited document reply")?;
        if packet["from"].as_str() != Some("urnDocument") {
            return Err("unexpected document reply");
        }
        if pending.cancelled {
            return Ok(Outcome::Discarded);
        }
        if packet.get("error").is_some() {
            return Err("document binding no longer valid");
        }
        match pending.stage {
            Stage::Binding => {
                if packet["bound"].as_bool() != Some(true) {
                    return Err("invalid document binding reply");
                }
                pending.stage = Stage::Sources;
                self.pending = Some(pending);
                Ok(Outcome::Next(json!({"type":"urnDocumentSources"})))
            }
            Stage::Sources => Ok(Outcome::Complete(DocumentSources {
                view: pending.view,
                sources: parse_sources(packet)?,
            })),
        }
    }
}

#[cfg(all(windows, feature = "local-debugger"))]
pub(crate) struct LocalDocumentInspector {
    client: servo::LocalDevtoolsClient,
    frontend: Frontend,
    deadline: Option<std::time::Instant>,
}
#[cfg(all(windows, feature = "local-debugger"))]
impl LocalDocumentInspector {
    pub(crate) fn new(client: servo::LocalDevtoolsClient) -> Self {
        Self {
            client,
            frontend: Frontend::default(),
            deadline: None,
        }
    }
    pub(crate) fn begin(
        &mut self,
        view: ViewId,
        webview: Value,
        url: &crate::Url,
    ) -> Result<(), &'static str> {
        if self.client.is_revoked() {
            return Err("document inspection revoked");
        }
        let request = self.frontend.begin(view, webview, url)?;
        self.send(&request)
    }
    fn send(&mut self, packet: &Value) -> Result<(), &'static str> {
        if self.client.send(packet).is_err() {
            self.client.revoke();
            self.frontend.pending = None;
            self.deadline = None;
            return Err("document inspection send failed");
        }
        self.deadline = Some(std::time::Instant::now() + std::time::Duration::from_secs(5));
        Ok(())
    }
    pub(crate) fn pending(&self) -> bool {
        self.frontend.pending.is_some()
    }
    pub(crate) fn cancel(&mut self, view: Option<ViewId>) {
        self.frontend.cancel(view);
    }
    pub(crate) fn poll(&mut self) -> Result<Option<DocumentSources>, &'static str> {
        if !self.pending() {
            return Ok(None);
        }
        if self.client.is_revoked()
            || self
                .deadline
                .is_some_and(|d| std::time::Instant::now() >= d)
        {
            self.client.revoke();
            self.frontend.pending = None;
            self.deadline = None;
            return Err("document inspection unavailable or timed out");
        }
        let packet = match self.client.receive(std::time::Duration::ZERO) {
            Ok(Some(packet)) => packet,
            Ok(None) => return Ok(None),
            Err(_) => {
                self.client.revoke();
                self.frontend.pending = None;
                self.deadline = None;
                return Err("document inspection receive failed");
            }
        };
        self.deadline = None;
        match self.frontend.response(&packet)? {
            Outcome::Next(next) => {
                self.send(&next)?;
                Ok(None)
            }
            Outcome::Complete(result) => Ok(Some(result)),
            Outcome::Discarded => Ok(None),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn explicit_bind_and_bounded_redacted_sources() {
        let mut f = Frontend::default();
        let url = crate::Url::parse("https://example.test/").unwrap();
        assert_eq!(
            f.begin(ViewId(1), json!([1, 2]), &url).unwrap()["type"],
            "urnBindDocument"
        );
        assert!(f.begin(ViewId(2), json!([3, 4]), &url).is_err());
        let Outcome::Next(next) = f
            .response(&json!({"from":"urnDocument","bound":true}))
            .unwrap()
        else {
            panic!()
        };
        assert_eq!(next["type"], "urnDocumentSources");
        let Outcome::Complete(result) = f
            .response(&json!({"from":"urnDocument","sources":[
                {"url":"https://user:secret@example.test/a.js?token=secret#secret"},
                {"url":"https://example.test/a.js"}, {"url":"data:text/javascript,private"}
            ]}))
            .unwrap()
        else {
            panic!()
        };
        assert_eq!(result.view, ViewId(1));
        assert_eq!(result.sources, vec!["https://example.test/a.js"]);
        assert!(parse_sources(&json!({"sources":vec![json!({});257]})).is_err());
    }
    #[test]
    fn cancellation_drains_reply_without_rebinding_or_revealing() {
        let mut f = Frontend::default();
        let url = crate::Url::parse("https://example.test/").unwrap();
        f.begin(ViewId(1), json!([1, 2]), &url).unwrap();
        f.cancel(Some(ViewId(2)));
        assert!(matches!(
            f.response(&json!({"from":"urnDocument","bound":true}))
                .unwrap(),
            Outcome::Next(_)
        ));
        f.cancel(None);
        assert!(matches!(
            f.response(&json!({"from":"urnDocument","sources":[]}))
                .unwrap(),
            Outcome::Discarded
        ));
        f.begin(ViewId(1), json!([1, 2]), &url).unwrap();
        f.cancel(Some(ViewId(1)));
        assert!(matches!(
            f.response(&json!({"from":"urnDocument","bound":true}))
                .unwrap(),
            Outcome::Discarded
        ));
        assert!(f.pending.is_none());
    }
}
