pub(crate) fn is_git(part: &str) -> bool {
    part.eq_ignore_ascii_case(".git")
}

pub(crate) fn one_line(text: &str) -> String {
    text.replace(char::is_control, " ")
}
