use std::path::Path;
use std::process::Command;

/// These close the places of the machine from which Git takes a setting: the home folder, the system
/// settings, the system attributes and the template folder.
pub const SEALED: [(&str, &str); 4] = [
    ("HOME", "/absent/home"),
    ("GIT_CONFIG_NOSYSTEM", "1"),
    ("GIT_ATTR_NOSYSTEM", "1"),
    ("GIT_TEMPLATE_DIR", ""),
];

/// Git in `root` for the test itself.
pub fn own_git(root: &Path) -> Command {
    let mut command = hard_eng::work::tool_command(Path::new("git"), root);
    command.envs(SEALED);
    command
}
