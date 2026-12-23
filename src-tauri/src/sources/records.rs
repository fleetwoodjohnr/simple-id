//! Public records looked up by name: law enforcement, sanctions, courts, donations, licences.

use super::{Ctx, Done, Fail, Finding, Out, csv, joined, list, rows, text, this_year, url};
use crate::search::{Person, Query, score, words};
use serde_json::Value;
use std::collections::BTreeMap;

/// The most records one source contributes. A common name can return hundreds.
const MOST: usize = 50;

fn capped(mut findings: Vec<Finding>) -> Done {
    // Likely matches first, so the cap never drops them.
    findings.sort_by_key(|f| f.strength != "likely");
    let total = findings.len();
    findings.truncate(MOST);
    let note = if total > MOST {
        format!("Showing {MOST} of {total} records. Add a state, city or birth year to narrow it.")
    } else {
        String::new()
    };
    Done { findings, note }
}

/// The last four characters as a year, for dates written "June 3, 1970" or "19700603"'s start.
fn year(value: &str) -> Option<i32> {
    value
        .trim()
        .rsplit([' ', '/'])
        .next()?
        .parse()
        .ok()
        .filter(|y| (1880..=this_year()).contains(y))
}

pub async fn fbi(ctx: &Ctx, q: &Query) -> Out {
    let name = q.full_name();
    let data = ctx
        .json(
            "https://api.fbi.gov/wanted/v1/list",
            &[("title", &name), ("pageSize", "50")],
            &[],
        )
        .await?
        .ok_or_else(|| Fail::Failed("Unexpected response.".into()))?;
    rows(&data, "/items")?;
    Ok(capped(parse_fbi(&data, q)))
}

fn parse_fbi(data: &Value, q: &Query) -> Vec<Finding> {
    list(&data["items"])
        .iter()
        .filter_map(|item| {
            let title = text(&item["title"]);
            let births: Vec<String> = list(&item["dates_of_birth_used"])
                .iter()
                .map(text)
                .collect();
            let person = Person {
                name: title.split(" - ").next()?.to_string(),
                birth_year: births.first().and_then(|d| year(d)),
                ..Person::default()
            };
            let subjects: Vec<String> = list(&item["subjects"]).iter().map(text).collect();
            Some(
                Finding::new("watchlist", title, score(q, &person)?)
                    .url(text(&item["url"]))
                    .field("Listed under", joined(&subjects))
                    .field("Description", text(&item["description"]))
                    .field("Dates of birth used", joined(&births))
                    .field("Place of birth", text(&item["place_of_birth"]))
                    .field("Warning", text(&item["warning_message"])),
            )
        })
        .collect()
}

pub async fn bop(ctx: &Ctx, q: &Query) -> Out {
    let data = ctx
        .json(
            "https://www.bop.gov/PublicInfo/execute/inmateloc",
            &[
                ("todo", "query"),
                ("output", "json"),
                ("inmateNumType", "IRN"),
                ("nameFirst", &q.first),
                ("nameLast", &q.last),
            ],
            &[],
        )
        .await?
        .ok_or_else(|| Fail::Failed("Unexpected response.".into()))?;
    if data["Captcha"] == true {
        return Err(Fail::Failed(
            "The locator asked for a captcha. Use the BOP link instead.".into(),
        ));
    }
    rows(&data, "/InmateLocator")?;
    Ok(capped(parse_bop(&data, q)))
}

fn parse_bop(data: &Value, q: &Query) -> Vec<Finding> {
    list(&data["InmateLocator"])
        .iter()
        .filter_map(|r| {
            let name = [&r["nameFirst"], &r["nameMiddle"], &r["nameLast"]]
                .map(text)
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(" ");
            let age: Option<i32> = text(&r["age"])
                .parse()
                .ok()
                .filter(|a| (1..130).contains(a));
            let person = Person {
                name: name.clone(),
                birth_year: age.map(|a| this_year() - a),
                ..Person::default()
            };
            let release = [&r["actRelDate"], &r["projRelDate"]].map(text);
            Some(
                Finding::new("court", name, score(q, &person)?)
                    .url("https://www.bop.gov/inmateloc/")
                    .field("Record", "Federal prison custody")
                    .field("Register number", text(&r["inmateNum"]))
                    .field("Age", text(&r["age"]))
                    .field("Sex", text(&r["sex"]))
                    .field("Race", text(&r["race"]))
                    .field("Facility", text(&r["faclName"]))
                    .field("Release date", release[0].clone())
                    .field("Projected release", release[1].clone()),
            )
        })
        .collect()
}

/// The sanctions list has no header row: it starts with the first entry's number.
fn is_sdn(file: &[u8]) -> bool {
    let digits = file.iter().take_while(|b| b.is_ascii_digit()).count();
    digits > 0 && file.get(digits) == Some(&b',') && file.len() > 100_000
}

pub async fn ofac(ctx: &Ctx, q: &Query) -> Out {
    let (data, note) = ctx
        .cached(
            "ofac-sdn.csv",
            "https://sanctionslistservice.ofac.treas.gov/api/PublicationPreview/exports/SDN.CSV",
            is_sdn,
        )
        .await?;
    let mut done = capped(parse_ofac(&data, q));
    done.note = joined(&[done.note, note]);
    Ok(done)
}

fn parse_ofac(data: &str, q: &Query) -> Vec<Finding> {
    // Columns: number, name, type, programme, title, ..., remarks (12th). "-0-" means empty.
    let value = |s: &String| {
        if s.trim() == "-0-" {
            String::new()
        } else {
            s.trim().to_string()
        }
    };
    csv(data)
        .filter(|row| row.len() >= 12 && row[2].trim() == "individual")
        .filter_map(|row| {
            let remarks = value(&row[11]);
            let birth = remarks
                .split_once("DOB ")
                .and_then(|(_, rest)| year(rest.split([';', '.']).next()?));
            let person = Person {
                name: row[1].clone(),
                birth_year: birth,
                ..Person::default()
            };
            Some(
                Finding::new("watchlist", row[1].trim(), score(q, &person)?)
                    .url("https://sanctionssearch.ofac.treas.gov/")
                    .field("List", "Specially Designated Nationals")
                    .field("Programme", value(&row[3]))
                    .field("Title", value(&row[4]))
                    .field("Remarks", remarks),
            )
        })
        .collect()
}

pub async fn leie(ctx: &Ctx, q: &Query) -> Out {
    let (data, note) = ctx
        .cached(
            "hhs-leie.csv",
            "https://oig.hhs.gov/exclusions/downloadables/UPDATED.csv",
            |file| file.starts_with(b"LASTNAME,"),
        )
        .await?;
    let mut done = capped(parse_leie(&data, q));
    done.note = joined(&[done.note, note]);
    Ok(done)
}

/// "19700603" as "1970-06-03".
fn dashed(date: &str) -> String {
    match (date.len(), date.get(..4), date.get(4..6), date.get(6..)) {
        (8, Some(y), Some(m), Some(d)) if date != "00000000" => format!("{y}-{m}-{d}"),
        _ => String::new(),
    }
}

fn parse_leie(data: &str, q: &Query) -> Vec<Finding> {
    let last = words(&q.last);
    csv(data)
        .filter(|row| row.len() >= 15 && words(&row[0]) == last)
        .filter_map(|row| {
            let name = [&row[1], &row[2], &row[0]]
                .into_iter()
                .filter(|s| !s.is_empty())
                .cloned()
                .collect::<Vec<_>>()
                .join(" ");
            let person = Person {
                name: name.clone(),
                city: row[10].clone(),
                state: row[11].clone(),
                birth_year: row[8]
                    .get(..4)
                    .and_then(|y| y.parse().ok())
                    .filter(|y| *y > 1880),
            };
            let mut finding = Finding::new("work", name, score(q, &person)?)
                .url("https://exclusions.oig.hhs.gov/")
                .field("Record", "Excluded from federal health programmes")
                .field("Date of birth", dashed(&row[8]))
                .field("Field", row[4].clone())
                .field("Specialty", row[5].clone())
                .field("Exclusion authority", row[13].clone())
                .field("Excluded on", dashed(&row[14]));
            finding.address = joined(&[
                row[9].clone(),
                row[10].clone(),
                row[11].clone(),
                row[12].clone(),
            ]);
            Some(finding)
        })
        .collect()
}

pub async fn courtlistener(ctx: &Ctx, q: &Query) -> Out {
    if ctx.keys.courtlistener.is_empty() {
        return Err(Fail::Skipped(
            "Add a free CourtListener token in Settings.".into(),
        ));
    }
    let phrase = format!("\"{}\"", q.full_name());
    let auth = [("Authorization", format!("Token {}", ctx.keys.courtlistener))];
    let mut findings = vec![];
    let mut elsewhere = 0;
    for kind in ["r", "o"] {
        let data = ctx
            .json(
                "https://www.courtlistener.com/api/rest/v4/search/",
                &[("q", &phrase), ("type", kind)],
                &auth,
            )
            .await?
            .ok_or_else(|| Fail::Failed("Unexpected response.".into()))?;
        rows(&data, "/results")?;
        let (found, other) = parse_court(&data, q);
        findings.extend(found);
        elsewhere += other;
    }
    let mut done = capped(findings);
    if elsewhere > 0 {
        done.note = joined(&[
            done.note,
            format!(
                "{elsewhere} more results mention the words without naming this person as a party."
            ),
        ]);
    }
    Ok(done)
}

/// Cases naming the person as a party or in the caption, and how many results did not.
fn parse_court(data: &Value, q: &Query) -> (Vec<Finding>, usize) {
    let mut other = 0;
    let found = list(&data["results"])
        .iter()
        .filter_map(|r| {
            let caption = text(&r["caseName"]);
            let party = list(&r["party"]).iter().find_map(|p| {
                score(
                    q,
                    &Person {
                        name: text(p),
                        ..Person::default()
                    },
                )
            });
            let matched = party.or_else(|| {
                let (name, title) = (words(&q.full_name()), words(&caption));
                (!name.is_empty() && title.windows(name.len()).any(|w| w == name))
                    .then(|| super::exact("possible", "Name appears in the case caption"))
            });
            let Some(mut matched) = matched else {
                other += 1;
                return None;
            };
            matched.strength = "possible";
            let path = [&r["docket_absolute_url"], &r["absolute_url"]]
                .map(text)
                .into_iter()
                .find(|p| p.starts_with('/'));
            let docket = text(&r["docketNumber"]);
            Some(
                Finding::new("court", caption, matched)
                    .url(
                        path.map(|p| format!("https://www.courtlistener.com{p}"))
                            .unwrap_or_default(),
                    )
                    .field(
                        "Type",
                        if docket.contains("-cr-") {
                            "Criminal docket"
                        } else {
                            ""
                        },
                    )
                    .field("Court", text(&r["court"]))
                    .field("Docket", docket)
                    .field("Filed", text(&r["dateFiled"])),
            )
        })
        .collect();
    (found, other)
}

pub async fn fec(ctx: &Ctx, q: &Query) -> Out {
    let name = q.full_name();
    let key = if ctx.keys.fec.is_empty() {
        "DEMO_KEY"
    } else {
        &ctx.keys.fec
    };
    let mut params = vec![
        ("contributor_name", name.as_str()),
        ("sort", "-contribution_receipt_date"),
        ("per_page", "100"),
    ];
    if !q.state.is_empty() {
        params.push(("contributor_state", &q.state));
    }
    let auth = [("X-Api-Key", key.to_string())];
    let data = ctx
        .json(
            "https://api.open.fec.gov/v1/schedules/schedule_a/",
            &params,
            &auth,
        )
        .await?
        .ok_or_else(|| Fail::Failed("Unexpected response.".into()))?;
    rows(&data, "/results")?;
    Ok(capped(parse_fec(&data, q)))
}

/// One finding per distinct donor (name, place and job), not per cheque.
fn parse_fec(data: &Value, q: &Query) -> Vec<Finding> {
    let mut donors: BTreeMap<[String; 6], Vec<(String, f64, String)>> = BTreeMap::new();
    for r in list(&data["results"]) {
        let donor = ["name", "city", "state", "zip", "employer", "occupation"]
            .map(|k| text(&r[format!("contributor_{k}")]));
        donors.entry(donor).or_default().push((
            text(&r["contribution_receipt_date"])
                .chars()
                .take(10)
                .collect(),
            r["contribution_receipt_amount"].as_f64().unwrap_or(0.0),
            text(&r["committee"]["name"]),
        ));
    }
    donors
        .into_iter()
        .filter_map(
            |([name, city, state, zip, employer, occupation], mut gifts)| {
                let person = Person {
                    name: name.clone(),
                    city: city.clone(),
                    state: state.clone(),
                    birth_year: None,
                };
                let matched = score(q, &person)?;
                gifts.sort_by(|a, b| b.0.cmp(&a.0));
                let mut committees: Vec<String> = gifts.iter().map(|g| g.2.clone()).collect();
                committees.sort();
                committees.dedup();
                committees.truncate(8);
                let total: f64 = gifts.iter().map(|g| g.1).sum();
                let mut finding = Finding::new("donations", name, matched)
                    .url(
                        url(
                            "https://www.fec.gov/data/receipts/individual-contributions/",
                            &[
                                ("contributor_name", &q.full_name()),
                                ("contributor_zip", &zip),
                            ],
                        )
                        .map(String::from)
                        .unwrap_or_default(),
                    )
                    .field("Employer", employer)
                    .field("Occupation", occupation)
                    .field(
                        "Contributions",
                        format!("{} totalling ${total:.0}", gifts.len()),
                    )
                    .field(
                        "Most recent",
                        gifts.first().map(|g| g.0.clone()).unwrap_or_default(),
                    )
                    .field("Recipients", joined(&committees));
                finding.address = joined(&[city, state, zip.chars().take(5).collect()]);
                Some(finding)
            },
        )
        .collect()
}

pub async fn npi(ctx: &Ctx, q: &Query) -> Out {
    let mut params = vec![
        ("version", "2.1"),
        ("enumeration_type", "NPI-1"),
        ("first_name", q.first.as_str()),
        ("last_name", q.last.as_str()),
        ("limit", "100"),
    ];
    if !q.state.is_empty() {
        params.push(("state", &q.state));
    }
    let data = ctx
        .json("https://npiregistry.cms.hhs.gov/api/", &params, &[])
        .await?
        .ok_or_else(|| Fail::Failed("Unexpected response.".into()))?;
    rows(&data, "/results")?;
    Ok(capped(parse_npi(&data, q)))
}

fn parse_npi(data: &Value, q: &Query) -> Vec<Finding> {
    list(&data["results"])
        .iter()
        .filter_map(|r| {
            let basic = &r["basic"];
            let name = ["first_name", "middle_name", "last_name"]
                .map(|k| text(&basic[k]))
                .into_iter()
                .filter(|s| !s.is_empty() && s != "--")
                .collect::<Vec<_>>()
                .join(" ");
            let addresses = list(&r["addresses"]);
            let place = addresses
                .iter()
                .find(|a| a["address_purpose"] == "LOCATION")
                .or_else(|| addresses.first());
            let get = |key: &str| place.map(|p| text(&p[key])).unwrap_or_default();
            let person = Person {
                name: name.clone(),
                city: get("city"),
                state: get("state"),
                birth_year: None,
            };
            let jobs: Vec<String> = list(&r["taxonomies"])
                .iter()
                .map(|t| {
                    let (desc, state, license) =
                        (text(&t["desc"]), text(&t["state"]), text(&t["license"]));
                    if license.is_empty() {
                        desc
                    } else {
                        format!("{desc} ({state} {license})")
                    }
                })
                .collect();
            let number = text(&r["number"]);
            let mut finding = Finding::new("work", name, score(q, &person)?)
                .url(format!(
                    "https://npiregistry.cms.hhs.gov/provider-view/{number}"
                ))
                .field("Record", "Healthcare provider")
                .field("Credential", text(&basic["credential"]))
                .field("Licences", joined(&jobs))
                .field("Practice phone", get("telephone_number"))
                .field("NPI", number);
            finding.address = joined(&[
                get("address_1"),
                get("city"),
                get("state"),
                get("postal_code").chars().take(5).collect(),
            ]);
            Some(finding)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn q() -> Query {
        Query {
            first: "Alex".into(),
            last: "Example".into(),
            city: "Austin".into(),
            state: "TX".into(),
            ..Query::default()
        }
    }

    fn get<'a>(f: &'a Finding, key: &str) -> &'a str {
        f.fields
            .iter()
            .find(|(k, _)| k == key)
            .map_or("", |(_, v)| v)
    }

    #[test]
    fn wanted_and_inmate_records() {
        let data = json!({"items":[
            {"title":"ALEX EXAMPLE - SPRINGFIELD","url":"https://www.fbi.gov/wanted/x","subjects":["Fraud"],"dates_of_birth_used":["June 3, 1970"]},
            {"title":"SOMEONE ELSE"}]});
        let found = parse_fbi(&data, &q());
        assert_eq!(found.len(), 1);
        assert_eq!(
            (
                found[0].category,
                found[0].strength,
                get(&found[0], "Listed under")
            ),
            ("watchlist", "possible", "Fraud")
        );
        let mut born = q();
        born.birth_year = Some(1970);
        assert_eq!(parse_fbi(&data, &born)[0].strength, "likely");

        let data = json!({"InmateLocator":[{"nameFirst":"ALEX","nameMiddle":"Q","nameLast":"EXAMPLE","age":"40","inmateNum":"00000-000"}]});
        let found = parse_bop(&data, &q());
        assert_eq!(
            (found[0].title.as_str(), get(&found[0], "Register number")),
            ("ALEX Q EXAMPLE", "00000-000")
        );
    }

    #[test]
    fn an_error_page_is_not_the_sanctions_list() {
        let list = format!("36,\"X\"{}", " ".repeat(100_000));
        assert!(is_sdn(list.as_bytes()));
        assert!(!is_sdn(b"<html>Service unavailable</html>"));
        assert!(!is_sdn(b"503, try later"));
    }

    #[test]
    fn downloaded_lists() {
        let ofac = "1,\"EXAMPLE, Alex\",\"individual\",\"PROG\",-0- ,-0- ,-0- ,-0- ,-0- ,-0- ,-0- ,\"DOB 10 Dec 1948; POB x.\"\n2,\"EXAMPLE, Alex\",\"vessel\",-0- ,-0- ,-0- ,-0- ,-0- ,-0- ,-0- ,-0- ,-0- \n";
        let found = parse_ofac(ofac, &q());
        assert_eq!(found.len(), 1);
        assert_eq!(get(&found[0], "Title"), "");
        let mut born = q();
        born.birth_year = Some(1948);
        assert_eq!(parse_ofac(ofac, &born)[0].strength, "likely");

        let leie = "LASTNAME,FIRSTNAME,MIDNAME,BUSNAME,GENERAL,SPECIALTY,UPIN,NPI,DOB,ADDRESS,CITY,STATE,ZIP,EXCLTYPE,EXCLDATE\nEXAMPLE,ALEX,Q,,NURSE,RN,,0,19700603,1 TEST ST,AUSTIN,TX,73301,1128a1,20200101\n";
        let found = parse_leie(leie, &q());
        assert_eq!(
            (found[0].strength, found[0].address.as_str()),
            ("likely", "1 TEST ST, AUSTIN, TX, 73301")
        );
        assert_eq!(get(&found[0], "Date of birth"), "1970-06-03");
    }

    #[test]
    fn court_results_need_the_name_as_party_or_caption() {
        let data = json!({"results":[
            {"caseName":"United States v. Alex Example","docketNumber":"1:20-cr-00001","docket_absolute_url":"/docket/1/x/"},
            {"caseName":"Acme v. Roe","party":["Alex Example","Acme"]},
            {"caseName":"Acme v. Roe","party":["Acme"]}]});
        let (found, other) = parse_court(&data, &q());
        assert_eq!((found.len(), other), (2, 1));
        assert_eq!(get(&found[0], "Type"), "Criminal docket");
        assert_eq!(found[0].url, "https://www.courtlistener.com/docket/1/x/");
        assert!(found.iter().all(|f| f.strength == "possible"));
    }

    #[test]
    fn donations_group_by_donor_and_licences_keep_the_practice_address() {
        let gift = |date: &str, amount: u32| json!({"contributor_name":"EXAMPLE, ALEX","contributor_city":"AUSTIN","contributor_state":"TX","contributor_zip":"733011234","contributor_employer":"ACME","contribution_receipt_date":date,"contribution_receipt_amount":amount,"committee":{"name":"Committee"}});
        let found = parse_fec(
            &json!({"results":[gift("2026-01-01", 10), gift("2026-02-01", 15)]}),
            &q(),
        );
        assert_eq!(found.len(), 1);
        assert_eq!(
            (
                get(&found[0], "Contributions"),
                get(&found[0], "Most recent")
            ),
            ("2 totalling $25", "2026-02-01")
        );
        assert_eq!(found[0].address, "AUSTIN, TX, 73301");

        let data = json!({"results":[{"number":1234567890u64,"basic":{"first_name":"ALEX","last_name":"EXAMPLE"},
            "addresses":[{"address_purpose":"MAILING","city":"ELSEWHERE"},{"address_purpose":"LOCATION","address_1":"1 TEST ST","city":"AUSTIN","state":"TX","postal_code":"733011234","telephone_number":"512-555-0100"}],
            "taxonomies":[{"desc":"Nurse","state":"TX","license":"A1"}]}]});
        let found = parse_npi(&data, &q());
        assert_eq!(
            (found[0].address.as_str(), get(&found[0], "Licences")),
            ("1 TEST ST, AUSTIN, TX, 73301", "Nurse (TX A1)")
        );
    }
}
