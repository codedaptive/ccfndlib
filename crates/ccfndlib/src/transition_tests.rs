use crate::{
    transition::transition, validate_decision::validate_decision, Action, Decision, DecisionEvent,
    Error, FileInput, Finding, Obligation,
};
use serde_json::{from_str, from_value, json, to_value};

fn finding(status: &str) -> Finding {
    Finding {
        id: "1".into(),
        status: status.into(),
        history: vec![],
        input: FileInput {
            source: "C7".into(), revision: "rev".into(), path: "src/lib.rs".into(), line: Some(28),
            by: "reviewer".into(), owner: Some("lib".into()), group_id: Some("day".into()),
            category: "test".into(), severity: 2, evidence: "case".into(),
            dedupe_key: Some("key".into()), links: vec!["W1".into()],
            obligation: matches!(status, "authorized" | "resolved").then(|| Obligation {
                id: "O3".into(), accepted_by: "designer".into(),
            }),
        },
    }
}

fn request(action: Action) -> Decision {
    Decision {
        id: "1".into(), decision_id: None, actor: "designer".into(), reason: "reviewed".into(),
        evidence: None, action,
    }
}

#[test]
fn transition_contract() {
    let mut target = finding("open");
    target.id = "2".into();
    let states = ["open", "deferred", "authorized", "dismissed", "consolidated", "resolved"];
    let active = ["open", "deferred", "authorized", "", "", ""];
    for (action, outcomes) in [
        (Action::Assign { owner: "other".into() }, active),
        (Action::Group { group_id: "g".into() }, active),
        (Action::Link { work_id: "W1".into() }, active),
        (Action::Dismiss, ["dismissed", "dismissed", "", "", "", ""]),
        (Action::Defer, ["deferred", "", "", "", "", ""]),
        (Action::Consolidate { into_id: "2".into() }, ["consolidated", "consolidated", "", "", "", ""]),
        (Action::Authorize { obligation_id: "O3".into(), scope: "fix".into() },
            ["authorized", "authorized", "", "", "", ""]),
        (Action::Resolve { fix_id: "C8".into() }, ["", "", "resolved", "", "", ""]),
        (Action::Reopen, ["", "deferred", "", "dismissed", "consolidated", "resolved"]),
    ] {
        let decision = request(action);
        assert_eq!(from_value::<Decision>(to_value(&decision).unwrap()).unwrap(), decision);
        for (initial, expected) in states.into_iter().zip(outcomes) {
            let mut row = finding(initial);
            let result = transition(&mut row, &decision, Some(&target));
            if expected.is_empty() {
                assert_eq!(result, Err(Error::IllegalTransition), "{initial}: {decision:?}");
                assert_eq!(row, finding(initial));
                continue;
            }
            assert_eq!(row.status, expected, "{initial}: {decision:?}");
            if decision.action == Action::Reopen {
                assert_eq!(row, finding(initial));
                assert_eq!(result, Ok(Some(FileInput {
                    dedupe_key: None, obligation: None, links: vec!["finding:1".into()],
                    ..finding(initial).input
                })));
            } else {
                assert_eq!(result, Ok(None));
                assert_eq!(row.input.links, ["W1"]);
                match &decision.action {
                    Action::Assign { .. } => assert_eq!(row.input.owner.as_deref(), Some("other")),
                    Action::Group { .. } => assert_eq!(row.input.group_id.as_deref(), Some("g")),
                    Action::Authorize { .. } => assert_eq!(row, finding("authorized")),
                    _ => {}
                }
            }
        }
    }
}

#[test]
fn transition_guards() {
    let mut row = finding("open");
    row.input.owner = None;
    assert_eq!(transition(&mut row, &request(Action::Defer), None), Err(Error::IllegalTransition));
    let merge = request(Action::Consolidate { into_id: "2".into() });
    assert_eq!(transition(&mut row, &merge, None), Err(Error::NotFound));
    let mut target = finding("deferred");
    target.id = "2".into();
    assert_eq!(transition(&mut row, &merge, Some(&target)), Err(Error::IllegalTransition));
    row = finding("deferred");
    row.history.push(DecisionEvent {
        decision: request(Action::Reopen), time: "2026-12-29T00:00:00Z".into(),
        successor_id: Some("3".into()),
    });
    for action in [Action::Reopen, Action::Dismiss, Action::Link { work_id: "W2".into() }] {
        assert_eq!(transition(&mut row, &request(action), None), Err(Error::IllegalTransition));
    }
    assert_eq!(row.status, "deferred");
    assert_eq!(row.input.links, ["W1"]);
}

#[test]
fn transition_filing_acceptance() {
    let mut row = finding("authorized");
    row.status = "open".into();
    for action in [Action::Defer, Action::Dismiss, Action::Consolidate { into_id: "2".into() }] {
        assert_eq!(transition(&mut row, &request(action), None), Err(Error::IllegalTransition));
    }
    for (actor, id, expected) in [
        ("designer", "O4", Err(Error::Conflict)),
        ("other", "O3", Err(Error::Conflict)),
        ("designer", "O3", Ok(None)),
    ] {
        let mut decision = request(Action::Authorize { obligation_id: id.into(), scope: "fix".into() });
        decision.actor = actor.into();
        assert_eq!(transition(&mut row, &decision, None), expected);
        assert_eq!(row.input.obligation, finding("authorized").input.obligation);
    }
    assert_eq!(row.status, "authorized");
    let mut filed = finding("authorized");
    filed.status = "open".into();
    let resolve = request(Action::Resolve { fix_id: "C8".into() });
    assert_eq!(transition(&mut filed, &resolve, None), Ok(None));
    assert_eq!(filed, finding("resolved"));
}

#[test]
fn decision_shape_and_nonblank_fields() {
    let valid = json!({"id":"1", "actor":"designer", "action":"authorize", "reason":"reviewed",
        "decision_id":"d", "evidence":"ref", "obligation_id":"O3", "scope":"fix"});
    assert_eq!(validate_decision(&from_value(valid.clone()).unwrap()), Ok(()));
    for name in ["id", "actor", "reason", "decision_id", "evidence", "obligation_id", "scope"] {
        let mut blank = valid.clone();
        blank[name] = json!(" \t");
        assert_eq!(validate_decision(&from_value(blank).unwrap()), Err(Error::Invalid), "{name}");
    }
    for invalid in [
        r#"["1",null,"a","r",null,{"action":"dismiss"}]"#,
        r#"{"id":"1","actor":"a","reason":"r","action":"dismiss","owner":"extra"}"#,
        r#"{"id":"1","actor":"a","reason":"r","action":"assign","owner":"x","extra":null}"#,
        r#"{"id":"1","actor":"a","reason":"r","action":3}"#,
        r#"{"id":"1","actor":"a","reason":"r","action":"assign","owner":["x"]}"#,
        r#"{"id":"1","actor":"a","reason":"r","action":"link","work_id":"w","work_id":"x"}"#,
    ] {
        assert!(from_str::<Decision>(invalid).is_err(), "{invalid}");
    }
}
