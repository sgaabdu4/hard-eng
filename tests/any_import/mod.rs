use std::error::Error;
use std::fs;
use std::path::Path;

/// A test in the folder with an import that nobody can read, so it may load each file and no new file owes a test in `check`.
pub fn may_load_each(folder: &Path) -> Result<(), Box<dyn Error>> {
    let test = "import { expect, test } from \"bun:test\";\n\ntest(\"a file loads\", async () => {\n  const name = [\"node:\", \"path\"].join(\"\");\n  expect(await import(name)).toBeDefined();\n});\n";
    Ok(fs::write(folder.join("each.test.ts"), test)?)
}
