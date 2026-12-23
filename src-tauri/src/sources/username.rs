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

async fn check(ctx: &Ctx, site: &Site, username: &str) -> Answer {
    let account: String = username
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
    if !exists(site, status, &String::from_utf8_lossy(&body)) {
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
            exact("possible", "Same username; ownership is not confirmed"),
        )
        .url(page)
        .field("Category", site.cat.replace(ADULT, "adult")),
    ))
}

pub async fn sweep(ctx: &Ctx, q: &Query) -> Out {
    let sites = sites(q.nsfw)?;
    let total = sites.len();
    // Built first: a closure inside the stream is not general enough for a Tauri command.
    let checks: Vec<_> = sites
        .iter()
        .map(|site| check(ctx, site, &q.username))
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
            "Checked {total} sites; {unreachable} did not answer. Open each link to confirm it."
        ),
    })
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
}
