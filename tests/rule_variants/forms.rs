pub(super) fn edits(language: &str, source: &str) -> Result<Vec<String>, String> {
    let mut result = vec![format!("\n{source}"), format!("  {source}")];
    let comment = match language {
        "swift" | "rust" => "// example",
        "yaml" | "bash" => "# example",
        "css" => "/* example */",
        "html" => "<!-- example -->",
        _ => "",
    };
    if !comment.is_empty() {
        result.push(format!("{comment}\n{source}"));
    }
    if matches!(language, "yaml" | "css" | "html" | "bash") {
        result.push(format!("{source}\n").replace('\n', "\r\n"));
    }
    if matches!(language, "swift" | "rust") {
        let swift = language == "swift";
        result.push(source.replacen("check()", "other()", 1));
        result.push(source.replacen("let ", if swift { "var " } else { "let mut " }, 1));
        if let Some((head, body)) = source.split_once("{\n")
            && let Some(body) = body.strip_suffix("\n}")
        {
            let wrappers = if swift {
                [
                    "if ready",
                    "do",
                    "switch n { default:",
                    "func inner() async throws",
                ]
            } else {
                ["if ready", "match n { _ =>", "fn inner()", ""]
            };
            for prefix in wrappers.iter().filter(|p| !p.is_empty()) {
                let end = if prefix.contains('{') { "}" } else { "" };
                result.push(format!("{head}{{\n{prefix} {{\n{body}\n}}{end}\n}}"));
            }
        }
        if let Some(line) = source
            .lines()
            .find(|s| s.trim().starts_with("let ") && s.contains(" = "))
            && let Some((lhs, rhs)) = line.split_once(" = ")
        {
            let ty = if swift { "Any" } else { "_" };
            result.push(source.replacen(line, &format!("{lhs}: {ty} = {rhs}"), 1));
            let tail = if swift { "" } else { ";" };
            result.push(source.replacen(
                line,
                &format!("{lhs} = ({}){tail}", rhs.trim_end_matches(';')),
                1,
            ));
        }
        if swift {
            for name in [
                "Regex",
                "NSRegularExpression",
                "Color",
                "NSCache",
                "Array",
                "Set",
                "URL",
                "mapWithConcurrency",
            ] {
                if source.contains(&format!(" {name}(")) {
                    result.push(source.replacen(
                        &format!(" {name}("),
                        &format!(" self.{name}("),
                        1,
                    ));
                }
            }
            for name in ["view", "client", "session", "db", "lib"] {
                result.push(source.replacen(&format!("{name}."), &format!("{name}?."), 1));
            }
        } else {
            result.push(source.replacen(" Regex::", " regex::Regex::", 1));
            if let Some((a, rest)) = source.split_once('"')
                && let Some((text, b)) = rest.split_once('"')
            {
                result.push(format!("{a}r#\"{text}\"#{b}"));
            }
        }
    } else if language == "yaml" {
        result.push(source.replace('\n', "\n\n"));
        for value in [
            "1",
            "4",
            "self-hosted",
            "ubuntu-latest",
            "failure()",
            "always()",
        ] {
            result.push(source.replacen(&format!(": {value}"), &format!(": '{value}'"), 1));
        }
        result.push(source.replace("runs-on: self-hosted", "runs-on: [self-hosted]"));
        result.push(source.replace("runs-on: [self-hosted]", "runs-on:\n      - self-hosted"));
    } else if language == "css" {
        result.push(source.replacen(".card", "#panel", 1));
        result.push(source.replace(": ", ":  "));
    } else if language == "html" {
        result.push(format!("<main>{source}</main>"));
        result.push(source.replace('"', "'"));
    } else if language == "json" {
        let mut value: serde_json::Value =
            serde_json::from_str(source).map_err(|e| e.to_string())?;
        result.push(value.to_string());
        result.push(serde_json::to_string_pretty(&value).map_err(|e| e.to_string())?);
        result.push(serde_json::json!({"outer": value}).to_string());
        if let Some(obj) = value.as_object_mut() {
            obj.insert("another".into(), 7.into());
            result.push(value.to_string());
        }
    } else if language == "bash" {
        result.push(format!("if test -f file; then\n{source}\nfi"));
        result.push(format!("check() {{\n{source}\n}}"));
        result.push(format!("(\n{source}\n)"));
        if let Some((key, value)) = source.split_once('=')
            && !value.contains(['\n', '\'', '"', ' '])
        {
            result.push(format!("{key}='{value}'"));
            result.push(format!("{key}=\"{value}\""));
        }
    }
    result.retain(|text| text != source);
    result.sort();
    result.dedup();
    Ok(result)
}
