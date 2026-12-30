use crate::{connect::connect, schema::prepare_schema, Error, Store};
use std::path::Path;

impl Store {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, Error> {
        let path = path.as_ref();
        if path.as_os_str().is_empty() {
            return Err(Error::Invalid);
        }
        let mut connection = connect(path)?;
        prepare_schema(&mut connection)?;
        Ok(Self { connection })
    }
}
