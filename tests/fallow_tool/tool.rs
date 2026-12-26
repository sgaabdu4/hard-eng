use hard_eng::tools;
use std::error::Error;
use std::path::PathBuf;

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
