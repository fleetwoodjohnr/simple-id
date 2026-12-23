//! Licence, business and booking records that states publish as open data (all on Socrata, which
//! answers without a key). A dataset that fails is named in the note; the rest still count.

use super::{Ctx, Done, Fail, Finding, Out, joined, list, text, url};
use crate::search::{Person, Query, score};
use serde_json::Value;

enum Name {
    /// First, middle and last name columns.
    Parts(&'static str, &'static str, &'static str),
    /// One column written "First [Middle] Last".
    Whole(&'static str),
    /// One column written "Last, First [Middle]".
    Reversed(&'static str),
}

struct Set {
    label: &'static str,
    host: &'static str,
    id: &'static str,
    category: &'static str,
    name: Name,
    /// City and state columns; empty when the dataset has none.
    city: &'static str,
    state: &'static str,
    born: &'static str,
    street: &'static [&'static str],
    /// Columns shown, with their labels.
    show: &'static [(&'static str, &'static str)],
}

const fn set(
    label: &'static str,
    host: &'static str,
    id: &'static str,
    category: &'static str,
    name: Name,
) -> Set {
    Set {
        label,
        host,
        id,
        category,
        name,
        city: "city",
        state: "state",
        born: "",
        street: &[],
        show: &[],
    }
}

const SETS: &[Set] = &[
    Set {
        show: &[
            ("Licence", "licensetype"),
            ("Number", "licensenumber"),
            ("Status", "licensestatusdescription"),
            ("First issued", "licensefirstissuedate"),
        ],
        ..set(
            "Colorado professional licence",
            "data.colorado.gov",
            "7s5z-vewr",
            "work",
            Name::Parts("firstname", "middlename", "lastname"),
        )
    },
    Set {
        show: &[
            ("Licence", "licensetype"),
            ("Company", "entityname"),
            ("Status", "licensestatus"),
            ("Discipline", "programaction"),
        ],
        ..set(
            "Colorado real estate licence",
            "data.colorado.gov",
            "4zse-6bnw",
            "work",
            Name::Parts("firstname", "middlename", "lastname"),
        )
    },
    Set {
        city: "agentprincipalcity",
        state: "agentprincipalstate",
        street: &["agentprincipaladdress1"],
        show: &[
            ("Agent for", "entityname"),
            ("Business status", "entitystatus"),
        ],
        ..set(
            "Colorado business agent",
            "data.colorado.gov",
            "4ykn-tg5h",
            "work",
            Name::Parts("agentfirstname", "agentmiddlename", "agentlastname"),
        )
    },
    Set {
        city: "residence_city",
        state: "residence_state",
        street: &["residence_street_address_1"],
        show: &[
            ("Phone", "agent_phone"),
            ("Email", "email"),
            ("Business address", "business_address"),
            ("Mailing address", "mailing_address"),
        ],
        ..set(
            "Connecticut business agent",
            "data.ct.gov",
            "qh2m-n44y",
            "work",
            Name::Parts("firstname", "middlename", "lastname"),
        )
    },
    Set {
        street: &["address"],
        show: &[
            ("Credential", "credential"),
            ("Status", "status"),
            ("Company", "businessname"),
        ],
        ..set(
            "Connecticut credential",
            "data.ct.gov",
            "ngch-56tr",
            "work",
            Name::Whole("name"),
        )
    },
    Set {
        street: &["address"],
        show: &[
            ("Business", "business_name"),
            ("Role", "associated_name_type"),
            ("Registered", "registry_date"),
        ],
        ..set(
            "Oregon business record",
            "data.oregon.gov",
            "tckn-sxa6",
            "work",
            Name::Parts("first_name", "middle_name", "last_name"),
        )
    },
    Set {
        city: "",
        state: "",
        born: "birthyear",
        show: &[
            ("Credential", "credentialtype"),
            ("Status", "status"),
            ("Birth year", "birthyear"),
            ("Action taken", "actiontaken"),
        ],
        ..set(
            "Washington health credential",
            "data.wa.gov",
            "qxh8-f4bd",
            "work",
            Name::Parts("firstname", "middlename", "lastname"),
        )
    },
    Set {
        show: &[
            ("Licence", "license_type"),
            ("Profession", "profession_id"),
            ("Status", "license_status"),
            ("Disciplinary action", "disciplinary_action"),
        ],
        ..set(
            "Delaware professional licence",
            "data.delaware.gov",
            "pjnv-eaih",
            "work",
            Name::Parts("first_name", "", "last_name"),
        )
    },
    Set {
        city: "chairman_city",
        state: "chairman_state",
        show: &[
            ("Chief executive of", "current_entity_name"),
            ("County", "county"),
        ],
        ..set(
            "New York corporation chief executive",
            "data.ny.gov",
            "n9v6-gdp6",
            "work",
            Name::Whole("chairman_name"),
        )
    },
    Set {
        city: "registered_agent_city",
        state: "registered_agent_state",
        street: &["registered_agent_address_1"],
        show: &[("Agent for", "current_entity_name"), ("County", "county")],
        ..set(
            "New York registered agent",
            "data.ny.gov",
            "n9v6-gdp6",
            "work",
            Name::Whole("registered_agent_name"),
        )
    },
    Set {
        city: "",
        state: "",
        born: "yearofbirth",
        show: &[
            ("Licence", "licensetype"),
            ("Birth year", "yearofbirth"),
            ("Action", "webaction"),
            ("Effective", "effectivedate"),
        ],
        ..set(
            "New York medical conduct action",
            "health.data.ny.gov",
            "ebmi-8ctw",
            "court",
            Name::Parts("first_name", "middle_name", "last_name"),
        )
    },
    Set {
        city: "",
        state: "",
        show: &[
            ("Licence", "license_type"),
            ("Number", "license_number"),
            ("County", "business_county"),
            ("Business", "business_name"),
            ("Expires", "license_expiration_date_mmddccyy"),
        ],
        ..set(
            "Texas occupational licence",
            "data.texas.gov",
            "7358-krk7",
            "work",
            Name::Reversed("owner_name"),
        )
    },
    Set {
        show: &[
            ("Licence", "license_type"),
            ("Qualification", "qualification"),
            ("Issued", "license_issue_date"),
        ],
        ..set(
            "Texas insurance licence",
            "data.texas.gov",
            "kxv3-diwf",
            "work",
            Name::Whole("name"),
        )
    },
    Set {
        show: &[
            ("Licence", "description"),
            ("Status", "license_status"),
            ("Business", "business_name"),
            ("Disciplined", "ever_disciplined"),
        ],
        ..set(
            "Illinois professional licence",
            "data.illinois.gov",
            "pzzh-kp68",
            "work",
            Name::Parts("first_name", "middle", "last_name"),
        )
    },
    Set {
        city: "",
        state: "",
        show: &[
            ("Booked", "booking_date_time"),
            ("Released", "release_date_time"),
            ("Charge", "charge"),
            ("Case", "court_case_cause_number"),
        ],
        ..set(
            "King County (Washington) jail booking",
            "data.kingcounty.gov",
            "j56h-zgnm",
            "court",
            Name::Parts("first_name", "middle_name", "last_name"),
        )
    },
];

/// The SoQL condition. Names are letters, spaces, hyphens, periods and apostrophes (checked by
/// `Query`), so doubling the apostrophe is all the quoting needed.
fn condition(set: &Set, q: &Query) -> String {
    let clean = |s: &str| s.to_uppercase().replace('’', "'").replace('\'', "''");
    let (first, last) = (clean(&q.first), clean(&q.last));
    let mut out = match set.name {
        Name::Parts(f, _, l) => format!("upper({f})='{first}' AND upper({l})='{last}'"),
        Name::Whole(column) => format!("upper({column}) like '{first} %{last}%'"),
        Name::Reversed(column) => format!("upper({column}) like '{last}, {first}%'"),
    };
    if !q.state.is_empty() && !set.state.is_empty() {
        out.push_str(&format!(" AND upper({})='{}'", set.state, q.state));
    }
    out
}

/// A date without its midnight.
fn value(row: &Value, column: &str) -> String {
    let text = text(&row[column]);
    text.strip_suffix("T00:00:00.000")
        .map_or_else(|| text.clone(), String::from)
}

fn parse(set: &Set, data: &Value, q: &Query) -> Vec<Finding> {
    list(data)
        .iter()
        .filter_map(|row| {
            let name = match set.name {
                Name::Parts(f, m, l) => [f, m, l]
                    .iter()
                    .map(|c| value(row, c))
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(" "),
                Name::Whole(column) | Name::Reversed(column) => value(row, column),
            };
            let (city, state) = (value(row, set.city), value(row, set.state));
            let person = Person {
                name: name.clone(),
                city: city.clone(),
                state: state.clone(),
                birth_year: value(row, set.born).parse().ok(),
            };
            let matched = score(q, &person)?;
            let mut address: Vec<String> = set.street.iter().map(|c| value(row, c)).collect();
            address.extend([city, state]);
            let link = ["linktoverifylicense", "verifylicense", "business_details"]
                .iter()
                .find_map(|c| {
                    let cell = &row[*c];
                    let link = text(if cell.is_object() { &cell["url"] } else { cell });
                    link.starts_with("https://").then_some(link)
                })
                .unwrap_or_else(|| format!("https://{}/d/{}", set.host, set.id));
            let mut finding = Finding::new(set.category, name, matched)
                .url(link)
                .field("Record", set.label);
            finding.address = joined(&address);
            Some(set.show.iter().fold(finding, |f, (label, column)| {
                f.field(label, value(row, column))
            }))
        })
        .collect()
}

pub async fn search(ctx: &Ctx, q: &Query) -> Out {
    let asked: Vec<_> = SETS
        .iter()
        .map(|set| async move {
            let base = format!("https://{}/resource/{}.json", set.host, set.id);
            let address = url(&base, &[("$limit", "25"), ("$where", &condition(set, q))])?;
            let data: Value = ctx
                .get(address, &[], 2_000_000)
                .await?
                .and_then(|b| serde_json::from_slice(&b).ok())
                .filter(Value::is_array)
                .ok_or_else(|| Fail::Failed("Unexpected response.".into()))?;
            Ok::<_, Fail>(parse(set, &data, q))
        })
        .collect();
    let answers = futures_util::future::join_all(asked).await;
    let mut findings = vec![];
    let mut failed = vec![];
    let mut full = false;
    for (set, answer) in SETS.iter().zip(answers) {
        match answer {
            Ok(found) => {
                full |= found.len() == 25;
                findings.extend(found);
            }
            Err(_) => failed.push(set.label.to_string()),
        }
    }
    if failed.len() == SETS.len() {
        return Err(Fail::Failed("No state data site could be reached.".into()));
    }
    let mut note = vec![];
    if !failed.is_empty() {
        note.push(format!("Not searched: {}.", joined(&failed)));
    }
    if full {
        note.push("Some lists stop at 25 records; add a state to narrow them.".into());
    }
    Ok(Done {
        findings,
        note: note.join(" "),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn query() -> Query {
        Query {
            first: "Alex".into(),
            last: "O'Example".into(),
            ..Query::default()
        }
    }

    fn named(label: &str) -> &'static Set {
        SETS.iter()
            .find(|s| s.label.starts_with(label))
            .expect("set")
    }

    #[test]
    fn apostrophes_are_quoted_and_a_state_narrows() {
        let mut q = query();
        assert_eq!(
            condition(named("Colorado professional"), &q),
            "upper(firstname)='ALEX' AND upper(lastname)='O''EXAMPLE'"
        );
        q.state = "CO".into();
        assert_eq!(
            condition(named("Texas insurance"), &q),
            "upper(name) like 'ALEX %O''EXAMPLE%' AND upper(state)='CO'"
        );
        assert_eq!(
            condition(named("Texas occupational"), &q),
            "upper(owner_name) like 'O''EXAMPLE, ALEX%'"
        );
    }

    #[test]
    fn rows_become_findings_only_for_the_same_name() {
        let data = json!([
            {"name": "ALEX Q O'EXAMPLE", "city": "Austin", "state": "TX", "license_type": "General Lines Agent", "license_issue_date": "2022-11-15T00:00:00.000"},
            {"name": "ALEXIS O'EXAMPLESON", "city": "Austin", "state": "TX"},
        ]);
        let found = parse(named("Texas insurance"), &data, &query());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].address, "Austin, TX");
        assert_eq!(found[0].strength, "possible");
        assert!(
            found[0]
                .fields
                .contains(&("Issued".into(), "2022-11-15".into()))
        );
        assert_eq!(found[0].url, "https://data.texas.gov/d/kxv3-diwf");
        let linked = json!([{"firstname": "Alex", "lastname": "O'Example", "linktoverifylicense": {"url": "https://example.com/verify"}}]);
        assert_eq!(
            parse(named("Colorado professional"), &linked, &query())[0].url,
            "https://example.com/verify"
        );
    }
}
