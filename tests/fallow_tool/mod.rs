use hard_eng::report::Outcome;
use hard_eng::tools;
use std::error::Error;
use std::path::PathBuf;

type Named = Vec<(String, Option<u32>, String)>;

pub fn tool(name: &str) -> Result<PathBuf, Box<dyn Error>> {
    let data = match std::env::var_os("HARD_ENG_TEST_DATA_HOME") {
        Some(home) => PathBuf::from(home).join("hard-eng"),
        None => tools::data_dir_from_env()?,
    };
    let platform = tools::platform().ok_or("no platform")?;
    Ok(tools::binary_path(
        &tools::embedded_lock()?,
        name,
        platform,
        &data,
    )?)
}

pub fn named(outcome: Outcome) -> Result<Named, Box<dyn Error>> {
    match outcome {
        Outcome::Pass => Ok(Vec::new()),
        Outcome::Findings { count, locations } => {
            assert_eq!(count, locations.len());
            let places = locations.into_iter();
            Ok(places
                .map(|one| (one.file, one.line, one.rule.unwrap_or_default()))
                .collect())
        }
        Outcome::Invalid(why) => Err(why.into()),
    }
}
