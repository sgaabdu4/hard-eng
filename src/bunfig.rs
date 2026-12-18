pub fn preloads(text: &str) -> Option<Vec<String>> {
    if text.contains("\"\"\"") || text.contains("'''") {
        return None;
    }
    let lines: Vec<String> = text.lines().map(strip_comment).collect();
    let total: usize = lines
        .iter()
        .map(|line| line.matches("preload").count())
        .sum();
    let mut found = Vec::new();
    let mut assignments = 0;
    let mut inside_strings = 0;
    let mut index = 0;
    while index < lines.len() {
        let line = lines[index].trim();
        index += 1;
        let Some(value) = line
            .strip_prefix("preload")
            .map(str::trim_start)
            .and_then(|rest| rest.strip_prefix('='))
        else {
            continue;
        };
        let mut value = value.trim().to_owned();
        while open_brackets(&value) > 0 {
            value.push('\n');
            value.push_str(lines.get(index)?);
            index += 1;
        }
        let strings = quoted_strings(&value)?;
        inside_strings += strings
            .iter()
            .map(|item| item.matches("preload").count())
            .sum::<usize>();
        found.extend(strings);
        assignments += 1;
    }
    (total == assignments + inside_strings).then_some(found)
}

fn strip_comment(line: &str) -> String {
    let mut kept = String::new();
    let mut quote: Option<char> = None;
    for letter in line.chars() {
        match quote {
            Some(open) if letter == open => quote = None,
            Some(_) => {}
            None if letter == '"' || letter == '\'' => quote = Some(letter),
            None if letter == '#' => break,
            None => {}
        }
        kept.push(letter);
    }
    kept
}

fn open_brackets(text: &str) -> i32 {
    let mut depth = 0;
    let mut quote: Option<char> = None;
    for letter in text.chars() {
        match quote {
            Some(open) if letter == open => quote = None,
            Some(_) => {}
            None if letter == '"' || letter == '\'' => quote = Some(letter),
            None if letter == '[' => depth += 1,
            None if letter == ']' => depth -= 1,
            None => {}
        }
    }
    depth
}

fn quoted_strings(text: &str) -> Option<Vec<String>> {
    let mut found = Vec::new();
    let mut open: Option<(char, String)> = None;
    for letter in text.chars() {
        match &mut open {
            Some((quote, body)) if letter == *quote => {
                found.push(std::mem::take(body));
                open = None;
            }
            Some((_, _)) if letter == '\\' => return None,
            Some((_, body)) => body.push(letter),
            None if letter == '"' || letter == '\'' => open = Some((letter, String::new())),
            None if letter.is_whitespace() || letter == ',' || letter == '[' || letter == ']' => {}
            None => return None,
        }
    }
    if open.is_some() || text.trim().is_empty() {
        return None;
    }
    Some(found)
}
