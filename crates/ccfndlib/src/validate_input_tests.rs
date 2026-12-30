use crate::{validate_input::validate_input, FileInput, Obligation};

fn input() -> FileInput {
    FileInput {
        source: " change:C7 ".into(),
        revision: " rev 1 ".into(),
        path: "src/name:28.rs".into(),
        line: Some(7),
        by: " reviewer ".into(),
        owner: None,
        group_id: None,
        category: " test ".into(),
        severity: 2,
        evidence: " evidence ".into(),
        dedupe_key: Some(" key:1 ".into()),
        links: vec![" wo:W8 ".into(), "ref: two".into()],
        obligation: Some(Obligation {
            id: " O3 ".into(),
            accepted_by: " owner ".into(),
        }),
    }
}

#[test]
fn validate_input_contract() {
    let original = input();
    assert!(validate_input(&original).is_ok());
    assert_eq!(original.source, " change:C7 ");
    assert_eq!(original.revision, " rev 1 ");
    assert_eq!(original.path, "src/name:28.rs");
    assert_eq!(original.line, Some(7));
    assert_eq!(original.by, " reviewer ");
    assert_eq!(original.category, " test ");
    assert_eq!(original.severity, 2);
    assert_eq!(original.evidence, " evidence ");
    assert_eq!(original.dedupe_key.as_deref(), Some(" key:1 "));
    assert_eq!(original.links, [" wo:W8 ", "ref: two"]);
    let obligation = original.obligation.as_ref().unwrap();
    assert_eq!(obligation.id, " O3 ");
    assert_eq!(obligation.accepted_by, " owner ");

    let assigned = FileInput {
        owner: Some(" lib ".into()),
        group_id: Some(" lib:day ".into()),
        ..input()
    };
    assert_eq!(validate_input(&assigned), Ok(()));

    type Case = (&'static str, fn(&mut FileInput));
    let cases: &[Case] = &[
        ("blank source", |v| v.source = " \t".into()),
        ("blank revision", |v| v.revision = " \t".into()),
        ("blank path", |v| v.path = " \t".into()),
        ("absolute path", |v| v.path = "/tmp/file".into()),
        ("parent escape", |v| v.path = "../file".into()),
        ("nested escape", |v| v.path = "src/../../file".into()),
        ("blank by", |v| v.by = " \t".into()),
        ("blank owner", |v| v.owner = Some(" \t".into())),
        ("blank group", |v| v.group_id = Some(" \t".into())),
        ("blank category", |v| v.category = " \t".into()),
        ("blank evidence", |v| v.evidence = " \t".into()),
        ("severity zero", |v| v.severity = 0),
        ("severity four", |v| v.severity = 4),
        ("line zero", |v| v.line = Some(0)),
        ("blank dedupe key", |v| v.dedupe_key = Some(" \t".into())),
        ("blank link", |v| v.links = vec!["wo:W8".into(), " \t".into()]),
        ("blank obligation id", |v| v.obligation.as_mut().unwrap().id = " \t".into()),
        ("blank accepted by", |v| v.obligation.as_mut().unwrap().accepted_by = " \t".into()),
    ];
    for (name, change) in cases {
        let mut value = input();
        change(&mut value);
        assert_eq!(validate_input(&value).err().map(|error| error.kind()), Some("invalid"), "{name}");
    }
}
