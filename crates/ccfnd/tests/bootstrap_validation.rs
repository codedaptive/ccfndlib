use serde_json::{json, Value};
use std::collections::HashSet;
use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const OBSERVATIONS: usize = 1_000;
const UNACCEPTED: usize = 500;

struct Cli {
    repository: PathBuf,
    db: PathBuf,
    invocations: usize,
}

impl Cli {
    fn call(&mut self, operation: &str, request: &Value) -> Value {
        let mut child = Command::new(env!("CARGO_BIN_EXE_ccfnd"))
            .current_dir(&self.repository)
            .arg("--db")
            .arg(&self.db)
            .arg(operation)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(request.to_string().as_bytes())
            .unwrap();
        let output = child.wait_with_output().unwrap();
        assert!(
            output.status.success(),
            "{operation} {request}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(output.stderr.is_empty());
        self.invocations += 1;
        serde_json::from_slice(&output.stdout).unwrap()
    }
}

fn input(index: usize) -> Value {
    let obligation = index.checked_sub(UNACCEPTED).map(|accepted| {
        json!({"id": format!("O{}", accepted / 2), "accepted_by": "validation-owner"})
    });
    json!({
        "source": "validation:bootstrap",
        "revision": "fixture-v1",
        "path": "src/fixture.rs",
        "line": index + 1,
        "by": "validation-reviewer",
        "category": "test",
        "severity": 2,
        "evidence": format!("fixture observation {index}"),
        "dedupe_key": format!("validation:{index}"),
        "obligation": obligation
    })
}

fn normalized(input: &Value, id: &str) -> Value {
    let mut record = input.clone();
    record["links"] = json!([]);
    record["id"] = json!(id);
    record["status"] = json!("open");
    record
}

fn file_initial(cli: &mut Cli, inputs: &[Value]) -> Vec<String> {
    inputs
        .iter()
        .map(|input| {
            let filed = cli.call("file", input);
            let id = filed["id"].as_str().unwrap();
            assert!(!id.is_empty());
            assert_eq!(filed, json!({"id": id, "created": true}));
            id.to_owned()
        })
        .collect()
}

fn file_retries(cli: &mut Cli, inputs: &[Value], ids: &[String]) {
    for (input, id) in inputs.iter().zip(ids) {
        assert_eq!(cli.call("file", input), json!({"id": id, "created": false}));
    }
}

fn count_mismatches(cli: &mut Cli, records: &[Value]) -> usize {
    records
        .iter()
        .filter(|record| cli.call("get", &json!({"id": record["id"]})) != **record)
        .count()
}

fn timed<T>(phase: impl FnOnce() -> T) -> (T, Duration) {
    let start = Instant::now();
    let result = phase();
    (result, start.elapsed())
}

fn file_bytes(db: &Path, suffix: &str) -> u64 {
    let mut name = db.as_os_str().to_owned();
    name.push(suffix);
    match fs::metadata(&name) {
        Ok(metadata) => metadata.len(),
        Err(error) if error.kind() == ErrorKind::NotFound => 0,
        Err(error) => panic!("{}: {error}", Path::new(&name).display()),
    }
}

fn database_bytes(db: &Path) -> Vec<u64> {
    let mut bytes: Vec<u64> = ["", "-wal", "-shm", "-journal"]
        .iter()
        .map(|suffix| file_bytes(db, suffix))
        .collect();
    bytes.push(bytes.iter().sum());
    bytes
}

fn report_bytes(before: &[u64], initial: &[u64], after: &[u64]) {
    let labels = ["database", "-wal", "-shm", "-journal", "total"];
    for (index, label) in labels.iter().enumerate() {
        println!(
            "bytes {label}: before={} after_initial={} after={} growth={:+}",
            before[index],
            initial[index],
            after[index],
            i128::from(after[index]) - i128::from(before[index])
        );
    }
}

#[test]
#[ignore]
fn bootstrap_validation() {
    let directory = tempfile::Builder::new()
        .prefix("bootstrap-validation-")
        .tempdir_in(env!("CARGO_MANIFEST_DIR"))
        .unwrap();
    let git = Command::new("git")
        .args(["init", "--quiet"])
        .current_dir(directory.path())
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .status()
        .unwrap();
    assert!(git.success());
    let mut cli = Cli {
        repository: directory.path().to_owned(),
        db: directory.path().join("findings.sqlite"),
        invocations: 0,
    };
    assert!(!cli.db.exists());
    let inputs: Vec<Value> = (0..OBSERVATIONS).map(input).collect();
    let bytes_before = database_bytes(&cli.db);

    let (ids, file_time) = timed(|| file_initial(&mut cli, &inputs));
    let bytes_initial = database_bytes(&cli.db);
    assert_eq!(ids.len(), OBSERVATIONS);
    assert_eq!(ids.iter().collect::<HashSet<_>>().len(), OBSERVATIONS);
    let records: Vec<Value> = inputs
        .iter()
        .zip(&ids)
        .map(|(input, id)| normalized(input, id))
        .collect();

    let (tally_before, tally_before_time) = timed(|| cli.call("tally", &json!({})));
    let (mismatches_before, get_before_time) = timed(|| count_mismatches(&mut cli, &records));
    let ((), retry_time) = timed(|| file_retries(&mut cli, &inputs, &ids));
    let (tally_after, tally_after_time) = timed(|| cli.call("tally", &json!({})));
    let (mismatches_after, get_after_time) = timed(|| count_mismatches(&mut cli, &records));
    let bytes_after = database_bytes(&cli.db);

    println!("invocations: {}", cli.invocations);
    println!("tally before retry: {tally_before}");
    println!("tally after retry: {tally_after}");
    println!("mismatches before retry: {mismatches_before}");
    println!("mismatches after retry: {mismatches_after}");
    println!("elapsed file: {file_time:?}");
    println!("elapsed tally before retry: {tally_before_time:?}");
    println!("elapsed get before retry: {get_before_time:?}");
    println!("elapsed retry: {retry_time:?}");
    println!("elapsed tally after retry: {tally_after_time:?}");
    println!("elapsed get after retry: {get_after_time:?}");
    report_bytes(&bytes_before, &bytes_initial, &bytes_after);

    let expected_tally = json!({"observations": 1_000, "obligations": 250});
    assert_eq!(tally_before, expected_tally);
    assert_eq!(tally_after, expected_tally);
    assert_eq!(mismatches_before, 0);
    assert_eq!(mismatches_after, 0);
    assert_eq!(cli.invocations, 4_002);
}
