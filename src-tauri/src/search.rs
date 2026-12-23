//! The search: what was asked for, how well a record matches it, and running every source that
//! can use the input. A shared name is never enough to say two records are the same person.

use crate::sources::{self, Ctx, Fail, Finding};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Query {
    pub first: String,
    pub middle: String,
    pub last: String,
    pub email: String,
    pub phone: String,
    pub username: String,
    pub address: String,
    pub city: String,
    pub state: String,
    pub birth_year: Option<i32>,
    pub nsfw: bool,
    /// Spend EnformionGO matches on this search.
    pub enformion: bool,
}

impl Query {
    /// Trims, then rejects anything that must not reach a URL or a provider.
    pub fn checked(mut self) -> Result<Self, String> {
        for field in [
            &mut self.first,
            &mut self.middle,
            &mut self.last,
            &mut self.email,
            &mut self.phone,
            &mut self.username,
            &mut self.address,
            &mut self.city,
            &mut self.state,
        ] {
            *field = field.trim().to_string();
            if field.len() > 200 || field.chars().any(char::is_control) {
                return Err("A search field is too long or contains control characters.".into());
            }
        }
        let name_ok =
            |s: &str| s.len() <= 60 && s.chars().all(|c| c.is_alphabetic() || " -'’.".contains(c));
        if ![&self.first, &self.middle, &self.last]
            .iter()
            .all(|s| name_ok(s))
        {
            return Err(
                "Names may contain letters, spaces, hyphens, apostrophes and periods.".into(),
            );
        }
        if self.first.is_empty() != self.last.is_empty() {
            return Err("Enter both a first and a last name.".into());
        }
        if !self.email.is_empty() {
            let valid = self.email.split_once('@').is_some_and(|(local, domain)| {
                !local.is_empty()
                    && domain.contains('.')
                    && domain
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || ".-".contains(c))
            });
            if !valid || self.email.contains(char::is_whitespace) {
                return Err("Enter a valid email address.".into());
            }
        }
        if !self.username.is_empty()
            && (self.username.len() > 64
                || !self
                    .username
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
                || self.username.chars().all(|c| c == '.'))
        {
            return Err(
                "Usernames may contain letters, digits, dot, underscore and hyphen.".into(),
            );
        }
        self.state = self.state.to_uppercase();
        if !self.state.is_empty()
            && (self.state.len() != 2 || !self.state.chars().all(|c| c.is_ascii_uppercase()))
        {
            return Err("Use the two-letter state code, such as TX.".into());
        }
        if self
            .birth_year
            .is_some_and(|y| !(1900..=sources::this_year()).contains(&y))
        {
            return Err("Enter a four-digit birth year.".into());
        }
        if [
            &self.last,
            &self.email,
            &self.phone,
            &self.username,
            &self.address,
        ]
        .iter()
        .all(|s| s.is_empty())
        {
            return Err("Enter a name, email, phone number, username or address.".into());
        }
        Ok(self)
    }

    pub fn full_name(&self) -> String {
        format!("{} {}", self.first, self.last)
    }
}

/// Lowercase words without punctuation or generational suffixes.
// ponytail: no accent folding; "Jose" does not match "José". Add unicode normalisation if it matters.
pub fn words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .replace(['\'', '’'], "")
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty() && !["jr", "sr", "ii", "iii", "iv"].contains(w))
        .map(String::from)
        .collect()
}

/// What a record says about the person it is about. Empty means unsaid.
#[derive(Debug, Default, Clone)]
pub struct Person {
    pub name: String,
    pub city: String,
    pub state: String,
    pub birth_year: Option<i32>,
}

pub struct Match {
    pub strength: &'static str,
    pub reasons: Vec<String>,
}

/// `None` when the record is not even the same name. `name` is "First [Middle] Last"; records
/// written "Last, First" are turned round first. "likely" needs more than the name: a city, birth
/// year or full middle name, or a state together with a middle initial. Any contradiction keeps it
/// at "possible".
pub fn score(q: &Query, p: &Person) -> Option<Match> {
    let name = match p.name.split_once(',') {
        Some((last, rest)) => format!("{rest} {last}"),
        None => p.name.clone(),
    };
    let found = words(&name);
    let (first, last) = (words(&q.first), words(&q.last));
    if first.is_empty() || last.is_empty() || found.len() < first.len() + last.len() {
        return None;
    }
    if !found.starts_with(&first) || !found.ends_with(&last) {
        return None;
    }
    let middle = &found[first.len()..found.len() - last.len()];
    let mut points = 0;
    let mut conflict = false;
    let mut reasons = vec!["Same first and last name".to_string()];
    let mut note = |text: &str| reasons.push(text.to_string());

    let asked = words(&q.middle);
    if let (Some(a), Some(b)) = (asked.first(), middle.first()) {
        if a == b && a.len() > 1 {
            points += 2;
            note("Middle name matches");
        } else if a.chars().next() == b.chars().next() && (a.len() == 1 || b.len() == 1) {
            points += 1;
            note("Middle initial matches");
        } else {
            conflict = true;
            note("Different middle name");
        }
    }
    if !q.city.is_empty() && !p.city.is_empty() {
        if words(&q.city) == words(&p.city) {
            points += 2;
            note("City matches");
        } else {
            note("Different city");
        }
    }
    if !q.state.is_empty() && !p.state.is_empty() {
        if q.state.eq_ignore_ascii_case(&p.state) {
            points += 1;
            note("State matches");
        } else {
            conflict = true;
            note("Different state");
        }
    }
    if let (Some(a), Some(b)) = (q.birth_year, p.birth_year) {
        // One year of slack: records often give an age, not a date.
        if (a - b).abs() <= 1 {
            points += 2;
            note("Birth year matches");
        } else {
            conflict = true;
            note("Different birth year");
        }
    }
    let strength = if points >= 2 && !conflict {
        "likely"
    } else {
        "possible"
    };
    Some(Match { strength, reasons })
}

#[derive(Debug, Clone, Serialize)]
pub struct Event {
    pub source: &'static str,
    /// `running`, `done`, `failed` or `skipped`.
    pub status: &'static str,
    pub message: String,
    pub findings: Vec<Finding>,
}

/// Runs every applicable source at once, reporting each as it starts and ends.
pub async fn run(ctx: &Ctx, query: &Query, emit: impl Fn(Event) + Sync) {
    let emit = &emit;
    let tasks = sources::SOURCES
        .iter()
        .filter(|s| s.applies(query))
        .map(|source| async move {
            let event = |status, message: String, findings| Event {
                source: source.id,
                status,
                message,
                findings,
            };
            emit(event("running", String::new(), vec![]));
            emit(match sources::run(source.id, ctx, query).await {
                Ok(mut done) => {
                    let retrieved = crate::store::now();
                    for f in &mut done.findings {
                        f.source = source.id;
                        f.retrieved = retrieved.clone();
                    }
                    event("done", done.note, done.findings)
                }
                Err(Fail::Skipped(why)) => event("skipped", why, vec![]),
                Err(Fail::Failed(why)) => event("failed", why, vec![]),
            });
        });
    futures_util::future::join_all(tasks).await;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn query() -> Query {
        Query {
            first: "Alex".into(),
            last: "Example".into(),
            ..Query::default()
        }
    }

    fn person(name: &str, city: &str, state: &str, birth_year: Option<i32>) -> Person {
        Person {
            name: name.into(),
            city: city.into(),
            state: state.into(),
            birth_year,
        }
    }

    fn strength(q: &Query, p: Person) -> Option<&'static str> {
        score(q, &p).map(|m| m.strength)
    }

    #[test]
    fn a_name_alone_is_only_possible() {
        let q = query();
        assert_eq!(
            strength(&q, person("ALEX EXAMPLE", "Austin", "TX", Some(1980))),
            Some("possible")
        );
        assert_eq!(
            strength(&q, person("EXAMPLE, ALEX QUINN", "", "", None)),
            Some("possible")
        );
        assert_eq!(strength(&q, person("Alex Examples", "", "", None)), None);
        assert_eq!(strength(&q, person("Sam Example", "", "", None)), None);
        assert_eq!(strength(&q, person("Example", "", "", None)), None);
    }

    #[test]
    fn corroboration_raises_and_contradiction_lowers() {
        let mut q = query();
        q.state = "TX".into();
        // A state alone is shared by too many people.
        assert_eq!(
            strength(&q, person("Alex Example", "", "TX", None)),
            Some("possible")
        );
        q.city = "Austin".into();
        assert_eq!(
            strength(&q, person("Alex Example", "AUSTIN", "TX", None)),
            Some("likely")
        );
        assert_eq!(
            strength(&q, person("Alex Example", "Austin", "OK", None)),
            Some("possible")
        );
        q.birth_year = Some(1980);
        assert_eq!(
            strength(&q, person("Alex Example", "", "", Some(1981))),
            Some("likely")
        );
        assert_eq!(
            strength(&q, person("Alex Example", "Austin", "TX", Some(1950))),
            Some("possible")
        );
        q.middle = "Quinn".into();
        assert_eq!(
            strength(&q, person("Alex Quinn Example Jr.", "", "", None)),
            Some("likely")
        );
        assert_eq!(
            strength(&q, person("Alex Q Example", "", "TX", None)),
            Some("likely")
        );
        assert_eq!(
            strength(&q, person("Alex R Example", "Austin", "TX", None)),
            Some("possible")
        );
    }

    #[test]
    fn hostile_input_is_rejected() {
        let bad = |edit: fn(&mut Query)| {
            let mut q = query();
            edit(&mut q);
            q.checked().is_err()
        };
        assert!(query().checked().is_ok());
        assert!(bad(|q| q.first = "a\" OR *".into()));
        assert!(bad(|q| q.last.clear()));
        assert!(bad(|q| q.username = "../etc".into()));
        assert!(bad(|q| q.username = "..".into()));
        assert!(bad(|q| q.email = "a@b.example/x?y=1".into()));
        assert!(bad(|q| q.state = "Texas".into()));
        assert!(bad(|q| q.birth_year = Some(3000)));
        assert!(Query::default().checked().is_err());
    }
}
