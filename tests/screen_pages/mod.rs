//! One comparison of several pages, for a test that reads all of its lines.
use super::screen_time::{compared, routes_of, served};
use hard_eng::screen_run::Outcome;

pub fn compared_at(
    width: &str,
    pages: Vec<(&'static str, String)>,
    steps: &[(&'static str, &[&str])],
) -> Result<Outcome, Box<dyn std::error::Error>> {
    let routes = routes_of(&pages);
    let (base, head) = served(pages)?;
    compared(width, (&base, &head), &routes, steps)
}
