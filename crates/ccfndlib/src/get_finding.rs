use crate::{
    read_history::read_history, validate_input::validate_input, Error, FileInput, Finding,
    Obligation,
};
use rusqlite::{Connection, Row};

const GET: &str = "SELECT source, revision, path, line, reporter, category, severity,
    evidence, dedupe_key, links, obligation_id, accepted_by, owner, group_id, status
    FROM findings WHERE id = ?1 AND CAST(id AS TEXT) = ?1";

pub(crate) fn get_finding(connection: &Connection, id: &str) -> Result<Finding, Error> {
    let storage = |_| Error::Storage;
    let mut statement = connection.prepare_cached(GET).map_err(storage)?;
    let mut rows = statement.query([id]).map_err(storage)?;
    let row = rows.next().map_err(storage)?.ok_or(Error::NotFound)?;
    let input = decode_input(row)?;
    validate_input(&input).map_err(|_| Error::Storage)?;
    Ok(Finding {
        id: id.to_owned(),
        input,
        status: row.get(14).map_err(storage)?,
        history: read_history(connection, id)?,
    })
}

fn decode_input(row: &Row) -> Result<FileInput, Error> {
    let storage = |_| Error::Storage;
    let obligation = match (row.get(10).map_err(storage)?, row.get(11).map_err(storage)?) {
        (Some(id), Some(accepted_by)) => Some(Obligation { id, accepted_by }),
        (None, None) => None,
        _ => return Err(Error::Storage),
    };
    Ok(FileInput {
        source: row.get(0).map_err(storage)?,
        revision: row.get(1).map_err(storage)?,
        path: row.get(2).map_err(storage)?,
        line: row
            .get::<_, Option<String>>(3)
            .map_err(storage)?
            .map(|value| value.parse())
            .transpose()
            .map_err(|_| Error::Storage)?,
        by: row.get(4).map_err(storage)?,
        owner: row.get(12).map_err(storage)?,
        group_id: row.get(13).map_err(storage)?,
        category: row.get(5).map_err(storage)?,
        severity: row.get(6).map_err(storage)?,
        evidence: row.get(7).map_err(storage)?,
        dedupe_key: row.get(8).map_err(storage)?,
        links: serde_json::from_str(&row.get::<_, String>(9).map_err(storage)?)
            .map_err(|_| Error::Storage)?,
        obligation,
    })
}
