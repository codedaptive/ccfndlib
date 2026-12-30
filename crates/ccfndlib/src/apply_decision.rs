use crate::{
    get_finding::get_finding, insert_finding::insert_finding, transition::transition, Action,
    Decision, Error, Finding,
};
use rusqlite::{params, Connection};

const UPDATE: &str = "UPDATE findings SET owner = ?1, group_id = ?2, links = ?3,
    obligation_id = ?4, accepted_by = ?5, status = ?6 WHERE id = ?7";
const RECORD: &str = "INSERT INTO events (finding_id, request, successor_id) VALUES (?1, ?2, ?3)";

pub(crate) fn apply_decision(
    connection: &Connection,
    mut finding: Finding,
    decision: &Decision,
) -> Result<Finding, Error> {
    let target = match &decision.action {
        Action::Consolidate { into_id } => match get_finding(connection, into_id) {
            Err(Error::NotFound) => None,
            found => Some(found?),
        },
        _ => None,
    };
    let successor = transition(&mut finding, decision, target.as_ref())?
        .map(|input| insert_finding(connection, &input))
        .transpose()?;
    let (obligation_id, accepted_by) = finding
        .input
        .obligation
        .as_ref()
        .map(|value| (&value.id, &value.accepted_by))
        .unzip();
    let links = serde_json::to_string(&finding.input.links).map_err(|_| Error::Storage)?;
    connection
        .execute(
            UPDATE,
            params![
                finding.input.owner,
                finding.input.group_id,
                links,
                obligation_id,
                accepted_by,
                finding.status,
                finding.id,
            ],
        )
        .map_err(|_| Error::Storage)?;
    let request = serde_json::to_string(decision).map_err(|_| Error::Storage)?;
    connection
        .execute(RECORD, params![finding.id, request, successor])
        .map_err(|_| Error::Storage)?;
    let current = successor.map_or(finding.id, |id| id.to_string());
    get_finding(connection, &current)
}
