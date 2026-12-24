#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(String);

impl Version {
    pub fn read(_text: &str) -> Option<Self> {
        None
    }
}

pub fn fits(_range: &str, _version: &Version) -> Option<bool> {
    None
}
