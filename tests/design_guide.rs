mod named;

use std::error::Error;
use std::path::Path;

/// What `read` prints, checked here, so that a program without the guide fails in this file.
fn read(name: &str) -> Result<String, Box<dyn Error>> {
    let out = named::named(env!("CARGO_BIN_EXE_hard-eng"))
        .args(["read", name])
        .current_dir(Path::new("/"))
        .output()?;
    assert!(out.status.success(), "{name}: {out:?}");
    Ok(String::from_utf8(out.stdout)?)
}

#[test]
fn the_direction_guide_of_unslop_is_read_before_a_first_page() -> Result<(), Box<dyn Error>> {
    let guide = read("unslop/direction")?;
    for words in [
        "**Product.**",
        "**Character.**",
        "**World.**",
        "**Moments.**",
        "**Signature.**",
        "Template check",
        "Damir Sokolovsky",
        "under its opening YAML block",
        "A new colour goes under `colors` and a new font under `fontFamily` in that block first.",
        "never outweighs the main action",
    ] {
        assert!(guide.contains(words), "{words}: {guide}");
    }
    let screens = read("screens")?;
    assert!(
        screens.contains("hard-eng read unslop/direction"),
        "{screens}"
    );
    let licence = read("unslop/LICENSE")?;
    assert!(
        licence.contains("Attribution 4.0 International"),
        "{licence}"
    );
    Ok(())
}
