use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ProfileIdentity {
    pub first_name: String,
    pub last_name: String,
    pub age: Option<u32>,
    pub location: String,
    pub current_activity: String,
}

impl ProfileIdentity {
    pub fn from_record(record: &Value) -> Self {
        let profile = &record["persona"]["self_profile"];
        if record["identity"].is_object() {
            if let Ok(mut identity) = serde_json::from_value::<Self>(record["identity"].clone()) {
                // Facts explicitly extracted from the story also become locked on
                // confirmation, even if the separate input field was left empty.
                if identity.first_name.is_empty() {
                    let name = profile["display_name"].as_str().unwrap_or("").trim();
                    let (first, last) = name.split_once(' ').unwrap_or((name, ""));
                    identity.first_name = first.into();
                    if identity.last_name.is_empty() {
                        identity.last_name = last.into();
                    }
                }
                identity.age = identity
                    .age
                    .or_else(|| profile["age"].as_u64().map(|age| age as u32));
                return identity;
            }
        }
        let name = profile["display_name"].as_str().unwrap_or("").trim();
        let (first, last) = name.split_once(' ').unwrap_or((name, ""));
        Self {
            first_name: first.into(),
            last_name: last.into(),
            age: profile["age"].as_u64().map(|age| age as u32),
            location: profile["country"].as_str().unwrap_or("").into(),
            current_activity: profile["occupation"].as_str().unwrap_or("").into(),
        }
    }

    pub fn display_name(&self) -> String {
        format!("{} {}", self.first_name.trim(), self.last_name.trim())
            .trim()
            .into()
    }

    pub fn narrative(&self) -> String {
        let mut clauses = vec![];
        if !self.display_name().is_empty() {
            clauses.push(format!("My name is {}", self.display_name()));
        }
        if let Some(age) = self.age {
            clauses.push(format!("I am {age} years old"));
        }
        if !self.location.trim().is_empty() {
            clauses.push(format!("I live in {}", self.location.trim()));
        }
        if !self.current_activity.trim().is_empty() {
            clauses.push(format!(
                "My current activity is {}",
                self.current_activity.trim()
            ));
        }
        if clauses.is_empty() {
            String::new()
        } else {
            format!("{}. ", clauses.join(". "))
        }
    }
}

pub fn apply_identity_policy(
    previous: Option<&ProfileIdentity>,
    proposed: &ProfileIdentity,
) -> Result<ProfileIdentity, String> {
    let mut next = proposed.clone();
    next.first_name = next.first_name.trim().into();
    next.last_name = next.last_name.trim().into();
    next.location = next.location.trim().into();
    next.current_activity = next.current_activity.trim().into();
    if [
        &next.first_name,
        &next.last_name,
        &next.location,
        &next.current_activity,
    ]
    .iter()
    .any(|value| value.chars().count() > 200)
        || next.age.is_some_and(|age| !(18..=120).contains(&age))
    {
        return Err("Identity fields must be at most 200 characters and age must be 18–120".into());
    }
    if let Some(old) = previous {
        for (label, changed, already_set) in [
            (
                "First name",
                next.first_name != old.first_name,
                !old.first_name.is_empty(),
            ),
            (
                "Last name",
                next.last_name != old.last_name,
                !old.last_name.is_empty(),
            ),
            ("Age", next.age != old.age, old.age.is_some()),
        ] {
            if changed && already_set {
                return Err(format!("{label} is locked after its first save"));
            }
        }
    }
    Ok(next)
}
