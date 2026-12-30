use serde_json::{json, Value};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

fn run(db: &Path, verb: &str, request: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_ccfnd"))
        .arg("--db").arg(db).arg(verb)
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped())
        .spawn().unwrap();
    child.stdin.take().unwrap().write_all(request.as_bytes()).unwrap();
    child.wait_with_output().unwrap()
}

fn guidance(directory: &Path, severity: u8) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_ccfnd"))
        .arg("guidance").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    child.stdin.take().unwrap().write_all(json!({"directory":directory,"severity":severity}).to_string().as_bytes()).unwrap();
    child.wait_with_output().unwrap()
}

fn success(output: Output) -> Value {
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    assert!(output.stderr.is_empty());
    assert_eq!(output.stdout.iter().filter(|&&byte| byte == b'\n').count(), 1);
    assert_eq!(output.stdout.last(), Some(&b'\n'));
    serde_json::from_slice(&output.stdout).unwrap()
}

fn failure(output: Output, status: i32, kind: &str) {
    assert_eq!(output.status.code(), Some(status));
    assert!(output.stdout.is_empty());
    assert_eq!(output.stderr, format!("{{\"error\":\"{kind}\"}}\n").as_bytes());
}

#[test]
fn rust_and_cli_return_the_same_finding_and_guidance() {
    let dir = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap();
    let db = dir.path().join("findings.sqlite");
    let input = json!({"source":"change:C7","revision":"rev","path":"src/lib.rs",
        "by":"reviewer","category":"test","severity":2,"evidence":"evidence",
        "dedupe_key":"parity","obligation":null});
    let filed = success(run(&db, "file", &input.to_string()));
    let id = filed["id"].as_str().unwrap();
    let request = json!({"id":id,"decision_id":"parity","actor":"reviewer",
        "action":"authorize","reason":"accepted","obligation_id":"O1","scope":"fix"});
    let store = ccfndlib::Store::open(&db).unwrap();
    let decision: ccfndlib::Decision = serde_json::from_value(request.clone()).unwrap();
    let expected = serde_json::to_value(store.decide(decision).unwrap()).unwrap();
    assert_eq!(success(run(&db, "decide", &request.to_string())), expected);
    assert_eq!(success(run(&db, "get", &json!({"id":id}).to_string())), expected);
    assert!(expected.get("owner").is_none());
    assert!(expected.get("group_id").is_none());
    let config = dir.path().join(".code-chi/findings.toml");
    assert_eq!(success(guidance(dir.path(), 2)), json!({"human_review":null}));
    assert!(!config.parent().unwrap().exists());
    std::fs::create_dir(config.parent().unwrap()).unwrap();
    std::fs::write(&config, "human_review_severities = [1, 3]\n").unwrap();
    assert_eq!(success(guidance(dir.path(), 1)), json!({"human_review":true}));
    assert_eq!(success(guidance(dir.path(), 2)), json!({"human_review":false}));
    assert_eq!(ccfndlib::review_guidance(dir.path(), 2).unwrap(), Some(false));
    std::fs::write(&config, "human_review_severities = []\n").unwrap();
    assert_eq!(success(guidance(dir.path(), 1)), json!({"human_review":false}));
    std::fs::write(&config, "human_review_severities = [\n").unwrap();
    failure(guidance(dir.path(), 2), 1, "invalid");
}

#[test]
fn authorize_first() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("findings.sqlite");
    let input = json!({"source":"change:C7","revision":"a61fe92","path":"src/lib.rs",
        "line":28,"by":"reviewer","category":"test","severity":2,
        "evidence":"Missing empty case","dedupe_key":"empty-case","links":[],"obligation":null});
    let first = success(run(&db, "file", &input.to_string()));
    assert_eq!(first["created"], true);
    let id = first["id"].as_str().unwrap();
    assert!(!id.is_empty());
    let decision = json!({"id":id,"decision_id":"D7","actor":"designer",
        "action":"authorize","reason":"Confirmed missing case","obligation_id":"O3",
        "scope":"Cover the empty input case"});
    let authorized = success(run(&db, "decide", &decision.to_string()));
    assert_eq!(authorized["id"], id);
    assert_eq!(authorized["status"], "authorized");
    assert_eq!(authorized["obligation"], json!({"id":"O3","accepted_by":"designer"}));
    let history = authorized["history"].as_array().unwrap();
    assert_eq!(history.len(), 1);
    for (key, value) in decision.as_object().unwrap() {
        assert_eq!(&history[0][key], value);
    }
    let time = history[0]["time"].as_str().unwrap();
    assert!(time.contains('T') && time.ends_with('Z'));
    let reordered_file = r#"{"obligation":null,"links":[],"dedupe_key":"empty-case","evidence":"Missing empty case","severity":2,"category":"test","by":"reviewer","line":28,"path":"src/lib.rs","revision":"a61fe92","source":"change:C7"}"#;
    assert_eq!(success(run(&db, "file", reordered_file)), json!({"id":id,"created":false}));
    let reordered = format!("{{\"scope\":\"Cover the empty input case\",\"obligation_id\":\"O3\",\"reason\":\"Confirmed missing case\",\"action\":\"authorize\",\"actor\":\"designer\",\"decision_id\":\"D7\",\"id\":{}}}", json!(id));
    assert_eq!(success(run(&db, "decide", &reordered)), authorized);
    let mut tokenless = decision.clone();
    tokenless.as_object_mut().unwrap().remove("decision_id");
    assert_eq!(success(run(&db, "decide", &tokenless.to_string())), authorized);
    let mut changed = decision.clone();
    changed["reason"] = json!("different");
    failure(run(&db, "decide", &changed.to_string()), 1, "conflict");
    assert_eq!(success(run(&db, "get", &json!({"id":id}).to_string())), authorized);
    assert_eq!(success(run(&db, "tally", "{}")), json!({"observations":1,"obligations":1}));

    let mut second_input = input.clone();
    second_input["dedupe_key"] = json!("second");
    let second = success(run(&db, "file", &second_input.to_string()));
    let second_id = second["id"].as_str().unwrap();
    assert_ne!(id, second_id);
    let linked = success(run(&db, "decide", &json!({"id":second_id,"actor":"designer",
        "action":"link","reason":"Existing work","work_id":"work:W1"}).to_string()));
    assert_eq!(linked["links"], json!(["work:W1"]));
    assert_eq!(linked["obligation"], Value::Null);
    assert_eq!(success(run(&db, "tally", "{}")), json!({"observations":2,"obligations":1}));
    failure(run(&db, "decide", &json!({"id":second_id,"actor":"designer","action":"dismiss"}).to_string()), 1, "invalid");
    assert_eq!(success(run(&db, "get", &json!({"id":second_id}).to_string())), linked);
    let dismissed = success(run(&db, "decide", &json!({"id":second_id,"actor":"designer",
        "action":"dismiss","reason":"Not actionable"}).to_string()));
    assert_eq!(dismissed["status"], "dismissed");
    assert_eq!(dismissed["history"][1]["actor"], "designer");
    assert_eq!(dismissed["history"][1]["reason"], "Not actionable");
    failure(run(&db, "decide", &json!({"id":second_id,"actor":"designer","action":"authorize",
        "reason":"Too late","obligation_id":"O4","scope":"Work"}).to_string()), 2, "conflict");
    assert_eq!(success(run(&db, "get", &json!({"id":second_id}).to_string())), dismissed);
    assert_eq!(success(run(&db, "tally", "{}")), json!({"observations":2,"obligations":1}));
}
