//! Online identity: family and profiles for notable people, developer and researcher accounts,
//! what an email address reveals, and address standardisation.

use super::{Ctx, Done, Fail, Finding, Out, exact, joined, list, text, this_year, url};
use crate::search::{Person, Query, score, words};
use serde_json::Value;
use sha2::{Digest, Sha256};

fn missing() -> Fail {
    Fail::Failed("Unexpected response.".into())
}

const WIKIDATA: &str = "https://www.wikidata.org/w/api.php";
const RELATIVES: [(&str, &str); 6] = [
    ("P26", "Spouse"),
    ("P451", "Partner"),
    ("P22", "Father"),
    ("P25", "Mother"),
    ("P3373", "Sibling"),
    ("P40", "Child"),
];
const ACCOUNTS: [(&str, &str, &str); 7] = [
    ("P2002", "X", "https://x.com/"),
    ("P2003", "Instagram", "https://www.instagram.com/"),
    ("P2013", "Facebook", "https://www.facebook.com/"),
    ("P6634", "LinkedIn", "https://www.linkedin.com/in/"),
    ("P2397", "YouTube", "https://www.youtube.com/channel/"),
    ("P2037", "GitHub", "https://github.com/"),
    ("P7085", "TikTok", "https://www.tiktok.com/@"),
];

fn claims<'a>(entity: &'a Value, property: &str) -> impl Iterator<Item = &'a Value> {
    list(&entity["claims"][property])
        .iter()
        .map(|c| &c["mainsnak"]["datavalue"]["value"])
}

pub async fn wikidata(ctx: &Ctx, q: &Query) -> Out {
    let name = q.full_name();
    let found = ctx
        .json(
            WIKIDATA,
            &[
                ("action", "wbsearchentities"),
                ("search", &name),
                ("language", "en"),
                ("type", "item"),
                ("limit", "8"),
                ("format", "json"),
            ],
            &[],
        )
        .await?
        .ok_or_else(missing)?;
    let ids: Vec<String> = list(&found["search"])
        .iter()
        .map(|r| text(&r["id"]))
        .collect();
    if ids.is_empty() {
        return Ok(Done::default());
    }
    let entities = |ids: Vec<String>, props: &'static str| async move {
        ctx.json(
            WIKIDATA,
            &[
                ("action", "wbgetentities"),
                ("ids", &ids.join("|")),
                ("props", props),
                ("languages", "en"),
                ("format", "json"),
            ],
            &[],
        )
        .await?
        .ok_or_else(missing)
    };
    let people = entities(ids.clone(), "labels|descriptions|claims").await?;
    let mut related: Vec<String> = ids
        .iter()
        .flat_map(|id| {
            let entity = &people["entities"][id];
            RELATIVES.iter().flat_map(move |(p, _)| claims(entity, p))
        })
        .map(|v| text(&v["id"]))
        .filter(|id| !id.is_empty())
        .collect();
    related.sort();
    related.dedup();
    related.truncate(50);
    let labels = if related.is_empty() {
        Value::Null
    } else {
        entities(related, "labels").await?
    };
    Ok(parse_wikidata(&ids, &people, &labels, q).into())
}

fn parse_wikidata(ids: &[String], people: &Value, labels: &Value, q: &Query) -> Vec<Finding> {
    let mut findings = vec![];
    for id in ids {
        let entity = &people["entities"][id];
        // Humans only.
        if !claims(entity, "P31").any(|v| v["id"] == "Q5") {
            continue;
        }
        let label = text(&entity["labels"]["en"]["value"]);
        let born: String = claims(entity, "P569")
            .next()
            .map(|v| text(&v["time"]).chars().skip(1).take(10).collect())
            .unwrap_or_default();
        let person = Person {
            name: label.clone(),
            birth_year: born
                .get(..4)
                .and_then(|y| y.parse().ok())
                .filter(|y| *y <= this_year()),
            ..Person::default()
        };
        let Some(matched) = score(q, &person) else {
            continue;
        };
        let (strength, reasons) = (matched.strength, matched.reasons.clone());
        let group = id.clone();
        let page = format!("https://www.wikidata.org/wiki/{id}");
        let mut add = |mut f: Finding| {
            f.group = group.clone();
            findings.push(f);
        };
        add(Finding::new("social", label.clone(), matched)
            .url(page.clone())
            .field("Known as", text(&entity["descriptions"]["en"]["value"]))
            .field("Born", born.replace("-00", "")));
        for (property, network, base) in ACCOUNTS {
            for handle in claims(entity, property).map(text).filter(|h| !h.is_empty()) {
                add(Finding::new(
                    "social",
                    format!("{network}: {handle}"),
                    crate::search::Match {
                        strength,
                        reasons: reasons.clone(),
                    },
                )
                .url(format!("{base}{handle}"))
                .field("Belongs to", label.clone()));
            }
        }
        for (property, relation) in RELATIVES {
            for relative in claims(entity, property).map(|v| text(&v["id"])) {
                let name = text(&labels["entities"][&relative]["labels"]["en"]["value"]);
                if name.is_empty() {
                    continue;
                }
                let mut f = Finding::new(
                    "people",
                    name,
                    crate::search::Match {
                        strength,
                        reasons: vec![format!(
                            "Listed as {} of {label} on Wikidata",
                            relation.to_lowercase()
                        )],
                    },
                )
                .url(format!("https://www.wikidata.org/wiki/{relative}"));
                f.relation = relation.into();
                add(f);
            }
        }
    }
    findings
}

pub async fn orcid(ctx: &Ctx, q: &Query) -> Out {
    let query = format!("family-name:\"{}\" AND given-names:\"{}\"", q.last, q.first);
    let data = ctx
        .json(
            "https://pub.orcid.org/v3.0/expanded-search/",
            &[("q", &query), ("rows", "20")],
            &[("Accept", "application/json".into())],
        )
        .await?
        .ok_or_else(missing)?;
    Ok(list(&data["expanded-result"])
        .iter()
        .filter_map(|r| {
            let name = format!("{} {}", text(&r["given-names"]), text(&r["family-names"]));
            let id = text(&r["orcid-id"]);
            let places: Vec<String> = list(&r["institution-name"])
                .iter()
                .take(6)
                .map(text)
                .collect();
            let person = Person {
                name: name.clone(),
                ..Person::default()
            };
            Some(
                Finding::new("work", name, score(q, &person)?)
                    .url(format!("https://orcid.org/{id}"))
                    .field("Affiliations", joined(&places)),
            )
        })
        .collect::<Vec<_>>()
        .into())
}

const GITHUB: &str = "https://api.github.com";

async fn github_users(ctx: &Ctx, query: &str) -> Result<Vec<String>, Fail> {
    let data = ctx
        .json(
            &format!("{GITHUB}/search/users"),
            &[("q", query), ("per_page", "5")],
            &[],
        )
        .await?
        .ok_or_else(missing)?;
    Ok(list(&data["items"])
        .iter()
        .map(|u| text(&u["login"]))
        .filter(|l| !l.is_empty() && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
        .collect())
}

/// Free-text locations only ever corroborate: they are too loose to contradict anything.
fn mentioned(wanted: &str, location: &str) -> String {
    let (w, l) = (words(wanted), words(location));
    if !w.is_empty() && l.windows(w.len()).any(|part| part == w) {
        wanted.into()
    } else {
        String::new()
    }
}

pub async fn github_name(ctx: &Ctx, q: &Query) -> Out {
    let mut findings = vec![];
    for login in github_users(ctx, &format!("\"{}\" in:name", q.full_name())).await? {
        let Some(user) = ctx
            .json(&format!("{GITHUB}/users/{login}"), &[], &[])
            .await?
        else {
            continue;
        };
        let location = text(&user["location"]);
        let person = Person {
            name: text(&user["name"]),
            city: mentioned(&q.city, &location),
            state: mentioned(&q.state, &location),
            birth_year: None,
        };
        let Some(matched) = score(q, &person) else {
            continue;
        };
        findings.push(
            Finding::new("social", format!("GitHub: {login}"), matched)
                .url(format!("https://github.com/{login}"))
                .field("Name", person.name)
                .field("Location", location)
                .field("Company", text(&user["company"]))
                .field("Website", text(&user["blog"]))
                .field("Public email", text(&user["email"]))
                .field("Bio", text(&user["bio"])),
        );
    }
    Ok(findings.into())
}

/// A social account, kept only if the name it shows is the one searched for.
fn account(
    q: &Query,
    site: &str,
    handle: &str,
    name: &str,
    link: String,
    place: &str,
) -> Option<Finding> {
    let person = Person {
        // Display names carry emoji and the like, which `words` drops.
        name: words(name).join(" "),
        city: mentioned(&q.city, place),
        state: mentioned(&q.state, place),
        birth_year: None,
    };
    let matched = score(q, &person)?;
    Some(
        Finding::new("social", format!("{site}: {handle}"), matched)
            .url(link)
            .field("Name", name)
            .field("Location", place),
    )
}

fn parse_bluesky(data: &Value, q: &Query) -> Vec<Finding> {
    list(&data["actors"])
        .iter()
        .filter_map(|a| {
            let handle = text(&a["handle"]);
            let link = format!("https://bsky.app/profile/{handle}");
            let found = account(q, "Bluesky", &handle, &text(&a["displayName"]), link, "")?;
            Some(found.field("Bio", text(&a["description"])))
        })
        .collect()
}

pub async fn bluesky(ctx: &Ctx, q: &Query) -> Out {
    let data = ctx
        .json(
            "https://public.api.bsky.app/xrpc/app.bsky.actor.searchActors",
            &[("q", &q.full_name()), ("limit", "50")],
            &[],
        )
        .await?
        .ok_or_else(missing)?;
    super::rows(&data, "/actors")?;
    Ok(parse_bluesky(&data, q).into())
}

pub async fn mastodon(ctx: &Ctx, q: &Query) -> Out {
    let data = ctx
        .json(
            "https://mastodon.social/api/v2/search",
            &[("q", &q.full_name()), ("type", "accounts"), ("limit", "40")],
            &[],
        )
        .await?
        .ok_or_else(missing)?;
    let found: Vec<Finding> = list(super::rows(&data, "/accounts")?)
        .iter()
        .filter_map(|a| {
            account(
                q,
                "Mastodon",
                &text(&a["acct"]),
                &text(&a["display_name"]),
                text(&a["url"]),
                "",
            )
        })
        .collect();
    Ok(found.into())
}

pub async fn stackoverflow(ctx: &Ctx, q: &Query) -> Out {
    let data = ctx
        .json(
            "https://api.stackexchange.com/2.3/users",
            &[
                ("inname", &q.full_name()),
                ("site", "stackoverflow"),
                ("pagesize", "50"),
            ],
            &[],
        )
        .await?
        .ok_or_else(missing)?;
    let found: Vec<Finding> = list(super::rows(&data, "/items")?)
        .iter()
        .filter_map(|u| {
            let found = account(
                q,
                "Stack Overflow",
                &text(&u["user_id"]),
                &text(&u["display_name"]),
                text(&u["link"]),
                &text(&u["location"]),
            )?;
            Some(found.field("Website", text(&u["website_url"])))
        })
        .collect();
    Ok(found.into())
}

pub async fn github_email(ctx: &Ctx, q: &Query) -> Out {
    let mut findings = vec![];
    for login in github_users(ctx, &format!("\"{}\" in:email", q.email)).await? {
        // The search matches loosely: keep only accounts whose public address is this one.
        let Some(user) = ctx
            .json(&format!("{GITHUB}/users/{login}"), &[], &[])
            .await?
        else {
            continue;
        };
        if !text(&user["email"]).eq_ignore_ascii_case(&q.email) {
            continue;
        }
        findings.push(
            Finding::new(
                "social",
                format!("GitHub: {login}"),
                exact("likely", "Publishes the email you entered"),
            )
            .url(format!("https://github.com/{login}"))
            .field("Name", text(&user["name"]))
            .field("Location", text(&user["location"])),
        );
    }
    Ok(findings.into())
}

pub async fn breaches(ctx: &Ctx, q: &Query) -> Out {
    let mut address = url("https://api.xposedornot.com/v1/check-email", &[])?;
    address
        .path_segments_mut()
        .map_err(|()| missing())?
        .push(&q.email);
    let Some(bytes) = ctx.get(address, &[], 1_000_000).await? else {
        return Ok(Done::default());
    };
    let data: Value = serde_json::from_slice(&bytes).map_err(|_| missing())?;
    Ok(parse_breaches(&data).into())
}

fn parse_breaches(data: &Value) -> Vec<Finding> {
    let names: Vec<String> = list(&data["breaches"])
        .iter()
        .flat_map(|group| list(group).iter().map(text))
        .collect();
    if names.is_empty() {
        return vec![];
    }
    let count = names.len();
    let mut finding = Finding::new(
        "breaches",
        format!("Email appears in {count} known breaches"),
        exact("likely", "Exact email address"),
    )
    .url("https://xposedornot.com/");
    // In groups so that a long list is not cut off by the field limit.
    for (i, group) in names.chunks(25).enumerate() {
        finding = finding.field(
            &format!("Breaches {}–{}", i * 25 + 1, i * 25 + group.len()),
            group.join(", "),
        );
    }
    vec![finding]
}

pub async fn gravatar(ctx: &Ctx, q: &Query) -> Out {
    let hash = hex::encode(Sha256::digest(q.email.to_lowercase()));
    let data = ctx
        .json(
            &format!("https://api.gravatar.com/v3/profiles/{hash}"),
            &[],
            &[],
        )
        .await?;
    Ok(data.map(|d| parse_gravatar(&d)).unwrap_or_default().into())
}

fn parse_gravatar(data: &Value) -> Vec<Finding> {
    let matched = || exact("likely", "Profile registered to the email you entered");
    let name = text(&data["display_name"]);
    let mut findings = vec![
        Finding::new("social", format!("Gravatar: {name}"), matched())
            .url(text(&data["profile_url"]))
            .field("Location", text(&data["location"]))
            .field("Job title", text(&data["job_title"]))
            .field("Company", text(&data["company"]))
            .field("About", text(&data["description"])),
    ];
    for account in list(&data["verified_accounts"]) {
        findings.push(
            Finding::new(
                "social",
                format!("{}: linked account", text(&account["service_label"])),
                matched(),
            )
            .url(text(&account["url"])),
        );
    }
    findings
}

/// Providers whose domain says nothing about the person using it.
const SHARED_MAIL: [&str; 16] = [
    "aol.com",
    "comcast.net",
    "gmail.com",
    "googlemail.com",
    "gmx.com",
    "hotmail.com",
    "icloud.com",
    "live.com",
    "mail.com",
    "me.com",
    "msn.com",
    "outlook.com",
    "proton.me",
    "protonmail.com",
    "yahoo.com",
    "ymail.com",
];

pub async fn domain(ctx: &Ctx, q: &Query) -> Out {
    let domain = q
        .email
        .rsplit('@')
        .next()
        .unwrap_or_default()
        .to_lowercase();
    if SHARED_MAIL.contains(&domain.as_str()) {
        return Err(Fail::Skipped(
            "A shared mail provider; its registration says nothing about this person.".into(),
        ));
    }
    let Some(data) = ctx
        .json(&format!("https://rdap.org/domain/{domain}"), &[], &[])
        .await?
    else {
        return Ok(Done::default());
    };
    let registered = list(&data["events"])
        .iter()
        .find(|e| e["eventAction"] == "registration")
        .map(|e| text(&e["eventDate"]));
    let people: Vec<String> = list(&data["entities"])
        .iter()
        .flat_map(|e| {
            list(&e["vcardArray"][1])
                .iter()
                .filter(|v| v[0] == "fn")
                .map(|v| text(&v[3]))
        })
        .collect();
    let servers: Vec<String> = list(&data["nameservers"])
        .iter()
        .map(|n| text(&n["ldhName"]))
        .collect();
    Ok(vec![
        Finding::new(
            "contact",
            format!("Domain {domain}"),
            exact("likely", "Domain of the email you entered"),
        )
        .url(format!("https://lookup.icann.org/en/lookup?name={domain}"))
        .field(
            "Registered",
            registered
                .unwrap_or_default()
                .chars()
                .take(10)
                .collect::<String>(),
        )
        .field("Named in record", joined(&people))
        .field("Name servers", joined(&servers)),
    ]
    .into())
}

pub async fn census(ctx: &Ctx, q: &Query) -> Out {
    let line = joined(&[q.address.clone(), q.city.clone(), q.state.clone()]);
    let data = ctx
        .json(
            "https://geocoding.geo.census.gov/geocoder/locations/onelineaddress",
            &[
                ("address", &line),
                ("benchmark", "Public_AR_Current"),
                ("format", "json"),
            ],
            &[],
        )
        .await?
        .ok_or_else(missing)?;
    Ok(list(&data["result"]["addressMatches"])
        .iter()
        .take(5)
        .map(|m| {
            let matched = text(&m["matchedAddress"]);
            let (x, y) = (text(&m["coordinates"]["x"]), text(&m["coordinates"]["y"]));
            let map = url(
                "https://www.openstreetmap.org/",
                &[("mlat", &y), ("mlon", &x)],
            )
            .map(String::from)
            .unwrap_or_default();
            let mut f = Finding::new(
                "contact",
                matched.clone(),
                exact("likely", "Standardised form of the address you entered"),
            )
            .url(map)
            .field("Coordinates", format!("{y}, {x}"));
            f.address = matched;
            f
        })
        .collect::<Vec<_>>()
        .into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn family_and_accounts_come_from_matching_people_only() {
        let claim = |v: Value| json!([{ "mainsnak": { "datavalue": { "value": v } } }]);
        let people = json!({"entities":{
            "Q1":{"labels":{"en":{"value":"Alex Example"}},"claims":{"P31":claim(json!({"id":"Q5"})),"P26":claim(json!({"id":"Q9"})),"P2002":claim(json!("alexx")),"P569":claim(json!({"time":"+1980-00-00T00:00:00Z"}))}},
            "Q2":{"labels":{"en":{"value":"Alex Example"}},"claims":{"P31":claim(json!({"id":"Q11424"}))}}}});
        let labels = json!({"entities":{"Q9":{"labels":{"en":{"value":"Sam Example"}}}}});
        let q = Query {
            first: "Alex".into(),
            last: "Example".into(),
            ..Query::default()
        };
        let found = parse_wikidata(&["Q1".into(), "Q2".into()], &people, &labels, &q);
        assert_eq!(found.len(), 3);
        assert!(
            found
                .iter()
                .all(|f| f.group == "Q1" && f.strength == "possible")
        );
        assert_eq!(found[1].url, "https://x.com/alexx");
        assert_eq!(
            (found[2].relation.as_str(), found[2].title.as_str()),
            ("Spouse", "Sam Example")
        );
    }

    #[test]
    fn email_sources() {
        let found = parse_breaches(&json!({"breaches":[["One","Two"]]}));
        assert_eq!(
            found[0].fields[0],
            ("Breaches 1–2".to_string(), "One, Two".to_string())
        );
        assert!(parse_breaches(&json!({"Error":"Not found"})).is_empty());
        let found = parse_gravatar(
            &json!({"display_name":"Alex","verified_accounts":[{"service_label":"Mastodon","url":"https://example.social/@a"}]}),
        );
        assert_eq!(
            (found.len(), found[1].title.as_str()),
            (2, "Mastodon: linked account")
        );
        assert_eq!(mentioned("Austin", "Austin, TX"), "Austin");
        assert_eq!(mentioned("TX", "Berlin"), "");
    }

    #[test]
    fn social_accounts_need_the_same_name() {
        let q = Query {
            first: "Alex".into(),
            last: "Example".into(),
            ..Query::default()
        };
        let data = serde_json::json!({"actors": [
            {"handle": "a.bsky.social", "displayName": "Alex Example 🌵", "description": "hi"},
            {"handle": "b.bsky.social", "displayName": "Alex Example Fan Club"},
            {"handle": "c.bsky.social"},
        ]});
        let found = parse_bluesky(&data, &q);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].url, "https://bsky.app/profile/a.bsky.social");
    }
}
