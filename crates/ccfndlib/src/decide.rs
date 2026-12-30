use crate::{
    apply_decision::apply_decision, get_finding::get_finding,
    validate_decision::validate_decision, Decision, DecisionEvent, Error, Finding, Store,
};
use rusqlite::{Transaction, TransactionBehavior};

impl Store {
    pub fn decide(&self, decision: Decision) -> Result<Finding, Error> {
        validate_decision(&decision)?;
        let transaction = Transaction::new_unchecked(&self.connection, TransactionBehavior::Immediate)
            .map_err(|_| Error::Storage)?;
        let finding = get_finding(&transaction, &decision.id)?;
        let result = match replayed(&finding.history, &decision)? {
            Some(DecisionEvent {
                successor_id: Some(successor),
                ..
            }) => get_finding(&transaction, successor)?,
            Some(_) => finding,
            None => apply_decision(&transaction, finding, &decision)?,
        };
        transaction.commit().map_err(|_| Error::Storage)?;
        Ok(result)
    }
}

fn replayed<'a>(
    history: &'a [DecisionEvent],
    decision: &Decision,
) -> Result<Option<&'a DecisionEvent>, Error> {
    let Some(token) = &decision.decision_id else {
        return Ok(history.iter().find(|event| {
            let stored = &event.decision;
            (
                &stored.id,
                &stored.actor,
                &stored.action,
                &stored.reason,
                &stored.evidence,
            ) == (
                &decision.id,
                &decision.actor,
                &decision.action,
                &decision.reason,
                &decision.evidence,
            )
        }));
    };
    let found = history
        .iter()
        .find(|event| event.decision.decision_id.as_ref() == Some(token));
    match found {
        Some(event) if event.decision != *decision => Err(Error::Conflict),
        found => Ok(found),
    }
}
