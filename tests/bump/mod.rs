use super::ws::Repo;
use std::error::Error;

const DIGESTS: [(&str, &str); 2] = [
    (
        "sha512-DpgwNI9z0L1S0gtb45QLCWgwCUcMLnsHYMJHQvpNj7erGiCGBvpggltAIeARrtobNMKMuy0UP7i56tKKgwFs/Q==",
        "sha512-types",
    ),
    (
        "sha512-ECHn+9dhL3wv0G6u0+7dQvrnaimXiRDxxerYBmhTaLyJEEuvTPWk2Fye3XIf5Y++JIIiHKfQw4Z7V5D8KuiXbg==",
        "sha512-bun",
    ),
];

/// Moves `@types/bun` of the fixture project in `folder`, and the package that it brings.
pub fn bump(repo: &Repo, folder: &str, version: &str) -> Result<(), Box<dyn Error>> {
    let moved = |text: String| text.replace("1.4.5", version);
    repo.edit(&format!("{folder}package.json"), moved)?;
    repo.edit(&format!("{folder}bun.lock"), |text| {
        DIGESTS.iter().fold(moved(text), |text, (old, new)| {
            assert!(text.contains(old), "the fixture has other packages");
            text.replacen(old, new, 1)
        })
    })
}
