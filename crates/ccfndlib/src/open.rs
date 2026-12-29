use crate::{connect::connect, Error, Store};
use rusqlite::TransactionBehavior;
use std::path::Path;

const SCHEMA: &str = "CREATE TABLE findings (
    id INTEGER PRIMARY KEY,
    source TEXT NOT NULL,
    revision TEXT NOT NULL,
    path TEXT NOT NULL,
    line TEXT,
    reporter TEXT NOT NULL,
    category TEXT NOT NULL,
    severity INTEGER NOT NULL CHECK (severity BETWEEN 1 AND 3),
    evidence TEXT NOT NULL,
    dedupe_key TEXT,
    links TEXT NOT NULL CHECK (json_type(links) = 'array'),
    obligation_id TEXT,
    accepted_by TEXT,
    CHECK ((obligation_id IS NULL) = (accepted_by IS NULL)),
    UNIQUE (source, dedupe_key)
) STRICT";

impl Store {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, Error> {
        let path = path.as_ref();
        if path.as_os_str().is_empty() {
            return Err(Error::Invalid);
        }
        let mut connection = connect(path)?;
        let empty = connection
            .query_row("PRAGMA page_count", [], |row| row.get::<_, u64>(0))
            .map_err(|_| Error::Storage)?
            == 0;
        let transaction = connection
            .transaction_with_behavior(if empty {
                TransactionBehavior::Immediate
            } else {
                TransactionBehavior::Deferred
            })
            .map_err(|_| Error::Storage)?;
        let (objects, definition): (u64, Option<String>) = transaction
            .query_row("SELECT count(*), max(sql) FROM sqlite_schema", [], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })
            .map_err(|_| Error::Storage)?;
        match (objects, definition.as_deref()) {
            (0, None) if empty => {
                transaction.execute(SCHEMA, []).map_err(|_| Error::Storage)?;
            }
            (2, Some(SCHEMA)) => {}
            _ => return Err(Error::Storage),
        }
        transaction.commit().map_err(|_| Error::Storage)?;
        Ok(Self { connection })
    }
}
