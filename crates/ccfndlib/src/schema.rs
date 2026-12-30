use crate::{get_finding::get_finding, Error};
use rusqlite::{Connection, TransactionBehavior};

const BOOTSTRAP: &str = "CREATE TABLE findings (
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
const FINDINGS: &str = "CREATE TABLE findings (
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
    original_obligation_id TEXT,
    original_accepted_by TEXT,
    owner TEXT,
    group_id TEXT,
    status TEXT NOT NULL DEFAULT 'open' CHECK (status IN
        ('open', 'deferred', 'authorized', 'dismissed', 'consolidated', 'resolved')),
    CHECK ((obligation_id IS NULL) = (accepted_by IS NULL)),
    CHECK ((original_obligation_id IS NULL) = (original_accepted_by IS NULL)),
    UNIQUE (source, dedupe_key)
) STRICT";
const EVENTS: &str = "CREATE TABLE events (
    id INTEGER PRIMARY KEY,
    finding_id INTEGER NOT NULL REFERENCES findings (id),
    request TEXT NOT NULL CHECK (json_type(request) = 'object'),
    time TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    successor_id INTEGER REFERENCES findings (id)
) STRICT";
const HISTORY_INDEX: &str = "CREATE INDEX events_finding ON events (finding_id)";
const COPY: &str = "INSERT INTO findings (
    id, source, revision, path, line, reporter, category, severity, evidence, dedupe_key,
    links, obligation_id, accepted_by, original_obligation_id, original_accepted_by
) SELECT id, source, revision, path, line, reporter, category, severity, evidence, dedupe_key,
    links, obligation_id, accepted_by, obligation_id, accepted_by FROM bootstrap";
const DEDUPE_INDEX: &str = "sqlite_autoindex_findings_1";

enum Layout {
    Blank,
    Bootstrap,
    Current,
}

pub(crate) fn prepare_schema(connection: &mut Connection) -> Result<(), Error> {
    let read = connection.transaction().map_err(|_| Error::Storage)?;
    let unused = read
        .query_row("PRAGMA page_count", [], |row| row.get::<_, u64>(0))
        .map_err(|_| Error::Storage)?
        == 0;
    let found = layout(&read)?;
    drop(read);
    match found {
        Layout::Current => return Ok(()),
        Layout::Blank if !unused => return Err(Error::Storage),
        Layout::Blank | Layout::Bootstrap => {}
    }
    let write = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|_| Error::Storage)?;
    match layout(&write)? {
        Layout::Blank if unused => run(&write, &[FINDINGS, EVENTS, HISTORY_INDEX])?,
        Layout::Blank => return Err(Error::Storage),
        Layout::Bootstrap => migrate(&write)?,
        Layout::Current => {}
    }
    write.commit().map_err(|_| Error::Storage)
}

fn layout(connection: &Connection) -> Result<Layout, Error> {
    let storage = |_| Error::Storage;
    let mut statement = connection
        .prepare("SELECT name, sql FROM sqlite_schema ORDER BY name")
        .map_err(storage)?;
    let objects = statement
        .query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?)))
        .map_err(storage)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(storage)?;
    let objects: Vec<_> = objects
        .iter()
        .map(|(name, sql)| (name.as_str(), sql.as_deref()))
        .collect();
    match objects[..] {
        [] => Ok(Layout::Blank),
        [("findings", Some(BOOTSTRAP)), (DEDUPE_INDEX, None)] => Ok(Layout::Bootstrap),
        [("events", Some(EVENTS)), ("events_finding", Some(HISTORY_INDEX)), ("findings", Some(FINDINGS)), (DEDUPE_INDEX, None)] => {
            Ok(Layout::Current)
        }
        _ => Err(Error::Storage),
    }
}

fn run(connection: &Connection, statements: &[&str]) -> Result<(), Error> {
    statements.iter().try_for_each(|statement| {
        connection
            .execute(statement, [])
            .map(drop)
            .map_err(|_| Error::Storage)
    })
}

fn migrate(connection: &Connection) -> Result<(), Error> {
    let rename = "ALTER TABLE findings RENAME TO bootstrap";
    let discard = "DROP TABLE bootstrap";
    run(connection, &[rename, FINDINGS, COPY, discard, EVENTS, HISTORY_INDEX])?;
    let storage = |_| Error::Storage;
    let mut statement = connection
        .prepare("SELECT CAST(id AS TEXT) FROM findings")
        .map_err(storage)?;
    let mut ids = statement
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(storage)?;
    ids.try_for_each(|id| get_finding(connection, &id.map_err(storage)?).map(drop))
}
