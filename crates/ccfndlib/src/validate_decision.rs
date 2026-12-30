use crate::{Action, Decision, Error};

pub(crate) fn validate_decision(decision: &Decision) -> Result<(), Error> {
    let payload: &[&String] = match &decision.action {
        Action::Assign { owner } => &[owner],
        Action::Group { group_id } => &[group_id],
        Action::Link { work_id } => &[work_id],
        Action::Consolidate { into_id } => &[into_id],
        Action::Authorize { obligation_id, scope } => &[obligation_id, scope],
        Action::Resolve { fix_id } => &[fix_id],
        Action::Dismiss | Action::Defer | Action::Reopen => &[],
    };
    let valid = [&decision.id, &decision.actor, &decision.reason]
        .into_iter()
        .chain(&decision.decision_id)
        .chain(&decision.evidence)
        .chain(payload.iter().copied())
        .all(|value| !value.trim().is_empty());
    valid.then_some(()).ok_or(Error::Invalid)
}
