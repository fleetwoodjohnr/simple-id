//! Web and news search. Tavily when a key is set, otherwise Bing's RSS feed; news from Google
//! News' RSS feed. Both feeds are licensed for personal feed readers only. A result is kept only
//! if it mentions what was searched for: search engines pad their answers with unrelated pages.

use super::{Ctx, Done, Fail, Finding, Out, exact, list, text, url};
use crate::search::{Match, Person, Query, score, words};
use futures_util::StreamExt;
use serde_json::json;
use std::collections::HashSet;

#[derive(Debug, Default)]
struct Hit {
    title: String,
    url: String,
    snippet: String,
    date: String,
}

/// Markup removed and whitespace collapsed.
fn plain(html: &str) -> String {
    let mut out = String::new();
    let mut tag = false;
    for c in html.chars() {
        match c {
            '<' => tag = true,
            '>' if tag => {
                tag = false;
                out.push(' ');
            }
            c if !tag => out.push(c),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn rss(bytes: &[u8]) -> Result<Vec<Hit>, Fail> {
    let unexpected = || Fail::Failed("Unexpected response.".into());
    let source = std::str::from_utf8(bytes).map_err(|_| unexpected())?;
    let document = roxmltree::Document::parse(source).map_err(|_| unexpected())?;
    if !document.root_element().has_tag_name("rss") {
        return Err(unexpected());
    }
    Ok(document
        .descendants()
        .filter(|n| n.has_tag_name("item"))
        .map(|item| {
            let of = |name: &str| {
                item.children()
                    .find(|c| c.has_tag_name(name))
                    .and_then(|c| c.text())
                    .unwrap_or_default()
                    .trim()
                    .to_string()
            };
            Hit {
                title: of("title"),
                url: of("link"),
                snippet: plain(&of("description")),
                date: of("pubDate"),
            }
        })
        .collect())
}

fn digits(text: &str) -> String {
    text.chars().filter(char::is_ascii_digit).collect()
}

/// Does `needle` appear as a run of whole words in `haystack`?
fn mentions(haystack: &[String], needle: &str) -> bool {
    let needle = words(needle);
    !needle.is_empty() && haystack.windows(needle.len()).any(|w| w == needle)
}

/// The name as written on the page: first and last no more than one word apart, or "Last, First".
/// A last name may be several words ("De La Cruz", "Smith-Jones").
fn name_in(q: &Query, text: &[String]) -> Option<String> {
    let (first, last) = (words(&q.first), words(&q.last));
    let first = first.first()?;
    if last.is_empty() {
        return None;
    }
    let last_at = |i: usize| text.get(i..i + last.len()) == Some(&last[..]);
    (0..text.len()).find_map(|i| {
        if &text[i] == first {
            let j = (i + 1..=i + 2).find(|j| last_at(*j))?;
            Some(text[i..j + last.len()].join(" "))
        } else if last_at(i) && text.get(i + last.len()) == Some(first) {
            Some(format!("{first} {}", last.join(" ")))
        } else {
            None
        }
    })
}

/// `None` when the page mentions nothing that was searched for.
fn matched(q: &Query, hit: &Hit) -> Option<Match> {
    let all = format!("{} {} {}", hit.title, hit.snippet, hit.url);
    let lower = all.to_lowercase();
    let tokens = words(&all);
    if !q.email.is_empty() && lower.contains(&q.email.to_lowercase()) {
        return Some(exact("likely", "Mentions the email address"));
    }
    let phone = digits(&q.phone);
    let phone = &phone[phone.len().saturating_sub(10)..];
    // Digits with the usual separators, so that unrelated numbers do not run together.
    if phone.len() == 10
        && all
            .split(|c: char| !(c.is_ascii_digit() || " ()-.+".contains(c)))
            .any(|run| digits(run).contains(phone))
    {
        return Some(exact("likely", "Mentions the phone number"));
    }
    if mentions(&tokens, &q.address) {
        return Some(exact("likely", "Mentions the street address"));
    }
    if let Some(name) = name_in(q, &tokens) {
        let city = if mentions(&tokens, &q.city) {
            q.city.clone()
        } else {
            String::new()
        };
        let person = Person {
            name,
            city,
            ..Person::default()
        };
        if let Some(found) = score(q, &person) {
            return Some(found);
        }
    }
    let username = q.username.to_lowercase();
    (!username.is_empty()
        && lower
            .split(|c: char| !(c.is_alphanumeric() || "._-".contains(c)))
            .any(|token| token.trim_matches('.') == username))
    .then(|| exact("possible", "Mentions the username"))
}

fn category(hit: &Hit) -> &'static str {
    let host = url(&hit.url, &[])
        .ok()
        .and_then(|u| u.host_str().map(str::to_string))
        .unwrap_or_default();
    let on = |sites: &[&str]| {
        sites
            .iter()
            .any(|s| host == *s || host.ends_with(&format!(".{s}")))
    };
    let about = format!("{} {}", hit.title, hit.url).to_lowercase();
    let says = |terms: &[&str]| terms.iter().any(|t| about.contains(t));
    if on(&["linkedin.com"]) {
        "work"
    } else if on(&[
        "facebook.com",
        "instagram.com",
        "x.com",
        "twitter.com",
        "tiktok.com",
        "youtube.com",
        "reddit.com",
        "pinterest.com",
        "threads.net",
    ]) {
        "social"
    } else if on(&[
        "legacy.com",
        "findagrave.com",
        "dignitymemorial.com",
        "tributearchive.com",
    ]) || says(&["obituar", "funeral"])
    {
        "people"
    } else if on(&[
        "whitepages.com",
        "truepeoplesearch.com",
        "fastpeoplesearch.com",
        "spokeo.com",
        "radaris.com",
        "mylife.com",
        "thatsthem.com",
        "peekyou.com",
        "nuwber.com",
        "usphonebook.com",
        "cyberbackgroundchecks.com",
        "peoplefinders.com",
        "beenverified.com",
        "intelius.com",
        "instantcheckmate.com",
    ]) {
        "contact"
    } else if says(&[
        "arrest",
        "mugshot",
        "indicted",
        "sentenced",
        "charged",
        "inmate",
        "court",
        "sheriff",
    ]) {
        "court"
    } else {
        "web"
    }
}

fn finding(q: &Query, hit: Hit) -> Option<Finding> {
    let mut found = matched(q, &hit)?;
    let category = category(&hit);
    // A page about a crime that names the city is still no proof it is this person.
    if category == "court" {
        found.strength = "possible";
    }
    let excerpt = if hit.snippet.starts_with(&hit.title) {
        String::new()
    } else {
        hit.snippet
    };
    Some(
        Finding::new(category, hit.title, found)
            .url(hit.url)
            .field("Excerpt", excerpt)
            .field("Published", hit.date),
    )
}

/// The place as typed, for narrowing a query.
fn place(q: &Query) -> String {
    [&q.city, &q.state]
        .iter()
        .filter(|s| !s.is_empty())
        .map(|s| s.as_str())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Each query with the site it is limited to, if any. Bing's feed answers a name alone far better
/// than a name with anything added (it then tends to search for the first word only), so without
/// `tavily` the place and topic searches are left out and `matched` sorts by city.
fn queries(q: &Query, tavily: bool) -> Vec<(String, &'static str)> {
    let mut out = vec![];
    let place = if tavily { place(q) } else { String::new() };
    let with = |terms: String| format!("{terms} {place}").trim().to_string();
    if !q.last.is_empty() {
        let name = format!("\"{}\"", q.full_name());
        out.push((with(name.clone()), ""));
        if tavily && q.middle.len() > 2 {
            out.push((with(format!("\"{} {} {}\"", q.first, q.middle, q.last)), ""));
        }
        out.push((with(name.clone()), "linkedin.com"));
        out.push((with(name.clone()), "facebook.com"));
        if tavily {
            out.push((with(format!("{name} obituary")), ""));
            out.push((with(format!("{name} arrest OR charged OR court")), ""));
            out.push((with(format!("{name} address phone")), ""));
        }
    }
    if !q.email.is_empty() {
        out.push((format!("\"{}\"", q.email), ""));
    }
    if !q.phone.is_empty() {
        let all = digits(&q.phone);
        let all = &all[all.len().saturating_sub(10)..];
        let terms = if all.len() == 10 {
            let (area, exchange, line) = (&all[..3], &all[3..6], &all[6..]);
            format!("\"{area}-{exchange}-{line}\" OR \"({area}) {exchange}-{line}\"")
        } else {
            format!("\"{}\"", q.phone)
        };
        out.push((terms, ""));
    }
    if !q.username.is_empty() {
        out.push((format!("\"{}\"", q.username), ""));
    }
    if !q.address.is_empty() {
        out.push((with(format!("\"{}\"", q.address)), ""));
    }
    out
}

async fn ask(ctx: &Ctx, terms: &str, site: &str) -> Result<Vec<Hit>, Fail> {
    if ctx.keys.tavily.is_empty() {
        let terms = if site.is_empty() {
            terms.to_string()
        } else {
            format!("site:{site} {terms}")
        };
        let address = url(
            "https://www.bing.com/search",
            &[("format", "rss"), ("q", &terms)],
        )?;
        let bytes = ctx.get(address, &[], 2_000_000).await?;
        return rss(&bytes.unwrap_or_default());
    }
    let mut body = json!({"query": terms, "max_results": 10, "search_depth": "basic"});
    if !site.is_empty() {
        body["include_domains"] = json!([site]);
    }
    let key = format!("Bearer {}", ctx.keys.tavily);
    let data = ctx
        .post(
            "https://api.tavily.com/search",
            &body,
            &[("Authorization", key)],
        )
        .await?;
    super::rows(&data, "/results")?;
    Ok(list(&data["results"])
        .iter()
        .map(|r| Hit {
            title: text(&r["title"]),
            url: text(&r["url"]),
            snippet: plain(&text(&r["content"])),
            date: text(&r["published_date"]),
        })
        .collect())
}

pub async fn search(ctx: &Ctx, q: &Query) -> Out {
    const MOST: usize = 80;
    let tavily = !ctx.keys.tavily.is_empty();
    let queries = queries(q, tavily);
    let asked: Vec<_> = queries
        .iter()
        .map(|(terms, site)| ask(ctx, terms, site))
        .collect();
    let answers: Vec<_> = futures_util::stream::iter(asked)
        .buffered(3)
        .collect()
        .await;
    let total = answers.len();
    let mut failed = 0;
    let mut last = None;
    let mut seen = HashSet::new();
    let mut findings = vec![];
    for answer in answers {
        match answer {
            Ok(hits) => findings.extend(
                hits.into_iter()
                    .filter(|h| seen.insert(h.url.clone()))
                    .filter_map(|h| finding(q, h)),
            ),
            Err(e) => {
                failed += 1;
                last = Some(e);
            }
        }
    }
    if let Some(e) = last.filter(|_| failed == total) {
        return Err(e);
    }
    findings.truncate(MOST);
    let mut note = if tavily {
        "Searched with Tavily.".to_string()
    } else if findings.is_empty() {
        "Bing's free feed returned nothing about this. It is unreliable: add a free Tavily key in Settings.".to_string()
    } else {
        "Searched with Bing's feed. A free Tavily key in Settings finds far more.".to_string()
    };
    if failed > 0 {
        note = format!("{note} {failed} of {total} searches failed.");
    }
    Ok(Done { findings, note })
}

pub async fn news(ctx: &Ctx, q: &Query) -> Out {
    let terms = format!("\"{}\" {}", q.full_name(), place(q));
    let address = url(
        "https://news.google.com/rss/search",
        &[
            ("q", terms.trim()),
            ("hl", "en-US"),
            ("gl", "US"),
            ("ceid", "US:en"),
        ],
    )?;
    let bytes = ctx.get(address, &[], 4_000_000).await?;
    let findings: Vec<Finding> = rss(&bytes.unwrap_or_default())?
        .into_iter()
        // The snippet of a Google News item is only its headline again.
        .map(|h| Hit {
            snippet: String::new(),
            ..h
        })
        .filter_map(|h| {
            // Its link is a redirect with a meaningless address, so only the headline counts.
            let headline = Hit {
                title: h.title.clone(),
                ..Hit::default()
            };
            let mut found = matched(q, &headline)?;
            found.strength = "possible";
            let category = match category(&headline) {
                "people" => "people",
                "court" => "court",
                _ => "web",
            };
            Some(
                Finding::new(category, h.title, found)
                    .url(h.url)
                    .field("Published", h.date),
            )
        })
        .take(30)
        .collect();
    Ok(findings.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn query() -> Query {
        Query {
            first: "Alex".into(),
            last: "Example".into(),
            city: "Austin".into(),
            state: "TX".into(),
            ..Query::default()
        }
    }

    fn hit(title: &str, snippet: &str, url: &str) -> Hit {
        Hit {
            title: title.into(),
            snippet: snippet.into(),
            url: url.into(),
            date: String::new(),
        }
    }

    #[test]
    fn feeds_are_read_and_error_pages_refused() {
        let feed = br#"<?xml version="1.0"?><rss version="2.0"><channel><title>x</title><item><title>Alex &amp; Co</title><link>https://example.com/a</link><description>&lt;b&gt;Alex&lt;/b&gt;  Example</description></item></channel></rss>"#;
        let hits = rss(feed).expect("feed");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].title, "Alex & Co");
        assert_eq!(hits[0].snippet, "Alex Example");
        assert!(rss(b"<html><body>Blocked</body></html>").is_err());
        assert!(rss(b"Too many requests").is_err());
    }

    #[test]
    fn only_pages_that_mention_the_search_are_kept() {
        let q = query();
        let strength = |h: Hit| matched(&q, &h).map(|m| m.strength);
        // The name alone, then with the city.
        assert_eq!(
            strength(hit("Alex Example - LinkedIn", "", "")),
            Some("possible")
        );
        assert_eq!(
            strength(hit("Alex Example", "Lives in Austin", "")),
            Some("likely")
        );
        assert_eq!(strength(hit("Example, Alex", "", "")), Some("possible"));
        assert_eq!(strength(hit("Alex Q. Example", "", "")), Some("possible"));
        assert_eq!(strength(hit("Alex and Sam Jones Example", "", "")), None);
        assert_eq!(strength(hit("Alex Smith", "An example", "")), None);
        assert_eq!(strength(hit("John 1", "In the beginning", "")), None);
        let long = Query {
            last: "De La Cruz-Example".into(),
            ..query()
        };
        for title in ["Alex De La Cruz-Example", "De La Cruz-Example, Alex"] {
            assert!(matched(&long, &hit(title, "", "")).is_some(), "{title}");
        }
        assert!(matched(&long, &hit("Alex De La Rosa", "", "")).is_none());
    }

    #[test]
    fn exact_contact_details_count() {
        let q = Query {
            email: "a@example.com".into(),
            phone: "+1 (512) 555-0147".into(),
            username: "alex_x".into(),
            ..Query::default()
        };
        let reason =
            |snippet: &str| matched(&q, &hit("t", snippet, "")).map(|m| m.reasons[0].clone());
        assert_eq!(
            reason("write to A@Example.com").as_deref(),
            Some("Mentions the email address")
        );
        assert_eq!(
            reason("call 512.555.0147 now").as_deref(),
            Some("Mentions the phone number")
        );
        assert_eq!(
            reason("posted by alex_x.").as_deref(),
            Some("Mentions the username")
        );
        assert_eq!(reason("ids 51255 and 50147"), None);
        assert_eq!(reason("alex_xavier"), None);
    }

    #[test]
    fn results_are_filed_by_site_and_court_stories_stay_possible() {
        let file = |title: &str, url: &str| category(&hit(title, "", url));
        assert_eq!(file("x", "https://www.linkedin.com/in/x"), "work");
        assert_eq!(file("x", "https://x.com/x"), "social");
        assert_eq!(file("x", "https://fedex.com/x"), "web");
        assert_eq!(
            file("Alex Example Obituary", "https://news.example/a"),
            "people"
        );
        assert_eq!(file("x", "https://www.spokeo.com/x"), "contact");
        assert_eq!(
            file("Alex Example arrested", "https://news.example/a"),
            "court"
        );
        let story = finding(
            &query(),
            hit(
                "Alex Example arrested",
                "Austin police",
                "https://news.example/a",
            ),
        );
        assert_eq!(story.map(|f| f.strength), Some("possible"));
    }

    #[test]
    fn queries_cover_each_thing_given() {
        let mut q = query();
        q.phone = "512-555-0147".into();
        q.email = "a@example.com".into();
        let all = queries(&q, true);
        assert!(all.contains(&("\"Alex Example\" Austin TX".to_string(), "")));
        assert!(all.iter().any(|(_, site)| *site == "linkedin.com"));
        assert!(
            all.iter()
                .any(|(t, _)| t == "\"512-555-0147\" OR \"(512) 555-0147\"")
        );
        assert!(all.iter().any(|(t, _)| t == "\"a@example.com\""));
        // Without Tavily, the name goes alone.
        let bing = queries(&q, false);
        assert!(bing.contains(&("\"Alex Example\"".to_string(), "linkedin.com")));
        assert!(
            !bing
                .iter()
                .any(|(t, _)| t.contains("Austin") || t.contains("obituary"))
        );
    }
}
