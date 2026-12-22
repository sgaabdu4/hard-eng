use std::path::Path;
use std::process::Command;

/// These close the places of the machine from which Git takes a setting: the home folder, the system
/// settings, the system attributes, the template folder, the time zone file and the system name.
pub const SEALED: [(&str, &str); 6] = [
    ("HOME", "/absent/home"),
    ("GIT_CONFIG_NOSYSTEM", "1"),
    ("GIT_ATTR_NOSYSTEM", "1"),
    ("GIT_TEMPLATE_DIR", ""),
    ("TZ", "UTC0"),
    ("GIT_USER_AGENT", "git/sealed"),
];

/// Git in `root` for the test itself.
pub fn own_git(root: &Path) -> Command {
    let mut command = hard_eng::work::tool_command(Path::new("git"), root);
    command.envs(SEALED).envs([
        ("GIT_CONFIG_COUNT", "2"),
        ("GIT_CONFIG_KEY_0", "user.name"),
        ("GIT_CONFIG_VALUE_0", "Sealed Tester"),
        ("GIT_CONFIG_KEY_1", "user.email"),
        ("GIT_CONFIG_VALUE_1", "sealed@example.invalid"),
    ]);
    command
}
