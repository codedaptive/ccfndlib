use crate::{get_finding::get_finding, Error, Finding, Store};

impl Store {
    pub fn get(&self, id: &str) -> Result<Finding, Error> {
        if id.trim().is_empty() {
            return Err(Error::Invalid);
        }
        let transaction = self
            .connection
            .unchecked_transaction()
            .map_err(|_| Error::Storage)?;
        get_finding(&transaction, id)
    }
}
