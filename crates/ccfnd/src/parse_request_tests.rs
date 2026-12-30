use crate::{parse_request::parse_request, Command};
use ccfndlib::{Action, Decision, Error, FileInput, Obligation};

fn input() -> FileInput {
    FileInput {
        source: "change:C7".into(),
        revision: "rev 1".into(),
        path: "src/name:28.rs".into(),
        line: None,
        by: "reviewer".into(),
        owner: None,
        group_id: None,
        category: "test".into(),
        severity: 2,
        evidence: " evidence ".into(),
        dedupe_key: None,
        links: vec![],
        obligation: None,
    }
}

#[test]
fn parse_request_contract() {
    let minimal = br#"{"source":"change:C7","revision":"rev 1","path":"src/name:28.rs","by":"reviewer","category":"test","severity":2,"evidence":" evidence "}"#;
    let explicit_nulls = br#"{"source":"change:C7","revision":"rev 1","path":"src/name:28.rs","line":null,"by":"reviewer","owner":null,"group_id":null,"category":"test","severity":2,"evidence":" evidence ","dedupe_key":null,"links":[],"obligation":null}"#;
    let full = br#"{"source":"change:C7","revision":"rev 1","path":"src/name:28.rs","line":7,"by":"reviewer","owner":"lib","group_id":"lib:2026-12-29","category":"test","severity":2,"evidence":" evidence ","dedupe_key":"key:1","links":["wo:W8","ref: two"],"obligation":{"id":"O3","accepted_by":"owner"}}"#;
    let mut populated = input();
    populated.line = Some(7);
    populated.owner = Some("lib".into());
    populated.group_id = Some("lib:2026-12-29".into());
    populated.dedupe_key = Some("key:1".into());
    populated.links = vec!["wo:W8".into(), "ref: two".into()];
    populated.obligation = Some(Obligation { id: "O3".into(), accepted_by: "owner".into() });

    for (name, verb, bytes, expected) in [
        ("omitted optionals", "file", minimal.as_slice(), Command::File(input())),
        ("null optionals", "file", explicit_nulls.as_slice(), Command::File(input())),
        ("populated optionals", "file", full.as_slice(), Command::File(populated)),
        ("get", "get", b" {\"id\":\"F1\"} \n".as_slice(), Command::Get("F1".into())),
        ("tally", "tally", b" { } \n".as_slice(), Command::Tally),
        (
            "tokenless decision",
            "decide",
            br#"{"id":"1","actor":"designer","action":"dismiss","reason":"Not actionable"}"#.as_slice(),
            Command::Decide(Decision {
                id: "1".into(),
                decision_id: None,
                actor: "designer".into(),
                reason: "Not actionable".into(),
                evidence: None,
                action: Action::Dismiss,
            }),
        ),
        (
            "flat action payload with token and evidence",
            "decide",
            br#"{"scope":"Cover the empty input case","decision_id":"D7","actor":"designer","reason":"Confirmed missing case","evidence":"review:1","obligation_id":"O3","action":"authorize","id":"1"}"#.as_slice(),
            Command::Decide(Decision {
                id: "1".into(),
                decision_id: Some("D7".into()),
                actor: "designer".into(),
                reason: "Confirmed missing case".into(),
                evidence: Some("review:1".into()),
                action: Action::Authorize {
                    obligation_id: "O3".into(),
                    scope: "Cover the empty input case".into(),
                },
            }),
        ),
        (
            "guidance",
            "guidance",
            br#"{"directory":"/project","severity":2}"#.as_slice(),
            Command::Guidance { directory: "/project".into(), severity: 2 },
        ),
    ] {
        assert_eq!(parse_request(verb, bytes).ok(), Some(expected), "{name}");
    }

    let invalid: &[(&str, &str, &[u8])] = &[
        ("array", "file", b"[]"),
        ("array shaped like file", "file", br#"["change:C7","rev 1","src/lib.rs",null,"reviewer","test",2,"evidence",null,[],null]"#),
        ("null", "file", b"null"),
        ("string", "file", br#""file""#),
        ("number", "file", b"1"),
        ("trailing object", "get", br#"{"id":"F1"} {}"#),
        ("trailing text", "tally", b"{} trailing"),
        ("invalid UTF-8", "tally", b"{\"x\":\"\xff\"}"),
        ("wrong file field type", "file", br#"{"source":3,"revision":"r","path":"p","by":"b","category":"c","severity":2,"evidence":"e"}"#),
        ("wrong severity type", "file", br#"{"source":"s","revision":"r","path":"p","by":"b","category":"c","severity":"2","evidence":"e"}"#),
        ("wrong line type", "file", br#"{"source":"s","revision":"r","path":"p","line":"7","by":"b","category":"c","severity":2,"evidence":"e"}"#),
        ("wrong links type", "file", br#"{"source":"s","revision":"r","path":"p","by":"b","category":"c","severity":2,"evidence":"e","links":"wo:W8"}"#),
        ("wrong link element type", "file", br#"{"source":"s","revision":"r","path":"p","by":"b","category":"c","severity":2,"evidence":"e","links":[1]}"#),
        ("wrong obligation type", "file", br#"{"source":"s","revision":"r","path":"p","by":"b","category":"c","severity":2,"evidence":"e","obligation":[]}"#),
        ("array shaped like obligation", "file", br#"{"source":"s","revision":"r","path":"p","by":"b","category":"c","severity":2,"evidence":"e","obligation":["O3","owner"]}"#),
        ("extra file field", "file", br#"{"source":"s","revision":"r","path":"p","by":"b","category":"c","severity":2,"evidence":"e","status":"open"}"#),
        ("duplicate file field", "file", br#"{"source":"s","revision":"r","path":"p","by":"b","category":"c","severity":2,"evidence":"e","line":null,"line":1}"#),
        ("extra obligation field", "file", br#"{"source":"s","revision":"r","path":"p","by":"b","category":"c","severity":2,"evidence":"e","obligation":{"id":"O3","accepted_by":"owner","extra":1}}"#),
        ("duplicate obligation field", "file", br#"{"source":"s","revision":"r","path":"p","by":"b","category":"c","severity":2,"evidence":"e","obligation":{"id":"O3","id":"O4","accepted_by":"owner"}}"#),
        ("get array", "get", br#"["F1"]"#),
        ("duplicate get id", "get", br#"{"id":"F1","id":"F2"}"#),
        ("get missing id", "get", b"{}"),
        ("get wrong id type", "get", br#"{"id":1}"#),
        ("get extra field", "get", br#"{"id":"F1","extra":1}"#),
        ("tally array", "tally", b"[]"),
        ("tally extra field", "tally", br#"{"id":"F1"}"#),
        ("wrong owner type", "file", br#"{"source":"s","revision":"r","path":"p","by":"b","category":"c","severity":2,"evidence":"e","owner":1}"#),
        ("wrong group type", "file", br#"{"source":"s","revision":"r","path":"p","by":"b","category":"c","severity":2,"evidence":"e","group_id":[]}"#),
        ("decision array", "decide", br#"["1",null,"designer","Reviewed",null,"dismiss"]"#),
        ("nested action", "decide", br#"{"id":"1","actor":"d","reason":"r","action":{"link":{"work_id":"W1"}}}"#),
        ("unknown action", "decide", br#"{"id":"1","actor":"d","reason":"r","action":"delete"}"#),
        ("missing reason", "decide", br#"{"id":"1","actor":"d","action":"dismiss"}"#),
        ("missing scope", "decide", br#"{"id":"1","actor":"d","reason":"r","action":"authorize","obligation_id":"O3"}"#),
        ("unrelated payload", "decide", br#"{"id":"1","actor":"d","reason":"r","action":"dismiss","work_id":"W1"}"#),
        ("duplicate payload", "decide", br#"{"id":"1","actor":"d","reason":"r","action":"assign","owner":"a","owner":"b"}"#),
        ("wrong token type", "decide", br#"{"id":"1","actor":"d","reason":"r","action":"dismiss","decision_id":7}"#),
        ("guidance array", "guidance", br#"["/project",2]"#),
        ("missing directory", "guidance", br#"{"severity":2}"#),
        ("missing severity", "guidance", br#"{"directory":"/project"}"#),
        ("wrong directory type", "guidance", br#"{"directory":[],"severity":2}"#),
        ("wrong guidance severity type", "guidance", br#"{"directory":"/project","severity":"2"}"#),
        ("extra guidance field", "guidance", br#"{"directory":"/project","severity":2,"db":"db"}"#),
        ("duplicate guidance field", "guidance", br#"{"directory":"/project","severity":2,"severity":3}"#),
        ("invalid verb", "other", b"{}"),
    ];
    for (name, verb, bytes) in invalid {
        assert_eq!(parse_request(verb, bytes), Err(Error::Invalid), "{name}");
    }
}
