use ccfndlib::review_guidance;
use std::fs;

#[test]
fn review_guidance_reads_only_explicit_valid_settings() {
    for (contents, severity, expected) in [
        (Some("human_review_severities = [1, 3]\nother = 'ignored'\n"), 1, Some(true)),
        (Some("human_review_severities = [1, 3]\n"), 2, Some(false)),
        (Some("human_review_severities = [1, 3]\n"), 3, Some(true)),
        (Some("human_review_severities = []\n"), 1, Some(false)),
        (Some("other = 'value'\n"), 2, None),
        (None, 2, None),
    ] {
        let project = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap();
        let config = project.path().join(".code-chi/findings.toml");
        if let Some(contents) = contents {
            fs::create_dir(config.parent().unwrap()).unwrap();
            fs::write(&config, contents).unwrap();
        }
        assert_eq!(review_guidance(project.path(), severity).unwrap(), expected);
        if let Some(contents) = contents { assert_eq!(fs::read(&config).unwrap(), contents.as_bytes()); }
        else { assert!(!config.parent().unwrap().exists()); }
    }
}

#[test]
fn review_guidance_rejects_invalid_or_unreadable_settings() {
    for (contents, severity, kind) in [
        ("human_review_severities = [", 2, "invalid"),
        ("human_review_severities = '1'", 2, "invalid"),
        ("human_review_severities = [0]", 2, "invalid"),
        ("human_review_severities = [4]", 2, "invalid"),
        ("human_review_severities = [1]", 0, "invalid"),
        ("human_review_severities = [1]", 4, "invalid"),
    ] {
        let project = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap();
        let config = project.path().join(".code-chi/findings.toml");
        fs::create_dir(config.parent().unwrap()).unwrap();
        fs::write(&config, contents).unwrap();
        assert_eq!(review_guidance(project.path(), severity).err().unwrap().kind(), kind);
        assert_eq!(fs::read(&config).unwrap(), contents.as_bytes());
    }
    let project = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap();
    let config = project.path().join(".code-chi/findings.toml");
    fs::create_dir_all(&config).unwrap();
    assert_eq!(review_guidance(project.path(), 2).err().unwrap().kind(), "storage");
    assert!(config.is_dir());
}
