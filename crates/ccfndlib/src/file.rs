use crate::{
    insert_finding::insert_finding, validate_input::validate_input, Error, FileInput, Filed, Store,
};
use rusqlite::{params, OptionalExtension, Transaction, TransactionBehavior};

const LOOKUP: &str = "SELECT id, original_obligation_id IS ?3 AND original_accepted_by IS ?4
    FROM findings WHERE source = ?1 AND dedupe_key = ?2";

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
        let id = insert_finding(&transaction, &input)?;
        transaction.commit().map_err(|_| Error::Storage)?;
        Ok(Filed {
            id: id.to_string(),
            created: true,
        })
    }
}
