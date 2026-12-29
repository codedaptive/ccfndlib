use serde_json::{json, Value};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

fn run(db: &Path, operation: &str, request: &Value) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_ccfnd"))
        .arg("--db").arg(db).arg(operation)
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped())
        .spawn().unwrap();
    child.stdin.take().unwrap().write_all(request.to_string().as_bytes()).unwrap();
    child.wait_with_output().unwrap()
}

fn success(output: Output) -> Value {
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    assert!(output.stderr.is_empty());
    assert_eq!(output.stdout.iter().filter(|&&b| b == b'\n').count(), 1);
    assert_eq!(output.stdout.last(), Some(&b'\n'));
    serde_json::from_slice(&output.stdout).unwrap()
}

fn failure(output: Output, kind: &str) {
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert_eq!(output.stderr, format!("{{\"error\":\"{kind}\"}}\n").as_bytes());
}

fn request() -> Value {
    json!({
        "source": "change:C7", "revision": " rev 1 ", "path": "src/file:28.rs",
        "by": "reviewer", "category": "test", "severity": 2,
        "evidence": " evidence with spaces ", "links": ["wo:W8", "ref: two"]
    })
}

#[test]
fn file_get_and_tally_round_trip_normalized_json() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("findings.sqlite");
    assert_eq!(success(run(&db, "tally", &json!({}))), json!({"observations":0,"obligations":0}));
    let filed = success(run(&db, "file", &request()));
    assert_eq!(filed["created"], true);
    let id = filed["id"].as_str().unwrap();
    assert!(!id.is_empty());
    let mut expected = request();
    expected["line"] = Value::Null;
    expected["dedupe_key"] = Value::Null;
    expected["obligation"] = Value::Null;
    expected["id"] = json!(id);
    expected["status"] = json!("open");
    assert_eq!(success(run(&db, "get", &json!({"id":id}))), expected);
    assert_eq!(success(run(&db, "tally", &json!({}))), json!({"observations":1,"obligations":0}));
    let mut no_links = request();
    no_links.as_object_mut().unwrap().remove("links");
    let second = success(run(&db, "file", &no_links));
    let second_id = second["id"].as_str().unwrap();
    let finding = success(run(&db, "get", &json!({"id":second_id})));
    assert_eq!(finding["links"], json!([]));
}

#[test]
fn errors_are_single_exact_json_objects_without_stdout() {
    failure(run(Path::new(""), "tally", &json!({})), "invalid");
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("findings.sqlite");
    let mut invalid = request();
    invalid["severity"] = json!(0);
    failure(run(&db, "file", &invalid), "invalid");
    failure(run(&db, "get", &json!({"id":"missing"})), "not_found");
    let mut accepted = request();
    accepted["dedupe_key"] = json!("key:1");
    accepted["obligation"] = json!({"id":"O3", "accepted_by":"owner"});
    let original = success(run(&db, "file", &accepted));
    accepted["obligation"] = Value::Null;
    failure(run(&db, "file", &accepted), "conflict");
    assert_eq!(success(run(&db, "tally", &json!({}))), json!({"observations":1,"obligations":1}));
    let found = success(run(&db, "get", &json!({"id":original["id"]})));
    assert_eq!(found["obligation"], json!({"id":"O3", "accepted_by":"owner"}));
    let damaged = dir.path().join("damaged.sqlite");
    std::fs::write(&damaged, b"damaged").unwrap();
    failure(run(&damaged, "tally", &json!({})), "storage");
    assert_eq!(std::fs::read(&damaged).unwrap(), b"damaged");
}
