use crate::{parse_request::parse_request, Command};
use ccfndlib::{Error, FileInput, Obligation};

fn input() -> FileInput {
    FileInput {
        source: "change:C7".into(),
        revision: "rev 1".into(),
        path: "src/name:28.rs".into(),
        line: None,
        by: "reviewer".into(),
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
    let explicit_nulls = br#"{"source":"change:C7","revision":"rev 1","path":"src/name:28.rs","line":null,"by":"reviewer","category":"test","severity":2,"evidence":" evidence ","dedupe_key":null,"links":[],"obligation":null}"#;
    let full = br#"{"source":"change:C7","revision":"rev 1","path":"src/name:28.rs","line":7,"by":"reviewer","category":"test","severity":2,"evidence":" evidence ","dedupe_key":"key:1","links":["wo:W8","ref: two"],"obligation":{"id":"O3","accepted_by":"owner"}}"#;
    let mut populated = input();
    populated.line = Some(7);
    populated.dedupe_key = Some("key:1".into());
    populated.links = vec!["wo:W8".into(), "ref: two".into()];
    populated.obligation = Some(Obligation { id: "O3".into(), accepted_by: "owner".into() });

    for (name, verb, bytes, expected) in [
        ("omitted optionals", "file", minimal.as_slice(), Command::File(input())),
        ("null optionals", "file", explicit_nulls.as_slice(), Command::File(input())),
        ("populated optionals", "file", full.as_slice(), Command::File(populated)),
        ("get", "get", b" {\"id\":\"F1\"} \n".as_slice(), Command::Get("F1".into())),
        ("tally", "tally", b" { } \n".as_slice(), Command::Tally),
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
        ("invalid verb", "other", b"{}"),
    ];
    for (name, verb, bytes) in invalid {
        assert_eq!(parse_request(verb, bytes), Err(Error::Invalid), "{name}");
    }
}
