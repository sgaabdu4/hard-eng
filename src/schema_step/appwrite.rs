//! What a push of an Appwrite config file removes or changes in the stored data.

use super::uses::{Of, Removal};
use super::{BREAKS, KEEP, REMOVES, Source, TYPE, Told, UNREAD};
use crate::plain::{self, Object};
use model::{Lines, Model, model, text_of};
use serde_json::Value;

mod model;
mod secret;
pub(super) use model::LISTS;

/// `held` are the other config files now, which stand for a file that is gone, and `moved` are the
/// changed JSON files at the base.
pub(super) fn step(
    base: Option<&Source>,
    head: Option<&Source>,
    held: &[Source],
    moved: &[Source],
    told: &mut Told,
) {
    let mut unread = Vec::new();
    let now = head.map(|source| model(source, &mut unread));
    for why in unread.drain(..) {
        told.skip(1, why);
    }
    let now = match now {
        Some(Err(why)) => {
            told.skip(1, why.as_str());
            if base.is_some() {
                let said =
                    "the file cannot be read, so what it removes is not known; repair the JSON";
                told.find(1, UNREAD, said.into());
            }
            return;
        }
        Some(Ok(model)) => Some(model),
        None => None,
    };
    let mut past: Vec<Model> = moved.iter().filter_map(past_model).collect();
    let Some(base) = base else {
        if let Some(now) = &now {
            secret::shown(&past, now, &Lines::of(head), told);
        }
        return;
    };
    let before = match model(base, &mut unread) {
        Ok(before) => before,
        Err(why) => {
            told.skip(1, format!("the base version cannot be read, {why}"));
            if let Some(now) = &now {
                past.extend(past_model(base));
                secret::shown(&past, now, &Lines::of(head), told);
            }
            return;
        }
    };
    for why in unread {
        told.skip(1, format!("in the base version, {why}"));
    }
    let now = now.unwrap_or_else(|| union(&before, held));
    told.staying = now.names();
    let lines = Lines::of(head);
    compare(&before, &now, &lines, head.is_some(), told);
    if head.is_some() {
        past.push(before);
        secret::shown(&past, &now, &lines, told);
    }
}

/// The tables of a config file of the base. An included part that cannot be read adds nothing, and
/// a list that no config file takes is of no project, so it holds none.
fn past_model(source: &Source) -> Option<Model> {
    let mut file = plain::object(&source.text).ok()?;
    for (list, part) in &source.included {
        let part = part.as_ref().ok().map(|text| plain::value(text));
        if let Some(Ok(Some(part))) = part {
            file.insert((*list).to_owned(), part);
        }
    }
    Some(model::of(&file, &mut Vec::new()))
}

/// Whether the file holds a secret in a table that an app can read, so the base must be asked.
pub(super) fn may_show(source: &Source) -> bool {
    model(source, &mut Vec::new()).is_ok_and(|model| secret::holds(&model))
}

/// The files of the same project that stay, as one.
fn union(gone: &Model, held: &[Source]) -> Model {
    let mut all = Model::default();
    for source in held {
        let Ok(one) = model(source, &mut Vec::new()) else {
            continue;
        };
        if gone.project.is_some() && one.project.is_some() && gone.project != one.project {
            continue;
        }
        all.databases.extend(one.databases);
        all.buckets.extend(one.buckets);
        for (key, table) in one.tables {
            match all.tables.get_mut(&key) {
                Some(held) => held.columns.extend(table.columns),
                None => {
                    all.tables.insert(key, table);
                }
            }
        }
    }
    all
}

fn compare(before: &Model, now: &Model, lines: &Lines<'_>, is_there: bool, told: &mut Told) {
    let list = |kind: &str| now.lists.get(kind).map_or(1, |at| lines.line(at));
    for id in before.databases.keys() {
        if !now.databases.contains_key(id) {
            let what =
                format!("the database {id} is gone, and a push can delete its tables and rows");
            told.lose(list("databases"), REMOVES, what);
        }
    }
    for id in before.buckets.keys() {
        if !now.buckets.contains_key(id) {
            let what = format!("the bucket {id} is gone, with all its files");
            let removal = Removal {
                thing: format!("the bucket {id}"),
                names: vec![id.clone()],
                label: before.bucket_names.get(id).cloned(),
                of: Of::Bucket,
            };
            told.gone(list("buckets"), what, removal);
        }
    }
    for ((database, id), table) in &before.tables {
        let name = format!("{database}.{id}");
        let Some(kept) = now.tables.get(&(database.clone(), id.clone())) else {
            if let Some(relation) = relation_to(now, database, id) {
                let said = format!(
                    "the table {name} is gone, with all its rows; the relation {relation}, which stays, still points at it, and a push can delete that column with its values; take the relation out in a change of its own first"
                );
                told.find(list("tables"), REMOVES, said);
                continue;
            }
            let what = format!("the table {name} is gone, with all its rows");
            let removal = Removal {
                thing: format!("the table {name}"),
                names: vec![id.clone()],
                label: table.name.clone(),
                of: Of::Table(name),
            };
            told.gone(list("tables"), what, removal);
            continue;
        };
        for (key, column) in &table.columns {
            let Some(new) = kept.columns.get(key) else {
                let what = format!("the column {name}.{key} is gone, with its data");
                // The other side of a two-way relation is a column that goes with this one.
                let other_side =
                    text_of(&column.value, "twoWayKey").filter(|_| is_on(&column.value, "twoWay"));
                let mut names = vec![key.clone()];
                names.extend(other_side.map(str::to_owned));
                let removal = Removal {
                    thing: format!("the column {name}.{key}"),
                    names,
                    label: None,
                    of: Of::Column(name.clone()),
                };
                told.gone(lines.line(&kept.at), what, removal);
                continue;
            };
            let found = changed(&format!("{name}.{key}"), &column.value, &new.value);
            if !found.is_empty() {
                let line = lines.line(&new.at);
                for (rule, said) in found {
                    told.find(line, rule, said);
                }
            }
        }
        for (key, column) in &kept.columns {
            let is_new = is_there && !table.columns.contains_key(key);
            let has_default = column
                .value
                .get("default")
                .is_some_and(|one| !one.is_null());
            if is_new && is_on(&column.value, "required") && !has_default {
                if table.has_unread {
                    let why = format!(
                        "{name}.{key} is required and may be new, the base table holds a column with no key"
                    );
                    told.name(lines.line(&column.at), why);
                    continue;
                }
                let said = format!(
                    "the new column {name}.{key} is required with no default, so writes of old code fail; give it a default or leave it optional until the code writes it"
                );
                told.find(lines.line(&column.at), BREAKS, said);
            }
        }
    }
}

/// A column of the database that still relates to the table `id`.
fn relation_to(now: &Model, database: &str, id: &str) -> Option<String> {
    let tables = now.tables.iter().filter(|((of, _), _)| of == database);
    let mut columns = tables.flat_map(|((_, table), held)| {
        let columns = held.columns.iter();
        columns.map(move |(key, column)| (table, key, &column.value))
    });
    columns.find_map(|(table, key, value)| {
        let points = ["relatedTable", "relatedCollection"]
            .iter()
            .any(|name| text_of(value, name) == Some(id));
        points.then(|| format!("{database}.{table}.{key}"))
    })
}

fn is_on(column: &Object, name: &str) -> bool {
    column.get(name).and_then(Value::as_bool) == Some(true)
}

/// The rule and the words for each change of a column that stored data or old code feels.
fn changed(name: &str, before: &Object, now: &Object) -> Vec<(&'static str, String)> {
    let word = |of: &Object, name: &str| text_of(of, name).unwrap_or_default().to_owned();
    let related = |of: &Object| word(of, "relatedCollection") + &word(of, "relatedTable");
    let parts = [
        ("type", word(before, "type") != word(now, "type")),
        (
            "array setting",
            is_on(before, "array") != is_on(now, "array"),
        ),
        ("format", word(before, "format") != word(now, "format")),
        ("related table", related(before) != related(now)),
        (
            "relation type",
            word(before, "relationType") != word(now, "relationType"),
        ),
        (
            "encrypt setting",
            is_on(before, "encrypt") != is_on(now, "encrypt"),
        ),
    ];
    let mut lost: Vec<String> = parts
        .iter()
        .filter(|(_, differs)| *differs)
        .map(|(part, _)| {
            format!("the {part} of {name} changes, so a push can delete or refuse stored data")
        })
        .collect();
    let size = |of: &Object| of.get("size").and_then(Value::as_u64);
    if let (Some(old), Some(new)) = (size(before), size(now))
        && new < old
    {
        lost.push(format!(
            "the size of {name} gets smaller, so longer stored values are refused"
        ));
    }
    let values = |of: &Object| of.get("elements").and_then(Value::as_array).cloned();
    if let Some(old) = values(before) {
        let new = values(now).unwrap_or_default();
        if old.iter().any(|value| !new.contains(value)) {
            lost.push(format!(
                "{name} loses an enum value, so stored rows with it are refused"
            ));
        }
    }
    let mut found: Vec<(&str, String)> = lost
        .into_iter()
        .map(|what| (TYPE, format!("{what}; {KEEP}")))
        .collect();
    if is_on(now, "required") && !is_on(before, "required") {
        let said = format!(
            "the column {name} becomes required, so old code that leaves it out fails; keep it optional, because this check passes no such step yet"
        );
        found.push((BREAKS, said));
    }
    found
}

#[cfg(test)]
mod tests {
    use super::{Source, Told, step};

    fn alone(text: &str) -> Source {
        Source {
            text: text.to_owned(),
            included: Vec::new(),
        }
    }

    fn rules(base: Option<&str>, head: Option<&str>, held: &[&str]) -> Vec<&'static str> {
        let (base, head) = (base.map(alone), head.map(alone));
        let held: Vec<Source> = held.iter().map(|text| alone(text)).collect();
        let mut told = Told::default();
        step(base.as_ref(), head.as_ref(), &held, &[], &mut told);
        told.findings.iter().map(|one| one.rule).collect()
    }

    fn table(columns: &str) -> String {
        format!("{{\"tables\":[{{\"$id\":\"t\",\"databaseId\":\"d\",\"columns\":[{columns}]}}]}}")
    }

    fn column(rest: &str) -> String {
        table(&format!("{{\"key\":\"c\",{rest}}}"))
    }

    #[test]
    fn each_change_of_a_column_is_found_and_its_safe_twin_passes() {
        const TYPE: &str = "schema-changes-type";
        const BREAKS: &str = "schema-breaks-old-code";
        for (before, bad, rule, good) in [
            (
                r#""type":"string""#,
                r#""type":"integer""#,
                TYPE,
                r#""type":"string","array":false,"format":null"#,
            ),
            (
                r#""type":"string""#,
                r#""type":"string","array":true"#,
                TYPE,
                r#""type":"string","default":"x""#,
            ),
            (
                r#""format":"email""#,
                r#""format":"url""#,
                TYPE,
                r#""format":"email","min":1"#,
            ),
            (
                r#""relatedCollection":"a""#,
                r#""relatedTable":"b""#,
                TYPE,
                r#""relatedTable":"a""#,
            ),
            (
                r#""relationType":"oneToOne""#,
                r#""relationType":"oneToMany""#,
                TYPE,
                r#""relationType":"oneToOne","onDelete":"cascade""#,
            ),
            (r#""size":20"#, r#""size":10"#, TYPE, r#""size":30"#),
            (
                r#""elements":["a","b"]"#,
                r#""elements":["a","c"]"#,
                TYPE,
                r#""elements":["b","a","c"]"#,
            ),
            (
                r#""encrypt":false"#,
                r#""encrypt":true"#,
                TYPE,
                r#""type":null"#,
            ),
            (
                r#""required":false"#,
                r#""required":true"#,
                BREAKS,
                r#""required":false"#,
            ),
        ] {
            let before = column(before);
            assert_eq!(
                rules(Some(&before), Some(&column(bad)), &[]),
                [rule],
                "{bad}"
            );
            assert_eq!(
                rules(Some(&before), Some(&column(good)), &[]),
                [""; 0],
                "{good}"
            );
        }
    }

    #[test]
    fn a_new_column_breaks_old_code_only_when_it_is_required_with_no_default_in_an_old_table() {
        let new = |rest: &str| table(&format!("{{\"key\":\"c\"}},{{\"key\":\"n\",{rest}}}"));
        let old = column("\"type\":null");
        let found = |head: &str| rules(Some(&old), Some(head), &[]);
        assert_eq!(found(&new("\"required\":true")), ["schema-breaks-old-code"]);
        assert_eq!(found(&new("\"required\":true,\"default\":1")), [""; 0]);
        assert_eq!(
            rules(Some("{}"), Some(&new("\"required\":true")), &[]),
            [""; 0]
        );
        assert_eq!(rules(None, Some(&new("\"required\":true")), &[]), [""; 0]);
    }

    #[test]
    fn a_required_column_is_only_named_when_the_base_table_held_an_unread_column() {
        let old = table("{\"size\":40},{\"key\":\"c\"}");
        let head = table("{\"key\":\"title\",\"required\":true}");
        let mut told = Told::default();
        step(Some(&alone(&old)), Some(&alone(&head)), &[], &[], &mut told);
        let found: Vec<&str> = told.findings.iter().map(|one| one.rule).collect();
        assert_eq!(found, ["schema-removes-data"], "only the lost column c");
        let named = told.unread.iter().map(|one| one.why.as_str());
        assert!(
            named.clone().any(|why| why.contains("d.t.title")),
            "{:?}",
            told.unread
        );
    }

    #[test]
    fn a_new_secret_in_a_table_that_an_app_can_read_is_found_and_one_for_the_server_alone_is_not() {
        const SHOWN: &str = "schema-shows-secret";
        let with = |settings: &str, kind: &str, key: &str| {
            format!(
                "{{\"tables\":[{{\"$id\":\"t\",{settings},\"columns\":[{{\"key\":\"{key}\",\"type\":\"{kind}\"}}]}}]}}"
            )
        };
        let rows = |key: &str| with("\"rowSecurity\":true", "string", key);
        for key in [
            "loginCodeHash",
            "password_hash",
            "hashedPassword",
            "apiKey",
            "API_KEY",
            "apikey",
            "secretAccessKey",
            "refreshToken",
            "clientSecret",
            "recoveryCodes",
            "otp",
        ] {
            assert_eq!(rules(None, Some(&rows(key)), &[]), [SHOWN], "{key}");
            assert_eq!(rules(Some("{}"), Some(&rows(key)), &[]), [SHOWN], "{key}");
            assert_eq!(rules(Some(&rows(key)), Some(&rows(key)), &[]), [""; 0]);
        }
        for key in [
            "photoHash",
            "codeHash",
            "inviteCode",
            "pushToken",
            "publicApiKey",
            "apiKeyPrefix",
            "apiKeyLast4",
            "accessTokenExpiry",
            "credentials",
            "passwordUpdatedAt",
            "otpChannel",
            "secretary",
        ] {
            assert_eq!(rules(None, Some(&rows(key)), &[]), [""; 0], "{key}");
        }
        let mut moved = Told::default();
        let old = alone(&rows("apiKey"));
        step(
            None,
            Some(&old),
            &[],
            std::slice::from_ref(&old),
            &mut moved,
        );
        assert_eq!(moved.findings, []);
        assert_eq!(rules(Some("{"), Some(&rows("apiKey")), &[]), [SHOWN]);
        // A config file with no projectId is of no project that has one.
        let unnamed = alone(&rows("apiKey"));
        let named = alone(&rows("apiKey").replacen('{', "{\"projectId\":\"p\",", 1));
        let mut other = Told::default();
        step(
            None,
            Some(&named),
            &[],
            std::slice::from_ref(&unnamed),
            &mut other,
        );
        assert_eq!(other.findings.len(), 1);
        let older = rows("apiKey").replace("rowSecurity", "documentSecurity");
        assert_eq!(rules(None, Some(&older), &[]), [SHOWN]);
        let hidden = with(
            "\"$permissions\":[],\"rowSecurity\":false",
            "string",
            "apiKey",
        );
        let all = with(
            "\"$permissions\":[\"read(\\\"users\\\")\"]",
            "string",
            "apiKey",
        );
        let writes = with(
            "\"$permissions\":[\"create(\\\"users\\\")\"]",
            "string",
            "apiKey",
        );
        let time = with("\"rowSecurity\":true", "datetime", "apiKeySecret");
        assert_eq!(rules(None, Some(&all), &[]), [SHOWN]);
        for good in [&hidden, &writes, &time] {
            assert_eq!(rules(None, Some(good), &[]), [""; 0], "{good}");
        }
        assert_eq!(rules(Some(&hidden), Some(&rows("apiKey")), &[]), [SHOWN]);
        assert_eq!(rules(Some(&rows("apiKey")), Some(&hidden), &[]), [""; 0]);
    }

    #[test]
    fn a_thing_that_is_gone_is_found_unless_another_file_of_the_project_holds_it() {
        const GONE: &str = "schema-removes-data";
        let file = r#"{"projectId":"p","databases":[{"$id":"d"}],"collections":[{"$id":"t","databaseId":"d","attributes":[{"key":"c"}]}],"buckets":[{"$id":"b"}]}"#;
        let moved = r#"{"projectId":"p","tablesDB":[{"$id":"d"}],"tables":[{"$id":"t","databaseId":"d","columns":[{"key":"c"}]}],"buckets":[{"$id":"b"}]}"#;
        assert_eq!(rules(Some(file), Some(moved), &[]), [""; 0]);
        assert_eq!(rules(Some(file), Some("{}"), &[]), [GONE, GONE, GONE]);
        assert_eq!(rules(Some(file), None, &[]), [GONE, GONE, GONE]);
        assert_eq!(rules(Some(file), None, &[moved]), [""; 0]);
        let other = moved.replace("\"p\"", "\"q\"");
        assert_eq!(rules(Some(file), None, &[&other]), [GONE, GONE, GONE]);
        let column = file.replace("{\"key\":\"c\"}", "");
        assert_eq!(rules(Some(file), Some(&column), &[]), [GONE]);
    }

    #[test]
    fn a_file_that_cannot_be_read_is_named_and_blocks_only_when_the_base_held_it() {
        assert_eq!(rules(Some("{}"), Some("{"), &[]), ["schema-unread"]);
        for (base, head) in [
            (None, "{"),
            (Some("{"), "{}"),
            (Some("{}"), r#"{"tables":{}}"#),
        ] {
            let mut told = Told::default();
            step(
                base.map(alone).as_ref(),
                Some(&alone(head)),
                &[],
                &[],
                &mut told,
            );
            assert_eq!(told.findings, [], "{head}");
            assert_eq!(told.unread.len(), 1, "{head}");
        }
    }
}
