//! Looks for a username on several hundred sites, using the WhatsMyName project's detection
//! rules (data/wmn-data.json, CC BY-SA 4.0, https://github.com/WebBreacher/WhatsMyName).

use super::{Ctx, Done, Fail, Finding, Out, exact, read};
use crate::search::Query;
use futures_util::StreamExt;
use serde::Deserialize;
use std::collections::HashMap;

const DATA: &str = include_str!("../../data/wmn-data.json");
const ADULT: &str = "xx NSFW xx";

#[derive(Deserialize)]
struct Data {
    sites: Vec<Site>,
}

#[derive(Deserialize)]
struct Site {
    name: String,
    uri_check: String,
    #[serde(default)]
    uri_pretty: String,
    e_code: u16,
    e_string: String,
    #[serde(default)]
    m_code: u16,
    #[serde(default)]
    m_string: String,
    cat: String,
    #[serde(default)]
    post_body: String,
    #[serde(default)]
    headers: HashMap<String, String>,
    #[serde(default)]
    strip_bad_char: String,
    valid: Option<bool>,
    /// Bot walls: an answer from these says nothing.
    #[serde(default)]
    protection: Vec<String>,
}

fn sites(nsfw: bool) -> Result<Vec<Site>, Fail> {
    let data: Data =
        serde_json::from_str(DATA).map_err(|_| Fail::Failed("The site list is damaged.".into()))?;
    Ok(data
        .sites
        .into_iter()
        .filter(|s| s.valid != Some(false) && s.protection.is_empty() && (nsfw || s.cat != ADULT))
        .collect())
}

/// The account exists only when the site answers exactly as it does for a real account.
fn exists(site: &Site, status: u16, body: &str) -> bool {
    let looks_missing =
        !site.m_string.is_empty() && status == site.m_code && body.contains(&site.m_string);
    status == site.e_code && body.contains(&site.e_string) && !looks_missing
}

enum Answer {
    Found(Box<Finding>),
    Absent,
    Unreachable,
}

/// A username to look for.
struct Candidate {
    account: String,
    /// The page must show this, or the account is taken to be someone else's.
    shows: Option<String>,
    reason: &'static str,
}

async fn check(ctx: &Ctx, site: &Site, candidate: &Candidate) -> Answer {
    let account: String = candidate
        .account
        .chars()
        .filter(|c| !site.strip_bad_char.contains(*c))
        .collect();
    let fill = |template: &str| template.replace("{account}", &account);
    let address = fill(&site.uri_check);
    let mut request = if site.post_body.is_empty() {
        ctx.probe.get(&address)
    } else {
        ctx.probe.post(&address).body(fill(&site.post_body))
    };
    for (name, value) in &site.headers {
        request = request.header(name, value);
    }
    let Ok(response) = request.send().await else {
        return Answer::Unreachable;
    };
    let status = response.status().as_u16();
    if status != site.e_code {
        return Answer::Absent;
    }
    let Ok(body) = read(response, 3_000_000).await else {
        return Answer::Unreachable;
    };
    let body = String::from_utf8_lossy(&body);
    let shown = candidate
        .shows
        .as_ref()
        .is_none_or(|name| body.to_lowercase().contains(name));
    if !exists(site, status, &body) || !shown {
        return Answer::Absent;
    }
    let page = if site.uri_pretty.is_empty() {
        address
    } else {
        fill(&site.uri_pretty)
    };
    Answer::Found(Box::new(
        Finding::new(
            "social",
            format!("{}: {account}", site.name),
            exact("possible", candidate.reason),
        )
        .url(page)
        .field("Category", site.cat.replace(ADULT, "adult")),
    ))
}

async fn scan(ctx: &Ctx, nsfw: bool, candidates: &[Candidate]) -> Out {
    let sites = sites(nsfw)?;
    let total = sites.len() * candidates.len();
    // Built first: a closure inside the stream is not general enough for a Tauri command.
    let checks: Vec<_> = candidates
        .iter()
        .flat_map(|candidate| sites.iter().map(move |site| check(ctx, site, candidate)))
        .collect();
    let answers: Vec<Answer> = futures_util::stream::iter(checks)
        .buffer_unordered(30)
        .collect()
        .await;
    let mut findings = vec![];
    let mut unreachable = 0;
    for answer in answers {
        match answer {
            Answer::Found(f) => findings.push(*f),
            Answer::Unreachable => unreachable += 1,
            Answer::Absent => {}
        }
    }
    if unreachable == total {
        return Err(Fail::Failed("No site could be reached.".into()));
    }
    findings.sort_by(|a, b| a.title.cmp(&b.title));
    Ok(Done {
        findings,
        note: format!(
            "Made {total} checks on {} sites; {unreachable} did not answer. Open each link to confirm it.",
            sites.len()
        ),
    })
}

pub async fn sweep(ctx: &Ctx, q: &Query) -> Out {
    let typed = Candidate {
        account: q.username.clone(),
        shows: None,
        reason: "Same username; ownership is not confirmed",
    };
    scan(ctx, q.nsfw, &[typed]).await
}

/// The start of the email address, and the usual usernames made from a name.
fn guesses(q: &Query) -> Vec<Candidate> {
    let mut out = vec![];
    let local = q.email.split(['@', '+']).next().unwrap_or_default();
    let usable = |s: &str| {
        s.len() >= 3
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
    };
    if usable(local) && !local.eq_ignore_ascii_case(&q.username) {
        out.push(Candidate {
            account: local.to_lowercase(),
            shows: None,
            reason: "Same as the start of the email address",
        });
    }
    let plain = |s: &str| -> String {
        s.to_lowercase()
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .collect()
    };
    let (first, last) = (plain(&q.first), plain(&q.last));
    let Some(initial) = first.chars().next().filter(|_| !last.is_empty()) else {
        return out;
    };
    let name = q.full_name().to_lowercase();
    for account in [
        format!("{first}{last}"),
        format!("{first}.{last}"),
        format!("{initial}{last}"),
    ] {
        let taken =
            account.eq_ignore_ascii_case(&q.username) || out.iter().any(|c| c.account == account);
        if usable(&account) && !taken {
            out.push(Candidate {
                account,
                shows: Some(name.clone()),
                reason: "Guessed username; the page shows the full name",
            });
        }
    }
    out
}

pub async fn guessed(ctx: &Ctx, q: &Query) -> Out {
    let candidates = guesses(q);
    if candidates.is_empty() {
        return Err(Fail::Skipped("Nothing to make a username from.".into()));
    }
    scan(ctx, q.nsfw, &candidates).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_rules_load_and_adult_sites_are_opt_in() {
        let (default, all) = (sites(false).expect("sites"), sites(true).expect("sites"));
        assert!(default.len() > 400 && all.len() > default.len());
        assert!(default.iter().all(|s| s.cat != ADULT
            && s.uri_check.contains("{account}") | s.post_body.contains("{account}")));
        // The client refuses plain HTTP, so such a rule could never match.
        assert!(
            all.iter()
                .filter(|s| !s.uri_check.starts_with("https://"))
                .count()
                < 10
        );
    }

    #[test]
    fn only_the_exact_answer_counts() {
        let site: Site = serde_json::from_str(r#"{"name":"x","uri_check":"u","e_code":200,"e_string":"profile","m_code":200,"m_string":"not found","cat":"misc"}"#).expect("site");
        assert!(exists(&site, 200, "a profile"));
        assert!(!exists(&site, 404, "a profile"));
        assert!(!exists(&site, 200, "home page"));
        assert!(!exists(&site, 200, "profile not found"));
    }

    #[test]
    fn name_guesses_must_be_shown_on_the_page() {
        let q = Query {
            first: "Alex".into(),
            last: "O'Example".into(),
            email: "aoex+news@example.com".into(),
            ..Query::default()
        };
        let all: Vec<_> = guesses(&q)
            .into_iter()
            .map(|c| (c.account, c.shows.is_some()))
            .collect();
        let expected = [
            ("aoex", false),
            ("alexoexample", true),
            ("alex.oexample", true),
            ("aoexample", true),
        ];
        assert_eq!(all, expected.map(|(a, s)| (a.to_string(), s)));
        assert!(guesses(&Query::default()).is_empty());
    }
}
