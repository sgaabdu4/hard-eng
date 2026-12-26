//! Cuts a program off from the internet, with all that it starts. A Mac does it with a sandbox of its own system. Elsewhere the program starts as it is.
use crate::work::{CheckError, tool_command};
use std::path::Path;
use std::process::Command;

const IS_MAC: bool = cfg!(target_os = "macos");
const BOX: &str = "/usr/bin/sandbox-exec";
/// The last rule that fits wins. Only this machine is reached: by its own address, or by a socket that is a file. The file of the last rule is the name service, which would carry a name out for the program.
const RULES: &str = "(version 1)(allow default)(deny network-outbound)(allow network-outbound (remote ip \"localhost:*\"))(allow network-outbound (remote unix-socket))(deny network-outbound (literal \"/private/var/run/mDNSResponder\"))";
/// No machine has this address.
const OUTSIDE: &str = "http://192.0.2.1/";
/// What `curl` ends with when it is refused at once. A call that leaves the machine waits for its time to end.
const REFUSED: i32 = 7;
/// Chrome gives its pages a sandbox, and macOS allows none inside another, so each page would crash at its start.
const NO_SECOND_BOX: &str = ",--no-sandbox";

pub(crate) fn command(program: &Path, folder: &Path) -> Command {
    if !IS_MAC {
        return tool_command(program, folder);
    }
    let mut command = tool_command(Path::new(BOX), folder);
    command.args(["-p", RULES]).arg(program);
    command
}

/// The further words for a browser that starts inside.
pub(crate) const fn browser_words() -> &'static str {
    if IS_MAC { NO_SECOND_BOX } else { "" }
}

/// Stands beside the output of a program that failed inside, because the missing internet can be the reason.
pub(crate) const fn note() -> &'static str {
    if IS_MAC {
        " It had no internet: on a Mac a product runs cut off from it."
    } else {
        ""
    }
}

/// A run that is not cut off says so.
pub(crate) fn open_line(hosts: &str) -> Option<String> {
    (IS_MAC && !hosts.is_empty()).then(|| {
        format!(
            "screen: the browser is not cut off from the internet, because the project opens {hosts} to its pages; a proxy still refuses the other hosts of the pages"
        )
    })
}

/// Tries the block before anything starts in it.
pub(crate) fn ready() -> Result<(), CheckError> {
    if !IS_MAC {
        return Ok(());
    }
    let mut call = command(Path::new("/usr/bin/curl"), Path::new("/"));
    call.args([
        "-q",
        "--silent",
        "--noproxy",
        "*",
        "--max-time",
        "2",
        OUTSIDE,
    ]);
    let is_refused = call
        .output()
        .is_ok_and(|told| told.status.code() == Some(REFUSED));
    if is_refused {
        return Ok(());
    }
    Err(CheckError(
        "this Mac cannot cut the product off from the internet, so nothing is started. Next step: run the same command in a plain terminal, because macOS allows no such block inside the sandbox of another program".into(),
    ))
}
