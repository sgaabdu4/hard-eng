#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToldFault {
    NoWord,
    StrayControl,
}

pub fn is_path(_: &str) -> bool {
    false
}

pub fn is_object_id(_: &str) -> bool {
    false
}

pub fn is_name(_: &str) -> bool {
    false
}

pub fn is_test_name(_: &str) -> bool {
    false
}

pub fn told_faults(_: &str) -> Vec<ToldFault> {
    vec![ToldFault::NoWord, ToldFault::StrayControl]
}
