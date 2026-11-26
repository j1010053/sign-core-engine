use std::io::{self, Write};
use std::sync::{Arc, Mutex};

use conlang_observability::{request_span, subscriber};
use serde_json::Value;

#[derive(Clone, Default)]
struct Buffer(Arc<Mutex<Vec<u8>>>);

impl Write for Buffer {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn capture(filter: &str, work: impl FnOnce()) -> Vec<Value> {
    let buffer = Buffer::default();
    let writer = buffer.clone();
    let subscriber = subscriber(filter, move || writer.clone()).unwrap();
    tracing::subscriber::with_default(subscriber, work);
    let bytes = buffer.0.lock().unwrap();
    String::from_utf8_lossy(&bytes)
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

#[test]
fn one_module_does_not_enable_siblings_or_dependencies() {
    let events = capture("language::system=debug", || {
        let _request = request_span("test").entered();
        tracing::debug!(target: "language::system", phase = "compile");
        tracing::debug!(target: "language::system::phon", phase = "realize");
        tracing::debug!(target: "language::parser", phase = "parse");
        tracing::error!(target: "persistence::store", error = "not enabled");
    });
    let targets: Vec<_> = events
        .iter()
        .map(|event| event["target"].as_str().unwrap())
        .collect();
    assert!(targets.contains(&"language::system"));
    assert!(targets.contains(&"language::system::phon"));
    assert!(!targets.contains(&"language::parser"));
    assert!(!targets.contains(&"persistence::store"));
}

#[test]
fn child_can_be_disabled_without_disabling_parent() {
    let events = capture("changeset=debug,changeset::format::syntax=off", || {
        tracing::debug!(target: "changeset::edit", operation = "update");
        tracing::error!(target: "changeset::format::syntax", error = "hidden");
        tracing::debug!(target: "changeset::format::resolve", operation = "resolve");
    });
    assert_eq!(events.len(), 2);
    assert!(events
        .iter()
        .all(|event| event["target"] != "changeset::format::syntax"));
}

#[test]
fn disabled_configuration_is_silent_even_on_error() {
    for filter in ["", "  ", "off"] {
        assert!(capture(filter, || {
            let _request = request_span("test").entered();
            tracing::error!(target: "language::system", error = "unchanged business error");
        })
        .is_empty());
    }
}

#[test]
fn errors_and_nested_modules_share_the_request_id() {
    let events = capture("app=debug,language=debug", || {
        for _ in 0..2 {
            let _request = request_span("test").entered();
            let _service = tracing::debug_span!(target: "app::preview", "preview").entered();
            tracing::debug!(target: "app::preview", phase = "entry");
            tracing::error!(target: "language::system", error = "invalid filler");
        }
    });
    let business: Vec<_> = events
        .iter()
        .filter(|event| {
            event["fields"]["phase"] == "entry" || event["fields"]["error"] == "invalid filler"
        })
        .collect();
    let ids: Vec<_> = business
        .iter()
        .map(|event| {
            event["spans"]
                .as_array()
                .unwrap()
                .iter()
                .find_map(|span| span["trace_id"].as_str())
                .unwrap()
        })
        .collect();
    assert_eq!(ids.len(), 4);
    assert_eq!(ids[0], ids[1]);
    assert_eq!(ids[2], ids[3]);
    assert_ne!(ids[0], ids[2]);
}

#[test]
fn malformed_configuration_is_not_silently_broadened() {
    assert!(subscriber("language=not_a_level", io::sink).is_err());
}
