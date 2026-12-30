use crate::{Error, FileInput};
use std::path::{Component, Path};

pub(crate) fn validate_input(input: &FileInput) -> Result<(), Error> {
    let required = [
        &input.source,
        &input.revision,
        &input.path,
        &input.by,
        &input.category,
        &input.evidence,
    ];
    let acceptance = input
        .obligation
        .iter()
        .flat_map(|obligation| [&obligation.id, &obligation.accepted_by]);
    let mut text = required
        .into_iter()
        .chain(&input.owner)
        .chain(&input.group_id)
        .chain(&input.dedupe_key)
        .chain(&input.links)
        .chain(acceptance);
    let valid = text.all(|value| !value.trim().is_empty())
        && (1..=3).contains(&input.severity)
        && input.line != Some(0)
        && stays_inside_root(Path::new(&input.path));
    valid.then_some(()).ok_or(Error::Invalid)
}

fn stays_inside_root(path: &Path) -> bool {
    path.components()
        .try_fold(0usize, |depth, component| match component {
            Component::Prefix(_) | Component::RootDir => None,
            Component::ParentDir => depth.checked_sub(1),
            Component::CurDir => Some(depth),
            Component::Normal(_) => Some(depth + 1),
        })
        .is_some()
}
