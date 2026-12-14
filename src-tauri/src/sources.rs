use crate::store::{R, now};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::sync::Mutex;
use std::time::{Duration, Instant};
static LAST: Mutex<Option<Instant>> = Mutex::new(None);
const INVALID: &str = "Enter a 1–10 digit organization CIK or a 20 character LEI.";
pub fn endpoint(provider: &str, id: &str) -> R<String> {
    match provider {
        "SEC" if !id.is_empty() && id.len() <= 10 && id.bytes().all(|x| x.is_ascii_digit()) => Ok(
            format!("https://data.sec.gov/submissions/CIK{id:0>10}.json"),
        ),
        "GLEIF"
            if id.len() == 20
                && id
                    .bytes()
                    .all(|x| x.is_ascii_uppercase() || x.is_ascii_digit()) =>
        {
            Ok(format!("https://api.gleif.org/api/v1/lei-records/{id}"))
        }
        _ => Err(INVALID),
    }
}
pub async fn lookup(provider: &str, id: &str, contact: &str) -> R<Value> {
    let url = endpoint(provider, id)?;
    let agent = if provider == "SEC" {
        if contact.len() > 128 || !contact.contains('@') || contact.contains(char::is_whitespace) {
            return Err("SEC requires an administrative contact email.");
        }
        format!("Simple-ID/0.1 {contact}")
    } else {
        "Simple-ID/0.1".into()
    };
    {
        let mut last = LAST.lock().map_err(|_| "Unavailable")?;
        if last.is_some_and(|t| t.elapsed() < Duration::from_secs(1)) {
            return Err("Wait a second before retrying.");
        }
        *last = Some(Instant::now());
    }
    let client = reqwest::Client::builder()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(20))
        .user_agent(agent)
        .build()
        .map_err(|_| "Invalid provider configuration")?;
    let mut res = client
        .get(&url)
        .send()
        .await
        .map_err(|_| "Provider unavailable. Saved records remain available.")?;
    match res.status().as_u16() {
        200 => (),
        404 => return Err("No record found."),
        429 => return Err("Rate limited. Retry later."),
        _ => return Err("Provider refused this request."),
    }
    let mut bytes = vec![];
    while let Some(chunk) = res.chunk().await.map_err(|_| "Incomplete response")? {
        if bytes.len() + chunk.len() > 8_000_000 {
            return Err("Provider response too large.");
        }
        bytes.extend_from_slice(&chunk)
    }
    let data: Value = serde_json::from_slice(&bytes).map_err(|_| "Unexpected response")?;
    let (name, detail, date) = if provider == "SEC" {
        if data["cik"].as_str().and_then(|s| s.parse::<u64>().ok()) != id.parse().ok()
            || data["entityType"] == "individual"
        {
            return Err("No matching organization record.");
        }
        let filing = &data["filings"]["recent"];
        (
            &data["name"],
            json!({"industry":data["sicDescription"],"incorporation":data["stateOfIncorporation"],"latestForm":filing["form"][0],"accession":filing["accessionNumber"][0]}),
            &filing["filingDate"][0],
        )
    } else {
        let a = &data["data"]["attributes"];
        if a["lei"] != id {
            return Err("LEI mismatch.");
        }
        let e = &a["entity"];
        (
            &e["legalName"]["name"],
            json!({"jurisdiction":e["jurisdiction"],"status":e["status"],"registration":a["registration"]["status"]}),
            &a["registration"]["lastUpdateDate"],
        )
    };
    if name.as_str().is_none() {
        return Err("No organization name provided.");
    }
    Ok(
        json!({"name":name,"source":provider,"url":url,"identifier":id,"date":date,"text":detail.to_string(),"sha256":hex::encode(Sha256::digest(bytes)),"retrieved":now()}),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scoped_requests() {
        assert!(
            endpoint("SEC", "123")
                .unwrap()
                .ends_with("CIK0000000123.json")
        );
        for id in [
            "",
            "../",
            "a@b.org",
            "123?target=1",
            "https://example.invalid",
        ] {
            assert!(endpoint("SEC", id).is_err());
            assert!(endpoint("GLEIF", id).is_err());
        }
    }
}

#[test]
#[ignore = "Contacts the public GLEIF service with a corporate LEI"]
fn gleif_live() {
    let record = tauri::async_runtime::block_on(lookup("GLEIF", "HWUPKR0MPOU8FGXBT394", ""))
        .expect("public organization");
    assert_eq!(record["source"], "GLEIF");
    assert!(record["name"].as_str().is_some_and(|n| !n.is_empty()));
}
