//! The legacy Arena event ledger, kept as typed envelope fields plus flattened
//! JSON payload. Stable sequence numbers make Rust traces directly comparable
//! with old `practice.json` / `cases` windows.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ControlEvent {
    pub seq: u64,
    /// Legacy JSON key is `time`, in floating-point milliseconds.
    #[serde(rename = "time")]
    pub time_ms: f64,
    pub cast: Option<u32>,
    pub skill: u32,
    pub entity: u64,
    pub parent: Option<u64>,
    pub phase: String,
    pub frame: Option<i32>,
    pub kind: String,
    #[serde(flatten)]
    pub fields: BTreeMap<String, Value>,
}

#[derive(Clone, Copy, Debug)]
pub struct EventOrigin<'a> {
    pub cast: Option<u32>,
    pub skill: u32,
    pub entity: u64,
    pub parent: Option<u64>,
    pub phase: &'a str,
    pub frame: Option<i32>,
}

#[derive(Clone, Debug, Default)]
pub struct EventLog {
    events: Vec<ControlEvent>,
}

impl EventLog {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn events(&self) -> &[ControlEvent] {
        &self.events
    }

    pub fn len(&self) -> usize {
        self.events.len()
    }

    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    /// Append one event and return its assigned 1-based `seq`.
    pub fn record(
        &mut self,
        time_ms: f64,
        kind: impl Into<String>,
        origin: EventOrigin<'_>,
        fields: impl IntoIterator<Item = (impl Into<String>, Value)>,
    ) -> u64 {
        let seq = self.events.len() as u64 + 1;
        self.events.push(ControlEvent {
            seq,
            time_ms,
            cast: origin.cast,
            skill: origin.skill,
            entity: origin.entity,
            parent: origin.parent,
            phase: origin.phase.to_owned(),
            frame: origin.frame,
            kind: kind.into(),
            fields: fields
                .into_iter()
                .map(|(key, value)| (key.into(), value))
                .collect(),
        });
        seq
    }

    pub fn to_json_lines(&self) -> Vec<String> {
        self.events
            .iter()
            .map(|event| serde_json::to_string(event).expect("event serializes"))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn event_ledger_numbers_stably_and_flattens_payload_fields() {
        let mut log = EventLog::new();
        let origin = EventOrigin {
            cast: Some(1),
            skill: 103,
            entity: 0,
            parent: None,
            phase: "make",
            frame: None,
        };
        assert_eq!(log.record(0.0, "begin", origin, [("dir", json!(1))]), 1);
        let origin = EventOrigin {
            entity: 7,
            parent: Some(0),
            phase: "thrust",
            frame: Some(3),
            ..origin
        };
        assert_eq!(
            log.record(
                195.0,
                "frame",
                origin,
                [("clock", json!(23.0)), ("cycle", json!(0))]
            ),
            2
        );
        assert_eq!(log.len(), 2);
        let value = serde_json::to_value(&log.events()[0]).unwrap();
        assert_eq!(value["seq"], 1);
        assert_eq!(value["time"], 0.0);
        assert_eq!(value["cast"], 1);
        assert_eq!(value["kind"], "begin");
        assert_eq!(value["phase"], "make");
        assert_eq!(value["dir"], 1);
        assert!(value.get("fields").is_none());
        let second = serde_json::to_value(&log.events()[1]).unwrap();
        assert_eq!(second["parent"], 0);
        assert_eq!(second["frame"], 3);
        assert_eq!(second["clock"], 23.0);
        assert!(log.to_json_lines()[1].contains("\"cycle\":0"));
    }
}
