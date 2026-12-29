use crate::Error;
use rusqlite::{Connection, DatabaseName, OpenFlags};
use std::path::{absolute, Path};
use std::time::Duration;

pub(crate) fn connect(path: &Path) -> Result<Connection, Error> {
    let connection = Connection::open_with_flags(
        absolute(path).map_err(|_| Error::Storage)?,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_CREATE,
    )
    .map_err(|_| Error::Storage)?;
    connection
        .busy_timeout(Duration::from_secs(5))
        .map_err(|_| Error::Storage)?;
    if connection
        .is_readonly(DatabaseName::Main)
        .map_err(|_| Error::Storage)?
    {
        return Err(Error::Storage);
    }
    Ok(connection)
}
