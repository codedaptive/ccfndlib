use crate::{Error, Store, Tally};

impl Store {
    pub fn tally(&self) -> Result<Tally, Error> {
        self.connection
            .prepare_cached("SELECT count(*), count(DISTINCT obligation_id) FROM findings")
            .map_err(|_| Error::Storage)?
            .query_row([], |row| {
                Ok(Tally {
                    observations: row.get(0)?,
                    obligations: row.get(1)?,
                })
            })
            .map_err(|_| Error::Storage)
    }
}
