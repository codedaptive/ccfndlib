use crate::{Action, Decision, Error, FileInput, Finding, Obligation};

pub(crate) fn transition(
    finding: &mut Finding,
    decision: &Decision,
    target: Option<&Finding>,
) -> Result<Option<FileInput>, Error> {
    if finding.history.iter().any(|event| event.successor_id.is_some()) {
        return Err(Error::IllegalTransition);
    }
    let status = finding.status.as_str();
    let active = matches!(status, "open" | "deferred" | "authorized");
    match (active, &decision.action) {
        (true, Action::Assign { owner }) => finding.input.owner = Some(owner.clone()),
        (true, Action::Group { group_id }) => finding.input.group_id = Some(group_id.clone()),
        (true, Action::Link { work_id }) => {
            if !finding.input.links.contains(work_id) {
                finding.input.links.push(work_id.clone());
            }
        }
        (_, Action::Reopen)
            if matches!(status, "dismissed" | "deferred" | "consolidated" | "resolved") =>
        {
            return Ok(Some(FileInput {
                dedupe_key: None,
                obligation: None,
                links: vec![format!("finding:{}", finding.id)],
                ..finding.input.clone()
            }));
        }
        _ => finding.status = disposition(finding, decision, target)?.into(),
    }
    Ok(None)
}

fn disposition(
    finding: &mut Finding,
    decision: &Decision,
    target: Option<&Finding>,
) -> Result<&'static str, Error> {
    let accepted = finding.input.obligation.is_some();
    match (finding.status.as_str(), accepted, &decision.action) {
        ("open" | "deferred", _, Action::Authorize { obligation_id, .. }) => {
            authorize(&mut finding.input, obligation_id, &decision.actor)?;
            Ok("authorized")
        }
        ("authorized", _, Action::Resolve { .. }) | ("open", true, Action::Resolve { .. }) => {
            Ok("resolved")
        }
        ("open" | "deferred", false, Action::Dismiss) => Ok("dismissed"),
        ("open", false, Action::Defer) if finding.input.owner.is_some() => Ok("deferred"),
        ("open" | "deferred", false, Action::Consolidate { into_id }) => {
            consolidate(&finding.id, into_id, target)
        }
        _ => Err(Error::IllegalTransition),
    }
}

fn authorize(input: &mut FileInput, id: &str, actor: &str) -> Result<(), Error> {
    match &input.obligation {
        Some(existing) if existing.id != id || existing.accepted_by != actor => Err(Error::Conflict),
        Some(_) => Ok(()),
        None => {
            input.obligation = Some(Obligation { id: id.into(), accepted_by: actor.into() });
            Ok(())
        }
    }
}

fn consolidate(id: &str, into_id: &str, target: Option<&Finding>) -> Result<&'static str, Error> {
    if id == into_id {
        return Err(Error::IllegalTransition);
    }
    let target = target.filter(|other| other.id == into_id).ok_or(Error::NotFound)?;
    if target.status != "open" {
        return Err(Error::IllegalTransition);
    }
    Ok("consolidated")
}
