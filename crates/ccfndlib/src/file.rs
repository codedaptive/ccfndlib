use crate::{validate_input::validate_input, Error, FileInput, Filed, Store};
use rusqlite::{params, OptionalExtension, Transaction, TransactionBehavior};

const LOOKUP: &str = "SELECT id, obligation_id IS ?3 AND accepted_by IS ?4
    FROM findings WHERE source = ?1 AND dedupe_key = ?2";
const INSERT: &str = "INSERT INTO findings (
    source, revision, path, line, reporter, category, severity, evidence,
    dedupe_key, links, obligation_id, accepted_by
) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)";

impl Store {
    pub fn file(&self, input: FileInput) -> Result<Filed, Error> {
        validate_input(&input)?;
        let (obligation_id, accepted_by) = input
            .obligation
            .as_ref()
            .map(|value| (&value.id, &value.accepted_by))
            .unzip();
        let transaction = Transaction::new_unchecked(&self.connection, TransactionBehavior::Immediate)
            .map_err(|_| Error::Storage)?;
        if let Some(key) = &input.dedupe_key {
            let existing: Option<(i64, bool)> = transaction
                .prepare_cached(LOOKUP)
                .map_err(|_| Error::Storage)?
                .query_row(params![input.source, key, obligation_id, accepted_by], |row| {
                    Ok((row.get(0)?, row.get(1)?))
                })
                .optional()
                .map_err(|_| Error::Storage)?;
            match existing {
                Some((_, false)) => return Err(Error::Conflict),
                Some((id, true)) => {
                    transaction.commit().map_err(|_| Error::Storage)?;
                    return Ok(Filed {
                        id: id.to_string(),
                        created: false,
                    });
                }
                None => {}
            }
        }
        let id = transaction
            .prepare_cached(INSERT)
            .map_err(|_| Error::Storage)?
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
                serde_json::to_string(&input.links).map_err(|_| Error::Storage)?,
                obligation_id,
                accepted_by,
            ])
            .map_err(|_| Error::Storage)?;
        transaction.commit().map_err(|_| Error::Storage)?;
        Ok(Filed {
            id: id.to_string(),
            created: true,
        })
    }
}
