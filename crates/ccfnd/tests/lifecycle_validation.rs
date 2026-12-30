use serde_json::{json, Value};
use std::collections::HashSet;
use std::fs;
use std::io::{ErrorKind, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Instant;

fn call(db: &Path, verb: &str, request: &Value) -> Value {
    let mut child = Command::new(env!("CARGO_BIN_EXE_ccfnd"))
        .arg("--db").arg(db).arg(verb).stdin(Stdio::piped())
        .stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    child.stdin.take().unwrap().write_all(request.to_string().as_bytes()).unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{verb} {request}: {}", String::from_utf8_lossy(&output.stderr));
    assert!(output.stderr.is_empty());
    assert_eq!(output.stdout.last(), Some(&b'\n'));
    serde_json::from_slice(&output.stdout).unwrap()
}

fn bytes(db: &Path) -> Vec<u64> {
    ["", "-wal", "-shm", "-journal"].iter().map(|suffix| {
        let mut path = db.as_os_str().to_owned();
        path.push(suffix);
        match fs::metadata(path) {
            Ok(metadata) => metadata.len(),
            Err(error) if error.kind() == ErrorKind::NotFound => 0,
            Err(error) => panic!("{error}"),
        }
    }).collect()
}

#[test]
#[ignore]
fn lifecycle_validation() {
    let dir = tempfile::Builder::new().prefix("lifecycle-validation-")
        .tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap();
    let db = dir.path().join("findings.sqlite");
    let before = bytes(&db);
    let inputs: Vec<_> = (0..1_000).map(|i| json!({
        "source":"validation:lifecycle","revision":"fixture-v1","path":"src/fixture.rs",
        "line":i+1,"by":"reviewer","category":"test","severity":2,
        "evidence":format!("observation {i}"),"dedupe_key":format!("key:{i}"),"obligation":null
    })).collect();
    let start = Instant::now();
    let ids: Vec<String> = inputs.iter().map(|input| {
        let result = call(&db, "file", input);
        assert_eq!(result["created"], true);
        let id = result["id"].as_str().unwrap();
        assert!(!id.is_empty());
        id.to_owned()
    }).collect();
    let filing_time = start.elapsed();
    assert_eq!(ids.iter().collect::<HashSet<_>>().len(), 1_000);
    assert_eq!(call(&db, "tally", &json!({})), json!({"observations":1000,"obligations":0}));
    let filed_bytes = bytes(&db);
    let decisions: Vec<_> = ids.iter().take(500).enumerate().map(|(i, id)| json!({
        "id":id,"decision_id":format!("decision:{i}"),"actor":"owner","action":"authorize",
        "reason":"accepted","obligation_id":format!("O{}",i/2),"scope":"fix"
    })).collect();
    let start = Instant::now();
    for request in &decisions {
        let result = call(&db, "decide", request);
        assert_eq!(result["status"], "authorized");
        assert_eq!(result["obligation"]["id"], request["obligation_id"]);
        assert_eq!(result["obligation"]["accepted_by"], "owner");
        assert_eq!(result["history"].as_array().unwrap().len(), 1);
    }
    let transition_time = start.elapsed();
    assert_eq!(call(&db, "tally", &json!({})), json!({"observations":1000,"obligations":250}));
    let start = Instant::now();
    let records: Vec<_> = ids.iter().map(|id| call(&db, "get", &json!({"id":id}))).collect();
    let read_time = start.elapsed();
    assert_eq!(records.len(), 1_000);
    for (i, record) in records.iter().enumerate() {
        assert_eq!(record["id"], ids[i]);
        assert_eq!(record["evidence"], inputs[i]["evidence"]);
        assert_eq!(record["dedupe_key"], inputs[i]["dedupe_key"]);
        assert_eq!(record["status"], if i < 500 { "authorized" } else { "open" });
    }
    let start = Instant::now();
    for (input, id) in inputs.iter().zip(&ids) {
        assert_eq!(call(&db, "file", input), json!({"id":id,"created":false}));
    }
    for (index, request) in decisions.iter().enumerate() {
        assert_eq!(call(&db, "decide", request), records[index]);
    }
    let replay_time = start.elapsed();
    assert_eq!(call(&db, "tally", &json!({})), json!({"observations":1000,"obligations":250}));
    let start = Instant::now();
    let after: Vec<_> = ids.iter().map(|id| call(&db, "get", &json!({"id":id}))).collect();
    let reread_time = start.elapsed();
    let mismatches = records.iter().zip(&after).filter(|(a,b)| a != b).count();
    assert_eq!(after.len(), 1_000);
    assert_eq!(mismatches, 0);
    let final_bytes = bytes(&db);
    println!("tallies initial=1000/0 transitioned=1000/250 replayed=1000/250 mismatches={mismatches}");
    println!("elapsed filing={filing_time:?} transitions={transition_time:?} read={read_time:?} replay={replay_time:?} reread={reread_time:?}");
    for (i, label) in ["database", "wal", "shm", "journal"].iter().enumerate() {
        println!("bytes {label} initial={} filed={} final={}", before[i], filed_bytes[i], final_bytes[i]);
    }
}
