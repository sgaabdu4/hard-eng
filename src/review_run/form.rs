use crate::forms::{is_path, told_faults};
use serde_json::{Map, Value};

const KINDS: [&str; 2] = ["must_fix", "worth_fixing"];

/// Each fault in the form of a reply, in words that name its place.
pub(super) fn faults(text: &str) -> Vec<String> {
    let Ok(Value::Object(reply)) = serde_json::from_str(text) else {
        return vec!["it is not one JSON object".to_owned()];
    };
    let mut found = fields(
        "the reply",
        &reply,
        &["findings"],
        &["diff", "end", "checked"],
    );
    let is_texts = |list: &Value| {
        list.as_array()
            .is_some_and(|all| all.iter().all(Value::is_string))
    };
    if reply.get("checked").is_some_and(|list| !is_texts(list)) {
        found.push("the field checked of the reply is not a list of texts".to_owned());
    }
    for field in ["diff", "end"] {
        let is_text = |text: &Value| text.is_string() || text.is_null();
        if reply.get(field).is_some_and(|text| !is_text(text)) {
            found.push(format!("the field {field} of the reply is not a text"));
        }
    }
    let Some(findings) = reply.get("findings") else {
        return found;
    };
    let Value::Array(findings) = findings else {
        found.push("the field findings of the reply is not a list".to_owned());
        return found;
    };
    for (at, finding) in findings.iter().enumerate() {
        let name = format!("finding {}", at + 1);
        let Value::Object(finding) = finding else {
            found.push(format!("{name} is not a JSON object"));
            continue;
        };
        let known = ["place", "kind", "claim", "trigger", "remedy"];
        found.extend(fields(
            &name,
            finding,
            &known,
            &["point", "again_of", "other_places"],
        ));
        if let Some(kind) = finding.get("kind")
            && !KINDS.iter().any(|known| kind == known)
        {
            found.push(format!(
                "the kind of {name} is {kind} and not {}",
                KINDS.join(" or ")
            ));
        }
        for field in ["claim", "trigger", "remedy"] {
            match finding.get(field) {
                Some(Value::String(text)) if !told_faults(text).is_empty() => found.push(format!(
                    "the {field} of {name} needs an ASCII letter or digit, and no control character but a tab or a line end"
                )),
                Some(Value::String(_)) | None => {}
                Some(_) => found.push(format!("the field {field} of {name} is not a text")),
            }
        }
        for field in ["point", "again_of"] {
            if finding.get(field).is_some_and(|point| !is_number(point)) {
                found.push(format!(
                    "the field {field} of {name} is not a whole number from 1"
                ));
            }
        }
        if let Some(place) = finding.get("place") {
            found.extend(place_faults(&format!("the place of {name}"), place));
        }
        match finding.get("other_places") {
            Some(Value::Array(places)) => {
                let place = |place| place_faults(&format!("another place of {name}"), place);
                found.extend(places.iter().flat_map(place));
            }
            Some(_) => found.push(format!("the field other_places of {name} is not a list")),
            None => {}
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
    if place.get("line").is_some_and(|line| !is_number(line)) {
        found.push(format!("the line of {name} is not a whole number from 1"));
    }
    found
}

/// A line or a point, which can also be left out as null.
fn is_number(value: &Value) -> bool {
    let number = value.as_u64().and_then(|number| u32::try_from(number).ok());
    value.is_null() || number.is_some_and(|number| number > 0)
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
