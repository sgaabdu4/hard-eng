mod tool;

use hard_eng::report::Outcome;
use std::error::Error;
pub use tool::tool;

type Named = Vec<(String, Option<u32>, String)>;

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
