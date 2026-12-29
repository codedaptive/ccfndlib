use ccfndlib::findings_config;
use serde::{Deserialize, Serialize};
use std::fs;

#[derive(Debug, Deserialize, Serialize, PartialEq, Eq)]
struct Settings {
    label: String,
    count: u32,
    entries: Vec<String>,
}

#[test]
fn findings_config_writes_and_reads_caller_settings() {
    let project = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap();
    let settings = Settings {
        label: "café setting".into(),
        count: 7,
        entries: vec!["first".into(), "second".into()],
    };
    let config = findings_config(project.path()).unwrap();

    config.write(&settings).unwrap();

    assert!(project.path().join(".code-chi/findings.toml").is_file());
    assert_eq!(config.read::<Settings>().unwrap(), Some(settings));
}

#[test]
fn findings_config_relocates_only_when_explicitly_requested() {
    let fixture = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap();
    let project = fixture.path().join("project");
    fs::create_dir(&project).unwrap();
    let legacy = fixture.path().join("legacy.toml");
    let legacy_contents = "label = \"別の setting\"\ncount = 12\nentries = [\"north\", \"south\"]\n";
    fs::write(&legacy, legacy_contents).unwrap();
    let config = findings_config(&project).unwrap();

    assert_eq!(config.read::<Settings>().unwrap(), None);
    assert!(!project.join(".code-chi").exists());
    assert!(!project.join(".code-chi/findings.toml").exists());
    assert_eq!(fs::read(&legacy).unwrap(), legacy_contents.as_bytes());

    config.relocate_from(&legacy).unwrap();

    assert!(project.join(".code-chi/findings.toml").is_file());
    assert_eq!(config.read::<Settings>().unwrap(), Some(Settings {
        label: "別の setting".into(),
        count: 12,
        entries: vec!["north".into(), "south".into()],
    }));
}
