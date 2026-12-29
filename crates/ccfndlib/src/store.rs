use rusqlite::Connection;

#[derive(Debug)]
pub struct Store {
    pub(crate) connection: Connection,
}
