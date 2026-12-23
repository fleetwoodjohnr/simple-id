//! EnformionGO person search, with the person's own account. Its API terms forbid storing the
//! results or merging them with other data, so they are filed under `enformion`, which the window
//! shows on its own tab and never saves or exports.

use super::{Ctx, Done, Fail, Finding, Out, joined, list, text};
use crate::search::{Match, Person, Query, score};
use serde_json::{Map, Value, json};

/// Matches asked for at once. Each may be billed.
const MOST: usize = 5;

fn request(q: &Query) -> Value {
    let mut body = json!({"Page": 1, "ResultsPerPage": MOST});
    let place = joined(&[q.city.clone(), q.state.clone()]);
    for (key, value) in [
        ("FirstName", &q.first),
        ("MiddleName", &q.middle),
        ("LastName", &q.last),
        ("Email", &q.email),
    ] {
        if !value.is_empty() {
            body[key] = json!(value);
        }
    }
    let digits: String = q.phone.chars().filter(char::is_ascii_digit).collect();
    let digits = &digits[digits.len().saturating_sub(10)..];
    if digits.len() == 10 {
        body["Phone"] = json!(format!(
            "{}-{}-{}",
            &digits[..3],
            &digits[3..6],
            &digits[6..]
        ));
    }
    if !place.is_empty() {
        body["Addresses"] = json!([{"AddressLine2": place}]);
    }
    body
}

/// The documentation writes `Name`; the service may write `name`. Lower every key.
fn lowered(value: Value) -> Value {
    match value {
        Value::Object(map) => Value::Object(
            map.into_iter()
                .map(|(k, v)| (k.to_lowercase(), lowered(v)))
                .collect::<Map<_, _>>(),
        ),
        Value::Array(items) => Value::Array(items.into_iter().map(lowered).collect()),
        other => other,
    }
}

fn full_name(value: &Value) -> String {
    ["firstname", "middlename", "lastname"]
        .iter()
        .map(|k| text(&value[*k]))
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn each(person: &Value, list_key: &str, value_key: &str) -> Vec<String> {
    let mut out: Vec<String> = list(&person[list_key])
        .iter()
        .map(|v| text(&v[value_key]))
        .filter(|s| !s.is_empty())
        .collect();
    out.dedup();
    out
}

fn address(value: &Value) -> String {
    let full = text(&value["fulladdress"]);
    if full.is_empty() {
        joined(&[
            text(&value["city"]),
            text(&value["state"]),
            text(&value["zip"]),
        ])
    } else {
        full
    }
}

fn born(person: &Value) -> Option<i32> {
    let dob = text(&person["dob"]);
    dob.rsplit('/')
        .next()
        .and_then(|year| year.parse().ok())
        .filter(|y| *y > 1900)
}

fn parse(data: Value, q: &Query) -> Result<Vec<Finding>, Fail> {
    let data = lowered(data);
    let people: Vec<&Value> = match (&data["persons"], &data["people"]) {
        (Value::Array(found), _) | (_, Value::Array(found)) => found.iter().collect(),
        _ if data["name"].is_object() => vec![&data],
        _ => {
            // Field names only, so the shape can be reported without anyone's details.
            let keys = data
                .as_object()
                .map(|o| o.keys().cloned().collect::<Vec<_>>())
                .unwrap_or_default();
            return Err(Fail::Failed(format!(
                "Unexpected response (fields: {}).",
                joined(&keys)
            )));
        }
    };
    let mut findings = vec![];
    for (index, person) in people.into_iter().take(MOST).enumerate() {
        let mut name = full_name(&person["name"]);
        if name.is_empty() {
            name = text(&person["fullname"]);
        }
        if name.is_empty() {
            continue;
        }
        let addresses: Vec<String> = list(&person["addresses"])
            .iter()
            .map(address)
            .filter(|a| !a.is_empty())
            .collect();
        let first = list(&person["addresses"]).first().unwrap_or(&Value::Null);
        let candidate = Person {
            name: name.clone(),
            city: text(&first["city"]),
            state: text(&first["state"]),
            birth_year: born(person),
        };
        // Found by email or phone, the name need not be the one typed.
        let matched = score(q, &candidate).unwrap_or(Match {
            strength: "possible",
            reasons: vec!["EnformionGO's match for what you entered".into()],
        });
        let group = format!("enformion-{index}");
        let mut card = Finding::new("enformion", name.clone(), matched)
            .field("Age", text(&person["age"]))
            .field("Born", text(&person["dob"]))
            .field("Addresses", addresses.join("\n"))
            .field(
                "Phones",
                each(person, "phonenumbers", "phonenumber").join("\n"),
            )
            .field(
                "Emails",
                each(person, "emailaddresses", "emailaddress").join("\n"),
            );
        card.group = group.clone();
        findings.push(card);
        for (key, relation) in [
            ("relativessummary", "Relative"),
            ("associatessummary", "Associate"),
        ] {
            for other in list(&person[key]) {
                let other_name = full_name(other);
                if other_name.is_empty() {
                    continue;
                }
                let mut finding = Finding::new(
                    "enformion",
                    other_name,
                    Match {
                        strength: "possible",
                        reasons: vec![format!("Listed with {name}")],
                    },
                )
                .field("Born", text(&other["dob"]));
                finding.relation = relation.into();
                finding.group = group.clone();
                findings.push(finding);
            }
        }
    }
    Ok(findings)
}

pub async fn search(ctx: &Ctx, q: &Query) -> Out {
    let keys = &ctx.keys;
    if keys.enformion_name.is_empty() || keys.enformion_password.is_empty() {
        return Err(Fail::Skipped(
            "Add your EnformionGO access profile name and password in Settings.".into(),
        ));
    }
    let data = ctx
        .post(
            "https://devapi.enformion.com/PersonSearch",
            &request(q),
            &[
                ("galaxy-ap-name", keys.enformion_name.clone()),
                ("galaxy-ap-password", keys.enformion_password.clone()),
                ("galaxy-search-type", "Person".into()),
            ],
        )
        .await?;
    Ok(Done {
        findings: parse(data, q)?,
        note: "Not saved or exported. Check your EnformionGO usage page for what this search cost."
            .into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn query() -> Query {
        Query {
            first: "Test".into(),
            last: "Person".into(),
            city: "Shingle Springs".into(),
            state: "CA".into(),
            phone: "+1 530 555 0100".into(),
            ..Query::default()
        }
    }

    #[test]
    fn the_request_holds_only_what_was_typed() {
        assert_eq!(
            request(&query()),
            json!({"Page": 1, "ResultsPerPage": 5, "FirstName": "Test", "LastName": "Person", "Phone": "530-555-0100", "Addresses": [{"AddressLine2": "Shingle Springs, CA"}]})
        );
    }

    #[test]
    fn people_relatives_and_associates_are_read_in_either_case() {
        // The fields of the documented sample.
        let person = json!({
            "TahoeId": "G1", "Name": {"FirstName": "Test", "MiddleName": "C", "LastName": "Person"}, "Dob": "1/1983", "Age": 43,
            "Addresses": [{"City": "Shingle Springs", "State": "CA", "Zip": "95682"}],
            "PhoneNumbers": [{"PhoneNumber": "(530) 555-0100"}],
            "EmailAddresses": [{"EmailAddress": "t@example.com"}],
            "RelativesSummary": [{"FirstName": "Rel", "LastName": "Person", "Dob": "1960"}],
            "AssociatesSummary": [{"FirstName": "As", "LastName": "Soc"}],
        });
        for data in [person.clone(), json!({"persons": [person]})] {
            let found = parse(data, &query()).expect("people");
            assert_eq!(found.len(), 3);
            assert!(
                found
                    .iter()
                    .all(|f| f.category == "enformion" && f.address.is_empty())
            );
            assert_eq!(found[0].strength, "likely");
            assert!(
                found[0]
                    .fields
                    .contains(&("Emails".into(), "t@example.com".into()))
            );
            assert_eq!(
                (found[1].title.as_str(), found[1].relation.as_str()),
                ("Rel Person", "Relative")
            );
            assert_eq!(found[2].relation, "Associate");
        }
        assert!(parse(json!({"isError": true}), &query()).is_err());
        assert!(
            parse(json!({"persons": []}), &query())
                .expect("none")
                .is_empty()
        );
    }
}
