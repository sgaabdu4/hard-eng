use std::error::Error;
use std::path::Path;
use std::process::Command;

/// Only a child has the file open for writing. Else a start in a parallel test can hold it open, and
/// then the system does not start the program: "Text file busy".
pub fn program_file(file: &Path, script: &str) -> Result<(), Box<dyn Error>> {
    let write = "printf %s \"$2\" > \"$1\" && chmod 755 \"$1\"";
    let made = Command::new("sh")
        .args(["-c", write, "sh"])
        .arg(file)
        .arg(script)
        .status()?;
    assert!(made.success(), "{made}");
    Ok(())
}
