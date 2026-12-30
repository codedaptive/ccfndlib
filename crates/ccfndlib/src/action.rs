use serde::de::{Error, MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::BTreeMap;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum Action {
    Assign { owner: String },
    Group { group_id: String },
    Link { work_id: String },
    Dismiss,
    Defer,
    Consolidate { into_id: String },
    Authorize { obligation_id: String, scope: String },
    Resolve { fix_id: String },
    Reopen,
}

impl<'de> Deserialize<'de> for Action {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_map(ActionVisitor)
    }
}

struct ActionVisitor;

impl<'de> Visitor<'de> for ActionVisitor {
    type Value = Action;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("an action and its string arguments")
    }

    fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Action, M::Error> {
        let mut fields = BTreeMap::new();
        while let Some((key, value)) = map.next_entry::<String, String>()? {
            if fields.insert(key, value).is_some() {
                return Err(M::Error::custom("duplicate action field"));
            }
        }
        let action = parse_action(|name| fields.remove(name).ok_or_else(|| M::Error::missing_field(name)))?;
        if !fields.is_empty() {
            return Err(M::Error::custom("unexpected action field"));
        }
        Ok(action)
    }
}

fn parse_action<E: Error>(mut take: impl FnMut(&'static str) -> Result<String, E>) -> Result<Action, E> {
    Ok(match take("action")?.as_str() {
        "assign" => Action::Assign { owner: take("owner")? },
        "group" => Action::Group { group_id: take("group_id")? },
        "link" => Action::Link { work_id: take("work_id")? },
        "dismiss" => Action::Dismiss,
        "defer" => Action::Defer,
        "consolidate" => Action::Consolidate { into_id: take("into_id")? },
        "authorize" => Action::Authorize {
            obligation_id: take("obligation_id")?,
            scope: take("scope")?,
        },
        "resolve" => Action::Resolve { fix_id: take("fix_id")? },
        "reopen" => Action::Reopen,
        _ => return Err(E::custom("unknown action")),
    })
}
