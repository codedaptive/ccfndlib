use crate::{Error, FileInput};
use rusqlite::{params, Connection};

const INSERT: &str = "INSERT INTO findings (
    source, revision, path, line, reporter, category, severity, evidence, dedupe_key, links,
    obligation_id, accepted_by, original_obligation_id, original_accepted_by, owner, group_id
) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?11, ?12, ?13, ?14)";

pub(crate) fn insert_finding(connection: &Connection, input: &FileInput) -> Result<i64, Error> {
    let (obligation_id, accepted_by) = input
        .obligation
        .as_ref()
        .map(|value| (&value.id, &value.accepted_by))
        .unzip();
    let links = serde_json::to_string(&input.links).map_err(|_| Error::Storage)?;
    let mut statement = connection
        .prepare_cached(INSERT)
        .map_err(|_| Error::Storage)?;
    let id = statement
        .insert(params![
            input.source,
            input.revision,
            input.path,
            input.line.map(|line| line.to_string()),
            input.by,
            input.category,
            input.severity,
            input.evidence,
            input.dedupe_key,
            links,
            obligation_id,
            accepted_by,
            input.owner,
            input.group_id,
        ])
        .map_err(|_| Error::Storage)?;
    Ok(id)
}
