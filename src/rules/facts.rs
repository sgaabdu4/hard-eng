mod settings;
use std::collections::BTreeMap;

#[derive(Clone, Copy, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum Input {
    ShellSettings,
}

pub(super) type Files = BTreeMap<String, String>;

pub(super) struct Record {
    pub(super) file: String,
    pub(super) line: u32,
    pub(super) tree: super::Tree,
}

impl Record {
    fn new(file: &str, line: u32, value: serde_json::Value) -> Result<Self, String> {
        let tree = super::parse(super::Language::Json, &value.to_string())?;
        Ok(Self {
            file: file.into(),
            line,
            tree,
        })
    }
}

pub(super) fn records(files: &Files, input: Input) -> Result<Vec<Record>, String> {
    for path in files.keys() {
        if path.contains(['\\', '\0'])
            || path.split('/').any(|s| matches!(s, "" | "." | ".."))
            || path.as_bytes().get(1) == Some(&b':')
        {
            return Err(format!("expected a project-relative path, got {path:?}"));
        }
    }
    match input {
        Input::ShellSettings => settings::shell(files),
    }
}
