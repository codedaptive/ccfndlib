use ccfndlib::{FileInput, Store};
use std::path::Path;
use std::process::Command;

fn git(dir: &Path, args: &[&str]) {
    let output = Command::new("git").current_dir(dir).args(args).output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
}

#[test]
fn shared_explicit_database_is_visible_from_another_git_worktree() {
    let dir = tempfile::tempdir().unwrap();
    let repo = dir.path().join("repo");
    let other = dir.path().join("other");
    std::fs::create_dir(&repo).unwrap();
    git(&repo, &["init"]);
    git(&repo, &["-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid", "commit", "--allow-empty", "-m", "fixture"]);
    git(&repo, &["worktree", "add", "-b", "fixture-other", other.to_str().unwrap()]);
    let db = dir.path().join("shared.sqlite");
    let from_first = Store::open(repo.join("..").join("shared.sqlite")).unwrap();
    let filed = from_first.file(FileInput {
        source: "change:C7".into(), revision: "abc".into(), path: "src/lib.rs".into(),
        line: None, by: "reviewer".into(), owner: None, group_id: None,
        category: "test".into(), severity: 2,
        evidence: "evidence".into(), dedupe_key: None, links: vec![], obligation: None,
    }).unwrap();
    assert!(filed.created);
    drop(from_first);
    let from_other = Store::open(other.join("..").join("shared.sqlite")).unwrap();
    let finding = from_other.get(&filed.id).unwrap();
    assert_eq!(finding.id, filed.id);
    assert_eq!(finding.input.evidence, "evidence");
    let tally = from_other.tally().unwrap();
    assert_eq!((tally.observations, tally.obligations), (1, 0));
    assert!(db.is_file());
}
