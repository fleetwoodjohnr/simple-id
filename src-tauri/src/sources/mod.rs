//! The sources, and the one way they reach the network: HTTPS, a timeout, a size cap and a
//! minimum interval per source.

mod enformion;
mod identity;
mod records;
mod states;
mod username;
mod web;

use crate::search::{Match, Query};
use serde::Serialize;
use serde_json::Value;
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::Mutex,
    time::{Duration, Instant},
};

#[derive(Clone, Serialize, Debug, Default)]
pub struct Finding {
    pub source: &'static str,
    /// `court`, `watchlist`, `people`, `contact`, `work`, `donations`, `social`, `web`, `breaches`
    /// or `enformion` (which is never saved).
    pub category: &'static str,
    pub title: String,
    pub fields: Vec<(String, String)>,
    pub url: String,
    pub address: String,
    pub relation: String,
    /// Records sharing a group are about one person: judging one judges all.
    pub group: String,
    /// `likely` or `possible`. Only the person can make it `confirmed`.
    pub strength: &'static str,
    pub reasons: Vec<String>,
    pub retrieved: String,
}

impl Finding {
    pub fn new(category: &'static str, title: impl Into<String>, matched: Match) -> Self {
        Self {
            category,
            title: title.into(),
            strength: matched.strength,
            reasons: matched.reasons,
            ..Self::default()
        }
    }

    pub fn url(mut self, url: impl Into<String>) -> Self {
        self.url = url.into();
        self
    }

    /// Adds a field unless the value is empty.
    pub fn field(mut self, name: &str, value: impl Into<String>) -> Self {
        let value = value.into();
        if !value.trim().is_empty() {
            self.fields
                .push((name.into(), value.chars().take(600).collect()));
        }
        self
    }
}

pub fn exact(strength: &'static str, reason: &str) -> Match {
    Match {
        strength,
        reasons: vec![reason.into()],
    }
}

/// A JSON string or number as text; anything else is empty.
pub fn text(value: &Value) -> String {
    match value {
        Value::String(s) => s.trim().to_string(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

pub fn list(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

/// The array a successful answer always has. Without it "nothing found" would be a guess.
pub fn rows<'a>(data: &'a Value, key: &str) -> Result<&'a Value, Fail> {
    data.pointer(key)
        .filter(|v| v.is_array())
        .ok_or_else(|| Fail::Failed("Unexpected response.".into()))
}

/// Non-empty strings from an array, joined.
pub fn joined(values: &[String]) -> String {
    values
        .iter()
        .filter(|s| !s.is_empty())
        .cloned()
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn this_year() -> i32 {
    time::OffsetDateTime::now_utc().year()
}

#[derive(Debug)]
pub enum Fail {
    /// Not attempted, for a reason the person can act on.
    Skipped(String),
    Failed(String),
}

#[derive(Default, Debug)]
pub struct Done {
    pub findings: Vec<Finding>,
    /// Anything the person should know about what was and was not covered.
    pub note: String,
}

impl From<Vec<Finding>> for Done {
    fn from(findings: Vec<Finding>) -> Self {
        Self {
            findings,
            note: String::new(),
        }
    }
}

pub type Out = Result<Done, Fail>;

#[derive(Clone, Copy, Serialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Input {
    Name,
    Email,
    Username,
    Address,
    /// Anything typed.
    Any,
    /// A name, or an email address to take a username from.
    Guess,
    /// A name, email or phone number, when the person asked for it.
    Lookup,
}

#[derive(Serialize)]
pub struct Source {
    pub id: &'static str,
    pub label: &'static str,
    pub input: Input,
    pub host: &'static str,
    /// What leaves this computer.
    pub sends: &'static str,
    pub about: &'static str,
}

impl Source {
    pub fn applies(&self, q: &Query) -> bool {
        let given = |s: &String| !s.is_empty();
        match self.input {
            Input::Name => given(&q.last),
            Input::Email => given(&q.email),
            Input::Username => given(&q.username),
            Input::Address => given(&q.address),
            Input::Any => true,
            Input::Guess => given(&q.last) || given(&q.email),
            Input::Lookup => q.enformion && (given(&q.last) || given(&q.email) || given(&q.phone)),
        }
    }
}

macro_rules! sources {
    ($(($id:literal, $label:literal, $input:ident, $host:literal, $sends:literal, $about:literal, $run:path),)*) => {
        pub const SOURCES: &[Source] = &[$(Source { id: $id, label: $label, input: Input::$input, host: $host, sends: $sends, about: $about }),*];

        pub async fn run(id: &'static str, ctx: &Ctx, q: &Query) -> Out {
            throttle(id).await;
            match id {
                $($id => $run(ctx, q).await,)*
                _ => Err(Fail::Failed("Unknown source".into())),
            }
        }
    };
}

sources! {
    ("web", "Web search", Any, "api.tavily.com or www.bing.com", "Name, city, state, and any email, phone, username or address", "Profiles, obituaries, court stories and directory pages. Uses Tavily with a key, otherwise Bing.", web::search),
    ("news", "News", Name, "news.google.com", "Name, city and state", "Local stories and death notices.", web::news),
    ("states", "State records", Name, "Open data sites of CO, CT, DE, IL, NY, OR, TX, WA", "Name and state", "Licences, business officers and agents, medical conduct actions and King County bookings. Other states publish none here.", states::search),
    ("fbi", "FBI Wanted", Name, "api.fbi.gov", "Name", "Wanted and missing persons notices.", records::fbi),
    ("bop", "Federal inmate locator", Name, "www.bop.gov", "Name", "Federal prison records since 1982. State prisons are separate: use the links.", records::bop),
    ("ofac", "OFAC sanctions", Name, "sanctionslistservice.ofac.treas.gov", "Nothing: the list is downloaded and searched here", "US Treasury sanctions list.", records::ofac),
    ("leie", "HHS exclusions", Name, "oig.hhs.gov", "Nothing: the list is downloaded and searched here", "People barred from federal health programmes, with birth date and address.", records::leie),
    ("courtlistener", "CourtListener", Name, "www.courtlistener.com", "Name", "Federal dockets and court opinions. Needs a free token.", records::courtlistener),
    ("fec", "Campaign donations", Name, "api.open.fec.gov", "Name and state", "Federal political donations with city, employer and occupation.", records::fec),
    ("npi", "Medical licences", Name, "npiregistry.cms.hhs.gov", "Name and state", "Healthcare provider registry with practice address and phone.", records::npi),
    ("wikidata", "Wikidata", Name, "www.wikidata.org", "Name", "Family and social accounts of publicly notable people only.", identity::wikidata),
    ("orcid", "ORCID", Name, "pub.orcid.org", "Name", "Researcher profiles and affiliations.", identity::orcid),
    ("github", "GitHub people", Name, "api.github.com", "Name", "Developer profiles with a matching name.", identity::github_name),
    ("bluesky", "Bluesky", Name, "public.api.bsky.app", "Name", "Accounts showing this name.", identity::bluesky),
    ("mastodon", "Mastodon", Name, "mastodon.social", "Name", "Accounts showing this name.", identity::mastodon),
    ("stackoverflow", "Stack Overflow", Name, "api.stackexchange.com", "Name", "Accounts showing this name.", identity::stackoverflow),
    ("xposedornot", "Breach exposure", Email, "api.xposedornot.com", "Email address", "Public data breaches that included the address.", identity::breaches),
    ("gravatar", "Gravatar", Email, "api.gravatar.com", "SHA-256 of the email", "Public profile and linked accounts.", identity::gravatar),
    ("github-email", "GitHub by email", Email, "api.github.com", "Email address", "Accounts that publish this address.", identity::github_email),
    ("domain", "Email domain", Email, "rdap.org", "The domain only", "Registration record for a private or company domain.", identity::domain),
    ("usernames", "Username sweep", Username, "About 590 websites", "Username, to each site", "WhatsMyName project dataset, CC BY-SA 4.0.", username::sweep),
    ("guessed", "Guessed usernames", Guess, "About 590 websites", "Usernames made from the name or email address, to each site", "Keeps an account made from the name only if its page shows the full name.", username::guessed),
    ("enformion", "EnformionGO", Lookup, "devapi.enformion.com", "Name, city, state, email and phone", "Paid people search: addresses, phones, emails and relatives. Uses your monthly matches; results are not saved or exported.", enformion::search),
    ("census", "US Census geocoder", Address, "geocoding.geo.census.gov", "Street address", "Standardised address and coordinates.", identity::census),
}

/// At most one start per source per second.
async fn throttle(id: &'static str) {
    static LAST: Mutex<Option<HashMap<&'static str, Instant>>> = Mutex::new(None);
    let wait = {
        let Ok(mut guard) = LAST.lock() else { return };
        let map = guard.get_or_insert_default();
        let start = map.get(id).map_or_else(Instant::now, |t| {
            (*t + Duration::from_secs(1)).max(Instant::now())
        });
        map.insert(id, start);
        start.saturating_duration_since(Instant::now())
    };
    if !wait.is_zero() {
        let _ = tauri::async_runtime::spawn_blocking(move || std::thread::sleep(wait)).await;
    }
}

/// The API keys the person has entered; empty when not.
#[derive(Default)]
pub struct Keys {
    pub courtlistener: String,
    pub fec: String,
    pub tavily: String,
    pub enformion_name: String,
    pub enformion_password: String,
}

pub struct Ctx {
    web: reqwest::Client,
    /// Follows no redirect: a username check reads the first status code.
    pub probe: reqwest::Client,
    pub keys: Keys,
    cache: PathBuf,
}

pub const AGENT: &str = concat!("Simple-ID/", env!("CARGO_PKG_VERSION"));

impl Ctx {
    pub fn new(cache: PathBuf, keys: Keys) -> Result<Self, String> {
        let client = |redirect, secs| {
            reqwest::Client::builder()
                .https_only(true)
                .redirect(redirect)
                .connect_timeout(Duration::from_secs(8))
                .timeout(Duration::from_secs(secs))
                .user_agent(AGENT)
                .build()
                .map_err(|_| "Network setup failed".to_string())
        };
        Ok(Self {
            web: client(reqwest::redirect::Policy::limited(3), 45)?,
            probe: client(reqwest::redirect::Policy::none(), 12)?,
            keys,
            cache,
        })
    }

    /// The body of a successful response, `None` for 404. Errors never quote the URL, which may
    /// hold a key.
    pub async fn get(
        &self,
        url: reqwest::Url,
        headers: &[(&str, String)],
        limit: usize,
    ) -> Result<Option<Vec<u8>>, Fail> {
        send(self.web.get(url), headers, limit).await
    }

    /// Sends JSON and reads JSON back.
    pub async fn post(
        &self,
        address: &str,
        body: &Value,
        headers: &[(&str, String)],
    ) -> Result<Value, Fail> {
        let request = self.web.post(url(address, &[])?).json(body);
        let bytes = send(request, headers, 8_000_000)
            .await?
            .ok_or_else(|| Fail::Failed("The service was not found.".into()))?;
        serde_json::from_slice(&bytes).map_err(|_| Fail::Failed("Unexpected response.".into()))
    }

    pub async fn json(
        &self,
        base: &str,
        params: &[(&str, &str)],
        headers: &[(&str, String)],
    ) -> Result<Option<Value>, Fail> {
        let url = url(base, params)?;
        let Some(bytes) = self.get(url, headers, 8_000_000).await? else {
            return Ok(None);
        };
        serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|_| Fail::Failed("Unexpected response.".into()))
    }

    /// A public list, downloaded at most once a day. A stale copy is better than none. `valid`
    /// recognises the real file: an error page must not be kept and read as "no matches".
    pub async fn cached(
        &self,
        name: &str,
        address: &str,
        valid: fn(&[u8]) -> bool,
    ) -> Result<(String, String), Fail> {
        let path = self.cache.join(name);
        let age = std::fs::metadata(&path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok());
        let read = |note: String| {
            std::fs::read(&path)
                .map(|b| (String::from_utf8_lossy(&b).into_owned(), note))
                .map_err(|_| Fail::Failed("Couldn't read the downloaded list.".into()))
        };
        if age.is_some_and(|a| a < Duration::from_secs(86_400)) {
            return read(String::new());
        }
        match self.get(url(address, &[])?, &[], 40_000_000).await {
            Ok(Some(bytes)) if valid(&bytes) => {
                let _ = std::fs::create_dir_all(&self.cache);
                let part = path.with_extension("part");
                std::fs::write(&part, &bytes)
                    .and_then(|()| std::fs::rename(&part, &path))
                    .map_err(|_| Fail::Failed("Couldn't store the downloaded list.".into()))?;
                read(String::new())
            }
            Ok(_) if age.is_none() => Err(Fail::Failed(
                "The download was not the expected list.".into(),
            )),
            Err(e) if age.is_none() => Err(e),
            _ => read(format!(
                "Couldn't refresh the list; searched a copy {} days old.",
                age.map_or(0, |a| a.as_secs() / 86_400)
            )),
        }
    }
}

async fn send(
    mut request: reqwest::RequestBuilder,
    headers: &[(&str, String)],
    limit: usize,
) -> Result<Option<Vec<u8>>, Fail> {
    for (name, value) in headers {
        request = request.header(*name, value);
    }
    let response = request.send().await.map_err(|e| {
        let host = e
            .url()
            .and_then(reqwest::Url::host_str)
            .unwrap_or("the service");
        Fail::Failed(format!("Couldn't reach {host}."))
    })?;
    let host = response.url().host_str().unwrap_or_default().to_string();
    match response.status().as_u16() {
        200 => read(response, limit).await.map(Some).map_err(Fail::Failed),
        404 => Ok(None),
        429 => Err(Fail::Failed("Rate limited. Try again later.".into())),
        code => Err(Fail::Failed(format!(
            "{host} refused the request ({code})."
        ))),
    }
}

pub async fn read(mut response: reqwest::Response, limit: usize) -> Result<Vec<u8>, String> {
    let mut bytes = vec![];
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| "Incomplete response.".to_string())?
    {
        if bytes.len() + chunk.len() > limit {
            return Err("Response too large.".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

pub fn url(base: &str, params: &[(&str, &str)]) -> Result<reqwest::Url, Fail> {
    let mut url = reqwest::Url::parse(base).map_err(|_| Fail::Failed("Bad address.".into()))?;
    if !params.is_empty() {
        url.query_pairs_mut().extend_pairs(params);
    }
    Ok(url)
}

/// Rows of an RFC 4180 CSV file.
pub fn csv(data: &str) -> impl Iterator<Item = Vec<String>> {
    let mut chars = data.chars().peekable();
    std::iter::from_fn(move || {
        chars.peek()?;
        let mut row = vec![String::new()];
        let mut quoted = false;
        while let Some(c) = chars.next() {
            let field = row.last_mut()?;
            match c {
                '"' if quoted && chars.peek() == Some(&'"') => {
                    chars.next();
                    field.push('"');
                }
                '"' => quoted = !quoted,
                ',' if !quoted => row.push(String::new()),
                '\n' if !quoted => break,
                '\r' if !quoted => {}
                c => field.push(c),
            }
        }
        Some(row)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_quotes_commas_and_newlines() {
        let rows: Vec<_> = csv("a,\"b, \"\"c\"\"\",\"d\ne\"\r\n1,,3\n").collect();
        assert_eq!(
            rows,
            vec![vec!["a", "b, \"c\"", "d\ne"], vec!["1", "", "3"]]
        );
    }

    #[test]
    fn source_ids_are_unique_and_inputs_select_sources() {
        let mut ids: Vec<_> = SOURCES.iter().map(|s| s.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), SOURCES.len());
        let q = Query {
            email: "a@example.com".into(),
            ..Query::default()
        };
        let asked = |q: &Query| {
            let ids = SOURCES.iter().filter(|s| s.applies(q)).map(|s| s.id);
            ids.collect::<Vec<_>>()
        };
        assert_eq!(
            asked(&q),
            [
                "web",
                "xposedornot",
                "gravatar",
                "github-email",
                "domain",
                "guessed"
            ]
        );
        // The paid source runs only when asked for.
        let paid = Query {
            enformion: true,
            ..q.clone()
        };
        assert!(!asked(&q).contains(&"enformion") && asked(&paid).contains(&"enformion"));
    }
}

/// `cargo test -p simple-id live -- --ignored --nocapture`. Prints counts only.
#[test]
#[ignore = "Contacts the public services with test and public-figure inputs"]
fn live() {
    let cache = std::env::temp_dir().join(crate::store::random());
    let ctx = Ctx::new(cache.clone(), Keys::default()).expect("client");
    let named = |first: &str, last: &str| Query {
        first: first.into(),
        last: last.into(),
        ..Query::default()
    };
    let queries = [
        named("Ada", "Lovelace"),
        named("John", "Smith"),
        Query {
            state: "CO".into(),
            city: "Denver".into(),
            ..named("John", "Smith")
        },
        Query {
            email: "test@example.com".into(),
            ..Query::default()
        },
        Query {
            username: "torvalds".into(),
            ..Query::default()
        },
        Query {
            address: "1600 Pennsylvania Ave NW".into(),
            city: "Washington".into(),
            state: "DC".into(),
            ..Query::default()
        },
    ];
    for q in queries {
        println!(
            "-- {:?}",
            [&q.full_name(), &q.email, &q.username, &q.address]
        );
        tauri::async_runtime::block_on(crate::search::run(&ctx, &q, |e| {
            if e.status != "running" {
                println!(
                    "{:14} {:8} {:3} {}",
                    e.source,
                    e.status,
                    e.findings.len(),
                    e.message
                );
            }
        }));
    }
    let _ = std::fs::remove_dir_all(cache);
}
