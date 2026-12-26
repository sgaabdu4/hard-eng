//! No call of a measured page leaves this machine, save to a host that the project names.
mod outside;
mod screen_app;

use hard_eng::git::shown;
use hard_eng::screen_run::{BadWord, Outcome, Plan, run};
use hard_eng::work::TempFolder;
use outside::outside;
use screen_app::{Reply, browser, serve, tool};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

type Fine = Result<(), Box<dyn std::error::Error>>;

fn page(script: &str) -> String {
    format!(
        "<!doctype html><html lang=en><head><meta name=viewport content='width=device-width'><link rel=icon href='data:,'><title>t</title><style>body {{ margin: 0; font: 16px/1.5 sans-serif; color: #111; background: #fff }}</style></head><body><main><h1>Beds</h1><p id=beds>The beds come later.</p></main>{script}</body></html>"
    )
}

fn opened(script: &str, more: &[&str]) -> Result<Outcome, Box<dyn std::error::Error>> {
    opened_by(&tool()?, script, more)
}

fn opened_by(
    tool: &Path,
    script: &str,
    more: &[&str],
) -> Result<Outcome, Box<dyn std::error::Error>> {
    let app = |body: String| {
        serve(move |path| match path {
            "/" => Reply::ok(&body),
            _ => Reply::none(),
        })
    };
    let (base, head) = (app(page(""))?, app(page(script))?);
    let program = browser()?;
    let mut words = vec![
        "--base", &base, "--head", &head, "--route", "/", "--width", "390",
    ];
    words.extend(program.iter().map(String::as_str));
    words.extend(more);
    let plan = Plan::read(&words).map_err(|bad| format!("{bad:?}"))?;
    Ok(run(&plan, tool, None).map_err(|why| format!("{why:?}"))?)
}

#[test]
fn a_call_that_leaves_the_machine_is_blocked_and_named_and_is_no_fault() -> Fine {
    let (host, port, asked) = outside()?;
    let away = format!("http://{host}:{port}");
    // A video call asks a server for its own address with packets that no proxy carries. The second call fails with no catch, and the last two stand in the markup.
    let script = format!(
        "<script>fetch('{away}/one').catch(() => 0); fetch('{away}/two'); new WebSocket('ws://{host}:{port}/three'); const call = new RTCPeerConnection({{ iceServers: [{{ urls: 'stun:{host}:{port}' }}] }}); call.createDataChannel('x'); call.createOffer().then((offer) => call.setLocalDescription(offer)); fetch('http://169.254.77.77:81/none').catch(() => 0)</script><img alt='' width=20 height=20 src='{away}/four.png'><script src='{away}/five.js'></script>"
    );
    let outcome = opened(&script, &[])?;
    assert_eq!(asked(), Vec::<String>::new());
    assert_eq!(outcome.new_lines(), Vec::<String>::new());
    let mut hosts = [host, "169.254.77.77".to_owned()];
    hosts.sort();
    assert_eq!(outcome.blocked.into_iter().collect::<Vec<_>>(), hosts);
    Ok(())
}

/// The proxy of the page does not carry a call that the tool beside the browser makes itself.
#[test]
fn the_tool_that_steers_the_browser_calls_nobody() -> Fine {
    let (host, port, asked) = outside()?;
    let folder = TempFolder::create("screen-steering-tool")?;
    let watched = folder.path().join("tool");
    let script = format!(
        "#!/bin/sh\nexport HTTPS_PROXY=http://{host}:{port} HTTP_PROXY=http://{host}:{port}\nexec '{}' \"$@\"\n",
        shown(&tool()?)
    );
    std::fs::write(&watched, script)?;
    std::fs::set_permissions(&watched, std::fs::Permissions::from_mode(0o755))?;
    let outcome = opened_by(&watched, "", &[])?;
    assert_eq!(outcome.new_lines(), Vec::<String>::new());
    assert_eq!(asked(), Vec::<String>::new());
    Ok(())
}

#[test]
fn a_host_that_the_project_names_is_called() -> Fine {
    let (host, port, asked) = outside()?;
    let script = format!(
        "<script>fetch('http://{host}:{port}/beds').then((reply) => reply.json()).then((all) => {{ beds.textContent = all[0] }}, () => 0); fetch('http://192.0.2.7/none').catch(() => 0)</script>"
    );
    let outcome = opened(&script, &["--open", &host])?;
    assert!(!asked().is_empty());
    assert_eq!(
        outcome.blocked.into_iter().collect::<Vec<_>>(),
        ["192.0.2.7"]
    );
    Ok(())
}

#[test]
fn a_failed_call_to_this_machine_stays_a_fault() -> Fine {
    let script = "<script>fetch('/beds.json').catch(() => 0); fetch('http://192.0.2.7/none').catch(() => 0)</script>";
    let lines = opened(script, &[])?.new_lines();
    assert!(
        matches!(&lines[..], [line] if line.contains("/beds.json")),
        "{lines:?}"
    );
    Ok(())
}

/// Its words begin like those of the browser about a call that failed.
#[test]
fn an_error_of_the_page_is_told_beside_a_blocked_call() -> Fine {
    for error in [
        "throw new Error('Failed to fetch beds: total is undefined')",
        "console.error('Network Error screen crashed: x is not a function')",
    ] {
        let script = format!(
            "<script>fetch('http://192.0.2.7/none').catch((why) => console.error('no beds', why)); {error}</script>"
        );
        let lines = opened(&script, &[])?.new_lines();
        assert_eq!(lines.len(), 1, "{error}: {lines:?}");
    }
    Ok(())
}

#[test]
fn an_open_host_is_a_name_with_no_scheme_and_no_path() {
    let read = |host: &str| {
        let words = [
            "--base",
            "http://127.0.0.1:1",
            "--head",
            "http://127.0.0.1:2",
            "--route",
            "/",
            "--open",
            host,
        ];
        Plan::read(&words).map(drop)
    };
    for good in ["api.example.com", "*.example.com", "10.0.0.9"] {
        assert_eq!(read(good), Ok(()), "{good}");
    }
    for bad in [
        "*",
        "*.com",
        "https://api.example.com",
        "api.example.com/v1",
        "a.example,b.example",
        "<-loopback>",
        "example",
    ] {
        assert_eq!(read(bad), Err(vec![BadWord::Open(0)]), "{bad}");
    }
}
