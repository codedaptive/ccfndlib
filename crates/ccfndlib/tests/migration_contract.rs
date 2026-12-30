use ccfndlib::{Action, Decision, Error, Store};
use rusqlite::Connection;
use serde_json::to_value;

const BOOTSTRAP_SCHEMA: &str = "CREATE TABLE findings (
    id INTEGER PRIMARY KEY,
    source TEXT NOT NULL,
    revision TEXT NOT NULL,
    path TEXT NOT NULL,
    line TEXT,
    reporter TEXT NOT NULL,
    category TEXT NOT NULL,
    severity INTEGER NOT NULL CHECK (severity BETWEEN 1 AND 3),
    evidence TEXT NOT NULL,
    dedupe_key TEXT,
    links TEXT NOT NULL CHECK (json_type(links) = 'array'),
    obligation_id TEXT,
    accepted_by TEXT,
    CHECK ((obligation_id IS NULL) = (accepted_by IS NULL)),
    UNIQUE (source, dedupe_key)
) STRICT";

#[test]
fn open_migrates_authentic_bootstrap_and_preserves_filing_identity() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("findings.sqlite");
    let connection = Connection::open(&path).unwrap();
    connection.execute(BOOTSTRAP_SCHEMA, []).unwrap();
    for (id, key, obligation, actor) in [(11, "a", Some("O1"), Some("alice")),
        (12, "b", Some("O1"), Some("alice")), (20, "c", None, None)] {
        connection.execute("INSERT INTO findings VALUES (?1,'change:C7','rev','src/lib.rs','7','reviewer','test',2,'original evidence',?2,'[\"work:existing\"]',?3,?4)",
            (id, key, obligation, actor)).unwrap();
    }
    drop(connection);
    let store = Store::open(&path).unwrap();
    assert_eq!((store.tally().unwrap().observations, store.tally().unwrap().obligations), (3, 1));
    for id in ["11", "12", "20"] {
        let found = store.get(id).unwrap();
        assert_eq!(found.id, id);
        assert_eq!(found.status, "open");
        assert_eq!(found.input.by, "reviewer");
        assert_eq!(found.input.line, Some(7));
        assert_eq!(found.input.evidence, "original evidence");
        assert_eq!(found.input.links, ["work:existing"]);
        assert!(found.history.is_empty());
    }
    let original = store.get("20").unwrap().input;
    assert!(original.obligation.is_none());
    assert_eq!(store.get("11").unwrap().input.obligation.unwrap().id, "O1");
    assert_eq!(store.get("12").unwrap().input.obligation.unwrap().accepted_by, "alice");
    store.decide(Decision { id: "20".into(), decision_id: Some("authorize".into()), actor: "bob".into(),
        reason: "Accepted".into(), evidence: None,
        action: Action::Authorize { obligation_id: "O2".into(), scope: "fix".into() } }).unwrap();
    let replay = store.file(original.clone()).unwrap();
    assert_eq!(replay.id, "20");
    assert!(!replay.created);
    let current = to_value(store.get("20").unwrap()).unwrap();
    let mut contradictory = original;
    contradictory.obligation = store.get("20").unwrap().input.obligation;
    assert_eq!(store.file(contradictory).err().unwrap().kind(), "conflict");
    assert_eq!(to_value(store.get("20").unwrap()).unwrap(), current);
    drop(store);
    let reopened = Store::open(&path).unwrap();
    assert_eq!(to_value(reopened.get("20").unwrap()).unwrap(), current);
    assert_eq!((reopened.tally().unwrap().observations, reopened.tally().unwrap().obligations), (3, 2));
    assert_eq!(reopened.get("11").unwrap().input.dedupe_key.as_deref(), Some("a"));
}

#[test]
fn open_rolls_back_migration_on_invalid_bootstrap_row() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("invalid-bootstrap.sqlite");
    let connection = Connection::open(&path).unwrap();
    connection.execute(BOOTSTRAP_SCHEMA, []).unwrap();
    connection.execute("INSERT INTO findings VALUES (11,'change:C7','rev','src/lib.rs','7',' ','test',2,' ', 'key','[\"work:existing\"]',NULL,NULL)", []).unwrap();
    drop(connection);

    assert_eq!(Store::open(&path).err(), Some(Error::Storage));

    let connection = Connection::open(&path).unwrap();
    let schema: Vec<(String, String, String, Option<String>)> = connection
        .prepare("SELECT type, name, tbl_name, sql FROM sqlite_schema ORDER BY type, name").unwrap()
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))).unwrap()
        .map(Result::unwrap).collect();
    assert_eq!(schema, vec![
        ("index".into(), "sqlite_autoindex_findings_1".into(), "findings".into(), None),
        ("table".into(), "findings".into(), "findings".into(), Some(BOOTSTRAP_SCHEMA.into())),
    ]);
    let count: i64 = connection.query_row("SELECT count(*) FROM findings", [], |row| row.get(0)).unwrap();
    let intact: i64 = connection.query_row("SELECT count(*) FROM findings WHERE id=11 AND source='change:C7' AND revision='rev' AND path='src/lib.rs' AND line='7' AND reporter=' ' AND category='test' AND severity=2 AND evidence=' ' AND dedupe_key='key' AND links='[\"work:existing\"]' AND obligation_id IS NULL AND accepted_by IS NULL", [], |row| row.get(0)).unwrap();
    assert_eq!((count, intact), (1, 1));
}

#[test]
fn open_rejects_foreign_or_damaged_database_without_mutation() {
    let dir = tempfile::tempdir().unwrap();
    let foreign = dir.path().join("foreign.sqlite");
    let connection = Connection::open(&foreign).unwrap();
    connection.execute("CREATE TABLE unrelated (id INTEGER PRIMARY KEY)", []).unwrap();
    connection.execute("INSERT INTO unrelated VALUES (42)", []).unwrap();
    drop(connection);
    let before = std::fs::read(&foreign).unwrap();
    assert_eq!(Store::open(&foreign).err(), Some(Error::Storage));
    assert_eq!(std::fs::read(&foreign).unwrap(), before);
    let damaged = dir.path().join("damaged.sqlite");
    std::fs::write(&damaged, b"not a database").unwrap();
    assert_eq!(Store::open(&damaged).err(), Some(Error::Storage));
    assert_eq!(std::fs::read(&damaged).unwrap(), b"not a database");
    assert_eq!(Store::open(dir.path()).err(), Some(Error::Storage));
}
