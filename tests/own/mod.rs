/// The name of a test as its own program knows it. `module` is the `module_path!()` of the file that holds the test.
pub fn name(module: &str, test: &str) -> String {
    match module.split_once("::") {
        Some((_, file)) => format!("{file}::{test}"),
        None => test.to_owned(),
    }
}
