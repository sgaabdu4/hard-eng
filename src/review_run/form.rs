use crate::forms::is_path;
use serde_json::{Map, Value};

const KINDS: [&str; 2] = ["must_fix", "worth_fixing"];

/// Each fault in the form of a reply, in words that name its place.
pub(super) fn faults(text: &str) -> Vec<String> {
    let Ok(Value::Object(reply)) = serde_json::from_str(text) else {
        return vec!["it is not one JSON object".to_owned()];
    };
    let mut found = fields("the reply", &reply, &["findings"], &["diff", "end"]);
    let Some(Value::Array(findings)) = reply.get("findings") else {
        return found;
    };
    for (at, finding) in findings.iter().enumerate() {
        let name = format!("finding {}", at + 1);
        let Value::Object(finding) = finding else {
            found.push(format!("{name} is not a JSON object"));
            continue;
        };
        let known = ["place", "kind", "claim", "trigger", "remedy"];
        found.extend(fields(&name, finding, &known, &["point", "other_places"]));
        if let Some(kind) = finding.get("kind")
            && !KINDS.iter().any(|known| kind == known)
        {
            found.push(format!(
                "the kind of {name} is {kind} and not {}",
                KINDS.join(" or ")
            ));
        }
        for field in ["claim", "trigger", "remedy"] {
            if finding.get(field).is_some_and(|text| !text.is_string()) {
                found.push(format!("the {field} of {name} is not a text"));
            }
        }
        if let Some(place) = finding.get("place") {
            found.extend(place_faults(&format!("the place of {name}"), place));
        }
        if let Some(Value::Array(places)) = finding.get("other_places") {
            let place = |place| place_faults(&format!("another place of {name}"), place);
            found.extend(places.iter().flat_map(place));
        }
    }
    found
}

fn place_faults(name: &str, place: &Value) -> Vec<String> {
    let Value::Object(place) = place else {
        return vec![format!("{name} is not a JSON object")];
    };
    let mut found = fields(name, place, &["file"], &["line"]);
    if let Some(file) = place.get("file")
        && !file.as_str().is_some_and(is_path)
    {
        found.push(format!(
            "the file of {name} is not a name as the brief writes it: {file}"
        ));
    }
    let is_line = |line: &Value| line.is_null() || line.as_u64().is_some_and(|line| line > 0);
    if place.get("line").is_some_and(|line| !is_line(line)) {
        found.push(format!("the line of {name} is not a whole number from 1"));
    }
    found
}

fn fields(name: &str, given: &Map<String, Value>, needed: &[&str], free: &[&str]) -> Vec<String> {
    let is_known = |field: &str| needed.contains(&field) || free.contains(&field);
    let unknown = given.keys().filter(|field| !is_known(field));
    let mut found: Vec<String> = unknown
        .map(|field| {
            format!(
                "{name} has the unknown field {}",
                Value::from(field.as_str())
            )
        })
        .collect();
    let missing = needed.iter().filter(|field| !given.contains_key(**field));
    found.extend(missing.map(|field| format!("{name} has no \"{field}\"")));
    found
}
