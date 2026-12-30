use crate::{validate_decision::validate_decision, Action, Decision, DecisionEvent, Error};
use rusqlite::Connection;

const HISTORY: &str = "SELECT request, time, CAST(successor_id AS TEXT)
    FROM events WHERE finding_id = ?1 ORDER BY id";

pub(crate) fn read_history(connection: &Connection, id: &str) -> Result<Vec<DecisionEvent>, Error> {
    let storage = |_| Error::Storage;
    let mut statement = connection.prepare_cached(HISTORY).map_err(storage)?;
    let rows = statement
        .query_map([id], |row| {
            Ok((row.get::<_, String>(0)?, row.get(1)?, row.get(2)?))
        })
        .map_err(storage)?;
    rows.map(|row| {
        let (request, time, successor_id) = row.map_err(storage)?;
        decode_event(id, &request, time, successor_id)
    })
    .collect()
}

fn decode_event(
    id: &str,
    request: &str,
    time: String,
    successor_id: Option<String>,
) -> Result<DecisionEvent, Error> {
    let decision: Decision = serde_json::from_str(request).map_err(|_| Error::Storage)?;
    validate_decision(&decision).map_err(|_| Error::Storage)?;
    let reopened = decision.action == Action::Reopen;
    if decision.id != id || reopened != successor_id.is_some() {
        return Err(Error::Storage);
    }
    Ok(DecisionEvent {
        decision,
        time,
        successor_id,
    })
}
