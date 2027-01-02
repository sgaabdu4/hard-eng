//! The app of the screen tests, and the tool and browser that open it.
use hard_eng::tools;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::Arc;

pub struct Reply {
    pub status: &'static str,
    /// Whole header lines, each with its line end.
    pub headers: String,
    pub body: String,
}

impl Reply {
    pub fn ok(body: &str) -> Self {
        Self {
            status: "200 OK",
            headers: String::new(),
            body: body.into(),
        }
    }

    pub fn none() -> Self {
        Self {
            status: "404 Not Found",
            headers: String::new(),
            body: "none".into(),
        }
    }
}

/// An app of this test. It lives until the test ends.
pub fn serve(
    reply: impl Fn(&str) -> Reply + Send + Sync + 'static,
) -> Result<String, std::io::Error> {
    serve_asked(move |path, _| reply(path))
}

/// An app whose reply also sees the header lines of the request.
pub fn serve_asked(
    reply: impl Fn(&str, &str) -> Reply + Send + Sync + 'static,
) -> Result<String, std::io::Error> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let origin = format!("http://{}", listener.local_addr()?);
    let reply = Arc::new(reply);
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let reply = Arc::clone(&reply);
            std::thread::spawn(move || answer(stream, reply.as_ref()));
        }
    });
    Ok(origin)
}

fn answer(
    mut stream: TcpStream,
    reply: &dyn Fn(&str, &str) -> Reply,
) -> Result<(), std::io::Error> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut first = String::new();
    reader.read_line(&mut first)?;
    let mut heads = String::new();
    let mut line = String::new();
    while reader.read_line(&mut line)? > 2 {
        heads.push_str(&line);
        line.clear();
    }
    let path = first.split(' ').nth(1).unwrap_or_default();
    let kind = match path.rsplit_once('.') {
        Some((_, "js")) => "text/javascript",
        Some((_, "css")) => "text/css",
        Some((_, "svg")) => "image/svg+xml",
        Some((_, "txt")) => "text/plain",
        Some((_, "json")) => "application/json",
        _ => "text/html",
    };
    let Reply {
        status,
        headers,
        body,
    } = reply(path, &heads);
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {kind}; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n{headers}\r\n{body}",
        body.len()
    )
}

pub fn data_home() -> Result<PathBuf, Box<dyn std::error::Error>> {
    Ok(match std::env::var_os("HARD_ENG_TEST_DATA_HOME") {
        Some(home) => PathBuf::from(home).join("hard-eng"),
        None => tools::data_dir_from_env()?,
    })
}

pub fn tool() -> Result<PathBuf, Box<dyn std::error::Error>> {
    let platform = tools::platform().ok_or("no platform")?;
    let lock = tools::embedded_lock()?;
    Ok(tools::binary_path(
        &lock,
        "agent-browser",
        platform,
        &data_home()?,
    )?)
}

/// A browser for a machine where the tool finds none that starts.
pub fn browser() -> Result<Vec<String>, String> {
    match std::env::var("HARD_ENG_TEST_BROWSER") {
        Ok(file) => Ok(vec!["--browser".into(), file]),
        Err(std::env::VarError::NotPresent) => Ok(vec![]),
        Err(error) => Err(error.to_string()),
    }
}
