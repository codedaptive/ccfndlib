use ccfndlib::{Error, FileInput, Obligation, Store};
use std::sync::{Arc, Barrier};
use std::thread;

fn input(source: &str, key: Option<&str>, obligation: Option<(&str, &str)>) -> FileInput {
    FileInput {
        source: source.into(),
        revision: "rev 1".into(),
        path: "src/name:28.rs".into(),
        line: Some(7),
        by: "reviewer".into(),
        owner: None,
        group_id: None,
        category: "test".into(),
        severity: 2,
        evidence: " first evidence ".into(),
        dedupe_key: key.map(str::to_owned),
        links: vec!["wo:W8".into(), "ref: two".into()],
        obligation: obligation.map(|(id, accepted_by)| Obligation {
            id: id.into(),
            accepted_by: accepted_by.into(),
        }),
    }
}

fn assert_first(store: &Store, id: &str) {
    let finding = store.get(id).unwrap();
    assert_eq!(finding.id, id);
    assert_eq!(finding.status, "open");
    assert_eq!(finding.input.source, "change:C7");
    assert_eq!(finding.input.revision, "rev 1");
    assert_eq!(finding.input.path, "src/name:28.rs");
    assert_eq!(finding.input.line, Some(7));
    assert_eq!(finding.input.by, "reviewer");
    assert_eq!(finding.input.category, "test");
    assert_eq!(finding.input.severity, 2);
    assert_eq!(finding.input.evidence, " first evidence ");
    assert_eq!(finding.input.dedupe_key.as_deref(), Some("key:1"));
    assert_eq!(finding.input.links, ["wo:W8", "ref: two"]);
    let obligation = finding.input.obligation.unwrap();
    assert_eq!(obligation.id, "O3");
    assert_eq!(obligation.accepted_by, "owner");
}

#[test]
fn file_get_and_tally_keep_independent_observations_and_distinct_obligations() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("findings.sqlite");
    let store = Store::open(&path).unwrap();
    let empty = store.tally().unwrap();
    assert_eq!((empty.observations, empty.obligations), (0, 0));

    let first = store.file(input("change:C7", None, None)).unwrap();
    let second = store.file(input("change:C7", None, None)).unwrap();
    assert!(first.created && second.created);
    assert_ne!(first.id, second.id);
    let accepted = store.file(input("change:C7", Some("key:1"), Some(("O3", "owner")))).unwrap();
    store.file(input("change:C7", Some("key:2"), Some(("O3", "owner")))).unwrap();
    store.file(input("change:C8", Some("key:1"), Some(("O4", "owner")))).unwrap();
    let tally = store.tally().unwrap();
    assert_eq!((tally.observations, tally.obligations), (5, 2));
    drop(store);
    let reopened = Store::open(&path).unwrap();
    assert_first(&reopened, &accepted.id);
    let tally = reopened.tally().unwrap();
    assert_eq!((tally.observations, tally.obligations), (5, 2));
}

#[test]
fn file_concurrent_keyed_writers_replay_without_mutating_first_row() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("findings.sqlite");
    drop(Store::open(&path).unwrap());
    let ready = Arc::new(Barrier::new(2));
    let threads: Vec<_> = (0..2).map(|_| {
        let path = path.clone();
        let ready = Arc::clone(&ready);
        thread::spawn(move || {
            let store = Store::open(path);
            ready.wait();
            store.unwrap().file(input("change:C7", Some("key:1"), Some(("O3", "owner")))).unwrap()
        })
    }).collect();
    let mut results = threads.into_iter().map(|thread| thread.join().unwrap());
    let first = results.next().unwrap();
    let second = results.next().unwrap();
    assert_eq!(first.id, second.id);
    assert_ne!(first.created, second.created);
    let store = Store::open(&path).unwrap();
    let mut changed = input("change:C7", Some("key:1"), Some(("O3", "owner")));
    changed.line = Some(99);
    changed.evidence = "later evidence".into();
    let replay = store.file(changed).unwrap();
    assert_eq!(replay.id, first.id);
    assert!(!replay.created);
    assert_first(&store, &first.id);
    let tally = store.tally().unwrap();
    assert_eq!((tally.observations, tally.obligations), (1, 1));
}

#[test]
fn file_rejects_acceptance_changes_without_changing_row_or_counts() {
    for acceptance in [None, Some(("O4", "owner")), Some(("O3", "other"))] {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path().join("findings.sqlite")).unwrap();
        let original = store.file(input("change:C7", Some("key:1"), Some(("O3", "owner")))).unwrap();
        let error = store.file(input("change:C7", Some("key:1"), acceptance)).err().unwrap();
        assert_eq!(error.kind(), "conflict");
        assert_first(&store, &original.id);
        let tally = store.tally().unwrap();
        assert_eq!((tally.observations, tally.obligations), (1, 1));
    }
}

#[test]
fn open_rejects_damaged_or_unreadable_storage_without_mutation() {
    assert_eq!(Store::open("").err(), Some(Error::Invalid));
    let dir = tempfile::tempdir().unwrap();
    let damaged = dir.path().join("damaged.sqlite");
    let bytes = b"not a sqlite database";
    std::fs::write(&damaged, bytes).unwrap();
    assert_eq!(Store::open(&damaged).err().unwrap().kind(), "storage");
    assert_eq!(std::fs::read(&damaged).unwrap(), bytes);
    assert_eq!(Store::open(dir.path()).err().unwrap().kind(), "storage");
}
