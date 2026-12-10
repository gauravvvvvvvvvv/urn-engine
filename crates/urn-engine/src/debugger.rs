// SPDX-License-Identifier: MPL-2.0
//! Typed local actor frontend for an isolated synthetic debugging session.
//! No listener or arbitrary page evaluation. Actor IDs are discovered from
//! the existing protocol; callers must not provide renderer-selected IDs.
use serde_json::{Value, json};
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DebugAction {
    Discover,
    Attach,
    Pause,
    Resume,
    StepIn,
    StepOver,
    StepOut,
    Sources,
}

#[derive(Default)]
pub(crate) struct Frontend {
    tab: Option<String>,
    thread: Option<String>,
    watcher: Option<String>,
    breakpoints: Option<String>,
    sources: Vec<String>,
    pending: Option<(String, &'static str)>,
}
fn actor(v: &Value) -> Option<String> {
    let s = v.as_str()?;
    (!s.is_empty()
        && s.len() <= 128
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b'/')))
    .then(|| s.to_owned())
}
impl Frontend {
    fn request(
        &mut self,
        id: String,
        kind: &'static str,
        extra: Value,
    ) -> Result<Value, &'static str> {
        if self.pending.is_some() {
            return Err("actor request outstanding");
        }
        let mut packet = json!({"to":id,"type":kind});
        if let Some(fields) = extra.as_object() {
            for (key, value) in fields {
                packet[key] = value.clone();
            }
        }
        self.pending = Some((id, kind));
        Ok(packet)
    }
    pub(crate) fn action(&mut self, action: DebugAction) -> Result<Value, &'static str> {
        use DebugAction::*;
        if action == Discover {
            if self.pending.is_some() {
                return Err("actor request outstanding");
            }
            *self = Self::default();
            return self.request("root".into(), "listTabs", json!({}));
        }
        let thread = self
            .thread
            .clone()
            .ok_or("discover one synthetic tab first")?;
        let (kind, extra) = match action {
            Attach => ("attach", json!({})),
            Pause => ("interrupt", json!({})),
            Resume => ("resume", json!({})),
            StepIn => ("resume", json!({"resumeLimit":{"type":"step"}})),
            StepOver => ("resume", json!({"resumeLimit":{"type":"next"}})),
            StepOut => ("resume", json!({"resumeLimit":{"type":"finish"}})),
            Sources => ("sources", json!({})),
            Discover => unreachable!(),
        };
        self.request(thread, kind, extra)
    }
    pub(crate) fn breakpoint(
        &mut self,
        source: &str,
        line: u32,
        column: u32,
        remove: bool,
    ) -> Result<Value, &'static str> {
        if line == 0 || !self.sources.iter().any(|s| s == source) {
            return Err("select an enumerated source and positive line");
        }
        let id = self
            .breakpoints
            .clone()
            .ok_or("discover breakpoint actor first")?;
        self.request(
            id,
            if remove {
                "removeBreakpoint"
            } else {
                "setBreakpoint"
            },
            json!({"location":{"sourceUrl":source,"line":line,"column":column}}),
        )
    }
    /// Return the next discovery request, if any. Event packets are not
    /// acknowledgements; only a final reply without a type clears pending.
    pub(crate) fn response(&mut self, packet: &Value) -> Result<Option<Value>, &'static str> {
        if packet.get("type").is_some() || packet.get("applicationType").is_some() {
            return Ok(None);
        }
        let Some((from, kind)) = self.pending.clone() else {
            return Ok(None);
        };
        if packet["from"].as_str() != Some(&from) {
            return Ok(None);
        }
        self.pending = None;
        if packet.get("error").is_some() {
            return Err("actor rejected command");
        }
        match kind {
            "listTabs" => {
                let tabs = packet["tabs"].as_array().ok_or("invalid tabs")?;
                if tabs.len() != 1 {
                    return Err("debug fixture requires exactly one tab");
                }
                let id = actor(&tabs[0]["actor"]).ok_or("invalid tab actor")?;
                self.tab = Some(id.clone());
                self.request(id, "getTarget", json!({})).map(Some)
            }
            "getTarget" => {
                self.thread =
                    Some(actor(&packet["frame"]["threadActor"]).ok_or("invalid thread actor")?);
                self.request(
                    self.tab.clone().ok_or("missing tab")?,
                    "getWatcher",
                    json!({}),
                )
                .map(Some)
            }
            "getWatcher" => {
                let watcher = actor(&packet["actor"]).ok_or("invalid watcher")?;
                self.watcher = Some(watcher.clone());
                self.request(watcher, "getBreakpointListActor", json!({}))
                    .map(Some)
            }
            "getBreakpointListActor" => {
                self.breakpoints = Some(
                    actor(&packet["breakpointList"]["actor"]).ok_or("invalid breakpoint actor")?,
                );
                Ok(None)
            }
            "sources" => {
                let sources = packet["sources"].as_array().ok_or("invalid sources")?;
                if sources.len() > 256 {
                    return Err("source list limit");
                }
                self.sources = sources
                    .iter()
                    .filter_map(|v| v["url"].as_str())
                    .filter(|s| s.len() <= 4096)
                    .map(str::to_owned)
                    .collect();
                Ok(None)
            }
            _ => Ok(None),
        }
    }
}

#[cfg(all(windows, feature = "local-debugger"))]
pub(crate) struct LocalDebugger {
    client: servo::LocalDevtoolsClient,
    frontend: Frontend,
    deadline: Option<std::time::Instant>,
}
#[cfg(all(windows, feature = "local-debugger"))]
impl LocalDebugger {
    pub(crate) fn new(client: servo::LocalDevtoolsClient) -> Self {
        Self {
            client,
            frontend: Frontend::default(),
            deadline: None,
        }
    }
    pub(crate) fn action(&mut self, action: DebugAction) -> Result<(), &'static str> {
        let request = self.frontend.action(action)?;
        self.send(&request)
    }
    pub(crate) fn breakpoint(
        &mut self,
        source: &str,
        line: u32,
        column: u32,
        remove: bool,
    ) -> Result<(), &'static str> {
        let request = self.frontend.breakpoint(source, line, column, remove)?;
        self.send(&request)
    }
    fn send(&mut self, request: &Value) -> Result<(), &'static str> {
        if self.client.send(request).is_err() {
            self.client.revoke();
            return Err("local actor send failed");
        }
        self.deadline = Some(std::time::Instant::now() + Duration::from_secs(10));
        Ok(())
    }
    pub(crate) fn poll(&mut self) -> Result<Option<Value>, &'static str> {
        if self.client.is_revoked() {
            return Err("local actor session revoked");
        }
        if self
            .deadline
            .is_some_and(|deadline| std::time::Instant::now() >= deadline)
        {
            self.client.revoke();
            return Err("local actor command timed out");
        }
        let Some(packet) = self
            .client
            .receive(Duration::ZERO)
            .map_err(|_| "local actor receive failed")?
        else {
            return Ok(None);
        };
        match self.frontend.response(&packet) {
            Ok(Some(next)) => self.send(&next)?,
            Ok(None) => {
                if self.frontend.pending.is_none() {
                    self.deadline = None;
                }
            }
            Err(error) => {
                self.client.revoke();
                return Err(error);
            }
        }
        Ok(Some(packet))
    }
    pub(crate) fn pending(&self) -> bool {
        self.frontend.pending.is_some()
    }
    pub(crate) fn revoke(&self) {
        self.client.revoke();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn discover() -> Frontend {
        let mut f = Frontend::default();
        assert_eq!(
            f.action(DebugAction::Discover).unwrap(),
            json!({"to":"root","type":"listTabs"})
        );
        assert_eq!(
            f.response(&json!({"from":"root","tabs":[{"actor":"tab1"}]}))
                .unwrap()
                .unwrap()["type"],
            "getTarget"
        );
        assert_eq!(
            f.response(&json!({"from":"tab1","frame":{"threadActor":"thread1"}}))
                .unwrap()
                .unwrap()["type"],
            "getWatcher"
        );
        assert_eq!(
            f.response(&json!({"from":"tab1","actor":"watcher1"}))
                .unwrap()
                .unwrap()["type"],
            "getBreakpointListActor"
        );
        f.response(&json!({"from":"watcher1","breakpointList":{"actor":"breakpoint1"}}))
            .unwrap();
        f
    }
    #[test]
    fn typed_breakpoint_and_step_packets() {
        let mut f = discover();
        f.action(DebugAction::Sources).unwrap();
        f.response(&json!({"from":"thread1","sources":[{"url":"http://127.0.0.1/script.js"}]}))
            .unwrap();
        assert!(f.breakpoint("unknown", 1, 0, false).is_err());
        assert_eq!(
            f.breakpoint("http://127.0.0.1/script.js", 4, 0, false)
                .unwrap()["location"]["line"],
            4
        );
        f.response(&json!({"from":"breakpoint1"})).unwrap();
        for (action, limit) in [
            (DebugAction::StepIn, "step"),
            (DebugAction::StepOver, "next"),
            (DebugAction::StepOut, "finish"),
        ] {
            assert_eq!(f.action(action).unwrap()["resumeLimit"]["type"], limit);
            f.response(&json!({"from":"thread1","type":"resumed"}))
                .unwrap();
            assert!(f.action(DebugAction::Pause).is_err());
            f.response(&json!({"from":"thread1"})).unwrap();
        }
    }
    #[test]
    fn rejects_multiple_tabs_and_unrelated_reply() {
        let mut f = Frontend::default();
        f.action(DebugAction::Discover).unwrap();
        assert!(
            f.response(&json!({"from":"unexpected","tabs":[]}))
                .unwrap()
                .is_none()
        );
        assert!(f.action(DebugAction::Discover).is_err());
        assert!(
            f.response(&json!({"from":"root","tabs":[{"actor":"a"},{"actor":"b"}]}))
                .is_err()
        );
        assert!(f.action(DebugAction::Pause).is_err());
    }
}
