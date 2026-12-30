use ccfndlib::{Action, Decision, Error, FileInput, Obligation, Store};
use serde_json::{json, to_value};

fn input(key: &str) -> FileInput {
    FileInput {
        source: "change:C7".into(), revision: "a61fe92".into(), path: "src/lib.rs".into(),
        line: Some(28), by: "reviewer".into(), owner: None, group_id: None,
        category: "test".into(), severity: 2, evidence: "Missing empty case".into(),
        dedupe_key: Some(key.into()), links: vec![], obligation: None,
    }
}

fn decision(id: &str, action: Action, token: Option<&str>) -> Decision {
    Decision { id: id.into(), decision_id: token.map(str::to_owned), actor: "designer".into(),
        reason: "Reviewed".into(), evidence: Some("review:1".into()), action }
}

#[test]
fn decide_replay_and_reopen_preserve_original_and_successor() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("findings.sqlite")).unwrap();
    let filed = store.file(input("first")).unwrap();
    let id = &filed.id;
    let assign = decision(id, Action::Assign { owner: "lib".into() }, None);
    store.decide(assign.clone()).unwrap();
    store.decide(decision(id, Action::Group { group_id: "group:1".into() }, Some("group"))).unwrap();
    let linked = store.decide(decision(id, Action::Link { work_id: "work:1".into() }, Some("link"))).unwrap();
    assert_eq!(to_value(store.decide(assign).unwrap()).unwrap(), to_value(&linked).unwrap());
    let dismissed = store.decide(decision(id, Action::Dismiss, Some("dismiss"))).unwrap();
    let before = to_value(&dismissed).unwrap();
    let reopen = decision(id, Action::Reopen, Some("reopen"));
    let successor = store.decide(reopen.clone()).unwrap();
    assert_ne!(successor.id, *id);
    assert_eq!(successor.status, "open");
    assert_eq!(successor.input.source, "change:C7");
    assert_eq!(successor.input.by, "reviewer");
    assert_eq!(successor.input.evidence, "Missing empty case");
    assert_eq!(successor.input.owner.as_deref(), Some("lib"));
    assert_eq!(successor.input.group_id.as_deref(), Some("group:1"));
    assert_eq!(successor.input.links, vec![format!("finding:{id}")]);
    assert_eq!(successor.input.dedupe_key, None);
    assert_eq!(successor.input.obligation, None);
    assert!(successor.history.is_empty());
    let predecessor = store.get(id).unwrap();
    assert_eq!(predecessor.status, "dismissed");
    assert_eq!(predecessor.history.len(), dismissed.history.len() + 1);
    assert_eq!(predecessor.history.last().unwrap().successor_id.as_deref(), Some(successor.id.as_str()));
    assert_eq!(to_value(store.decide(reopen.clone()).unwrap()).unwrap(), to_value(&successor).unwrap());
    let evolved = store.decide(decision(&successor.id, Action::Assign { owner: "new-owner".into() }, None)).unwrap();
    let mut tokenless = reopen;
    tokenless.decision_id = None;
    assert_eq!(to_value(store.decide(tokenless).unwrap()).unwrap(), to_value(&evolved).unwrap());
    assert_eq!(to_value(store.get(id).unwrap()).unwrap(), to_value(&predecessor).unwrap());
    assert_eq!(before["history"].as_array().unwrap().len(), 4);
    assert_eq!((store.tally().unwrap().observations, store.tally().unwrap().obligations), (2, 0));
}

#[test]
fn decide_transition_matrix_and_no_mutation() {
    for (initial, action, allowed, expected_status) in [
        ("open", "assign", true, "open"), ("open", "group", true, "open"),
        ("open", "link", true, "open"), ("open", "dismiss", true, "dismissed"),
        ("open", "defer", true, "deferred"), ("open", "authorize", true, "authorized"),
        ("open", "resolve", false, "open"), ("deferred", "assign", true, "deferred"),
        ("deferred", "group", true, "deferred"), ("deferred", "link", true, "deferred"),
        ("deferred", "dismiss", true, "dismissed"), ("deferred", "authorize", true, "authorized"),
        ("deferred", "defer", false, "deferred"), ("authorized", "assign", true, "authorized"),
        ("authorized", "group", true, "authorized"), ("authorized", "link", true, "authorized"),
        ("authorized", "resolve", true, "resolved"), ("authorized", "dismiss", false, "authorized"),
        ("authorized", "defer", false, "authorized"), ("dismissed", "authorize", false, "dismissed"),
        ("resolved", "link", false, "resolved"),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path().join("findings.sqlite")).unwrap();
        let id = store.file(input("matrix")).unwrap().id;
        store.decide(decision(&id, Action::Assign { owner: "owner".into() }, Some("setup"))).unwrap();
        match initial {
            "deferred" => { store.decide(decision(&id, Action::Defer, Some("initial"))).unwrap(); }
            "authorized" | "resolved" => {
                store.decide(decision(&id, Action::Authorize { obligation_id: "O1".into(), scope: "scope".into() }, Some("initial"))).unwrap();
                if initial == "resolved" { store.decide(decision(&id, Action::Resolve { fix_id: "fix:1".into() }, Some("resolved"))).unwrap(); }
            }
            "dismissed" => { store.decide(decision(&id, Action::Dismiss, Some("initial"))).unwrap(); }
            _ => {}
        }
        let before = to_value(store.get(&id).unwrap()).unwrap();
        let action = match action {
            "assign" => Action::Assign { owner: "other".into() },
            "group" => Action::Group { group_id: "g".into() },
            "link" => Action::Link { work_id: "w".into() },
            "dismiss" => Action::Dismiss, "defer" => Action::Defer,
            "authorize" => Action::Authorize { obligation_id: "O2".into(), scope: "scope".into() },
            "resolve" => Action::Resolve { fix_id: "fix:2".into() }, _ => unreachable!(),
        };
        let result = store.decide(decision(&id, action, Some("tested")));
        if allowed { assert_eq!(result.unwrap().status, expected_status, "{initial}"); }
        else {
            assert_eq!(result.err(), Some(Error::IllegalTransition), "{initial}");
            assert_eq!(to_value(store.get(&id).unwrap()).unwrap(), before);
        }
    }
}

#[test]
fn decide_reopen_from_each_disposition() {
    for disposition in ["deferred", "consolidated", "resolved"] {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path().join("findings.sqlite")).unwrap();
        let id = store.file(input("predecessor")).unwrap().id;
        store.decide(decision(&id, Action::Assign { owner: "lib".into() }, None)).unwrap();
        store.decide(decision(&id, Action::Group { group_id: "g".into() }, None)).unwrap();
        match disposition {
            "deferred" => { store.decide(decision(&id, Action::Defer, None)).unwrap(); }
            "consolidated" => {
                let target = store.file(input("target")).unwrap().id;
                store.decide(decision(&id, Action::Consolidate { into_id: target }, None)).unwrap();
            }
            "resolved" => {
                store.decide(decision(&id, Action::Authorize { obligation_id: "O1".into(), scope: "fix".into() }, None)).unwrap();
                store.decide(decision(&id, Action::Resolve { fix_id: "fix:1".into() }, None)).unwrap();
            }
            _ => unreachable!(),
        }
        let request = decision(&id, Action::Reopen, None);
        let successor = store.decide(request.clone()).unwrap();
        assert_ne!(successor.id, id);
        assert_eq!(successor.status, "open");
        assert_eq!(successor.input.owner.as_deref(), Some("lib"));
        assert_eq!(successor.input.group_id.as_deref(), Some("g"));
        assert_eq!(successor.input.evidence, "Missing empty case");
        assert_eq!(successor.input.links, [format!("finding:{id}")]);
        assert!(successor.input.obligation.is_none());
        assert!(successor.input.dedupe_key.is_none());
        let predecessor = store.get(&id).unwrap();
        assert_eq!(predecessor.status, disposition);
        assert_eq!(predecessor.history.last().unwrap().successor_id.as_deref(), Some(successor.id.as_str()));
        assert_eq!(to_value(store.decide(request).unwrap()).unwrap(), to_value(&successor).unwrap());
        assert_eq!(to_value(store.get(&id).unwrap()).unwrap(), to_value(predecessor).unwrap());
    }
}

#[test]
fn decide_already_accepted_open_and_defer_requires_owner() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("findings.sqlite")).unwrap();
    let mut accepted = input("accepted");
    accepted.obligation = Some(Obligation { id: "O1".into(), accepted_by: "alice".into() });
    let id = store.file(accepted).unwrap().id;
    let before = to_value(store.get(&id).unwrap()).unwrap();
    let target = store.file(input("other")).unwrap().id;
    for action in [Action::Dismiss, Action::Defer, Action::Consolidate { into_id: target }] {
        assert_eq!(store.decide(decision(&id, action, None)).err(), Some(Error::IllegalTransition));
        assert_eq!(to_value(store.get(&id).unwrap()).unwrap(), before);
    }
    assert_eq!(store.decide(decision(&id, Action::Authorize { obligation_id: "O2".into(), scope: "fix".into() }, None)).err(), Some(Error::Conflict));
    assert_eq!(to_value(store.get(&id).unwrap()).unwrap(), before);
    let resolved = store.decide(decision(&id, Action::Resolve { fix_id: "fix:1".into() }, None)).unwrap();
    assert_eq!(resolved.status, "resolved");
    assert_eq!(resolved.input.obligation.unwrap().accepted_by, "alice");
    let other = store.file(input("unowned")).unwrap().id;
    let unchanged = to_value(store.get(&other).unwrap()).unwrap();
    assert_eq!(store.decide(decision(&other, Action::Defer, None)).err(), Some(Error::IllegalTransition));
    assert_eq!(to_value(store.get(&other).unwrap()).unwrap(), unchanged);
}

#[test]
fn decide_conflicts_and_consolidation() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("findings.sqlite")).unwrap();
    let a = store.file(input("a")).unwrap().id;
    let b = store.file(input("b")).unwrap().id;
    let first = decision(&a, Action::Group { group_id: "g".into() }, Some("token"));
    let grouped = store.decide(first).unwrap();
    assert_eq!(store.get(&b).unwrap().input.group_id, None);
    let before = to_value(&grouped).unwrap();
    let changed = decision(&a, Action::Group { group_id: "different".into() }, Some("token"));
    assert_eq!(store.decide(changed).err(), Some(Error::Conflict));
    assert_eq!(Error::IllegalTransition.kind(), "conflict");
    assert_eq!(to_value(store.get(&a).unwrap()).unwrap(), before);
    assert_eq!(store.decide(decision(&a, Action::Consolidate { into_id: "missing".into() }, None)).err().unwrap().kind(), "not_found");
    assert_eq!(store.decide(decision(&a, Action::Consolidate { into_id: a.clone() }, None)).err(), Some(Error::IllegalTransition));
    assert_eq!(to_value(store.get(&a).unwrap()).unwrap(), before);
    let consolidated = store.decide(decision(&a, Action::Consolidate { into_id: b.clone() }, Some("consolidate"))).unwrap();
    assert_eq!(consolidated.status, "consolidated");
    assert_eq!(consolidated.input.evidence, "Missing empty case");
    let target = to_value(store.get(&b).unwrap()).unwrap();
    assert_eq!(store.decide(decision(&b, Action::Consolidate { into_id: a.clone() }, None)).err(), Some(Error::IllegalTransition));
    assert_eq!(to_value(store.get(&b).unwrap()).unwrap(), target);
    assert_eq!(store.get(&a).unwrap().input.by, "reviewer");
    assert_eq!(json!([store.tally().unwrap().observations, store.tally().unwrap().obligations]), json!([2,0]));
}
