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
    check_status(res.status().as_u16())?;
    let mut bytes = vec![];
    while let Some(chunk) = res.chunk().await.map_err(|_| "Incomplete response")? {
        if bytes.len() + chunk.len() > 8_000_000 {
            return Err("Provider response too large.");
        }
        bytes.extend_from_slice(&chunk);
    }
    parse_record(provider, id, &url, &bytes)
}

fn check_status(code: u16) -> R<()> {
    match code {
        200 => (),
        404 => return Err("No record found."),
        429 => return Err("Rate limited. Retry later."),
        _ => return Err("Provider refused this request."),
    }
    Ok(())
}

fn parse_record(provider: &str, id: &str, url: &str, bytes: &[u8]) -> R<Value> {
    let data: Value = serde_json::from_slice(bytes).map_err(|_| "Unexpected response")?;
    let (name, detail, date) = if provider == "SEC" {
        let cik = data["cik"]
            .as_u64()
            .or_else(|| data["cik"].as_str()?.parse().ok());
        if cik.is_none()
            || cik != id.parse().ok()
            || data["entityType"].as_str().is_none_or(|kind| {
                kind.trim().is_empty() || kind.trim().eq_ignore_ascii_case("individual")
            })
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
    if !date.is_null() && !date.is_string() {
        return Err("Invalid source date.");
    }
    if !detail
        .as_object()
        .is_some_and(|fields| fields.values().all(|v| v.is_null() || v.is_string()))
    {
        return Err("Unexpected provider fields.");
    }
    if name.as_str().is_none_or(|s| s.trim().is_empty()) {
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

#[cfg(test)]
mod contracts {
    use super::*;
    #[test]
    fn failure_responses_do_not_become_records() {
        for status in [301, 403, 404, 429, 500, 503] {
            assert!(check_status(status).is_err());
        }
        assert!(parse_record("SEC", "123", "", b"invalid").is_err());
        assert!(
            parse_record(
                "GLEIF",
                "HWUPKR0MPOU8FGXBT394",
                "",
                br#"{"data":{"attributes":{"lei":"mismatch"}}}"#
            )
            .is_err()
        );
    }
    #[test]
    fn sec_saves_only_selected_organization_fields() {
        let mut body = json!({"name":"Synthetic Corp","entityType":"operating","cik":"0000000123","addresses":{"mailing":"do not retain"},"filings":{"recent":{"form":["10-K"],"filingDate":["2025-01-01"]}}});
        let url = endpoint("SEC", "123").unwrap();
        let parse = |v: &Value| parse_record("SEC", "123", &url, v.to_string().as_bytes());
        let record = parse(&body).unwrap();
        assert_eq!(record["date"], "2025-01-01");
        assert!(!record.to_string().contains("do not retain"));
        body["cik"] = json!(123);
        assert!(parse(&body).is_ok());
        body["cik"] = json!("124");
        assert!(parse(&body).is_err());
        body["cik"] = json!("123");
        body["entityType"] = json!("Individual");
        assert!(parse(&body).is_err());
        body["entityType"] = Value::Null;
        assert!(parse(&body).is_err());
    }
}
#[test]
#[ignore = "Requires explicit SIMPLE_ID_SEC_CONTACT and sends it to SEC EDGAR"]
fn sec_live() {
    let contact =
        std::env::var("SIMPLE_ID_SEC_CONTACT").expect("Set an authorized administrative email");
    let record = tauri::async_runtime::block_on(lookup("SEC", "320193", &contact))
        .expect("corporate SEC submission");
    assert_eq!(record["source"], "SEC");
    assert!(record["name"].is_string());
}
