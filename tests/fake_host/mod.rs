use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

const HOLD: Duration = Duration::from_secs(10);

#[derive(Debug, Clone)]
pub struct Seen {
    pub target: String,
    pub authorization: Option<String>,
    pub request: String,
}

impl Seen {
    pub fn header(&self, name: &str) -> Option<String> {
        self.request
            .lines()
            .skip(1)
            .filter_map(|line| line.split_once(':'))
            .find(|(given, _)| given.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.trim().to_owned())
    }
}

pub struct Reply {
    pub status: u16,
    pub location: Option<String>,
    pub body: Vec<u8>,
    pub links: Vec<String>,
    pub pause: Duration,
    pub stall: Duration,
    pub short: bool,
    pub silent: bool,
    pub release: Option<Receiver<()>>,
}

impl Reply {
    pub fn json(value: &serde_json::Value) -> Reply {
        Reply {
            status: 200,
            location: None,
            body: value.to_string().into_bytes(),
            links: Vec::new(),
            pause: Duration::ZERO,
            stall: Duration::ZERO,
            short: false,
            silent: false,
            release: None,
        }
    }

    pub fn bytes(body: Vec<u8>) -> Reply {
        Reply {
            status: 200,
            location: None,
            body,
            links: Vec::new(),
            pause: Duration::ZERO,
            stall: Duration::ZERO,
            short: false,
            silent: false,
            release: None,
        }
    }

    pub fn redirect(to: String) -> Reply {
        Reply {
            status: 302,
            location: Some(to),
            body: Vec::new(),
            links: Vec::new(),
            pause: Duration::ZERO,
            stall: Duration::ZERO,
            short: false,
            silent: false,
            release: None,
        }
    }

    pub fn missing() -> Reply {
        Reply {
            status: 404,
            location: None,
            body: b"{}".to_vec(),
            links: Vec::new(),
            pause: Duration::ZERO,
            stall: Duration::ZERO,
            short: false,
            silent: false,
            release: None,
        }
    }
}

pub struct Fake {
    pub port: u16,
    pub seen: Arc<Mutex<Vec<Seen>>>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Fake {
    pub fn address(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    pub fn targets(&self) -> Vec<Seen> {
        self.seen
            .lock()
            .map(|seen| seen.clone())
            .unwrap_or_default()
    }
}

impl Drop for Fake {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        // Ends the wait of the accept.
        let _ = TcpStream::connect(("127.0.0.1", self.port));
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

pub fn serve(handler: impl Fn(&Seen, u16) -> Reply + Send + 'static) -> std::io::Result<Fake> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let port = listener.local_addr()?.port();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let stop = Arc::new(AtomicBool::new(false));
    let thread = {
        let seen = Arc::clone(&seen);
        let stop = Arc::clone(&stop);
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                if stop.load(Ordering::SeqCst) {
                    break;
                }
                match stream {
                    Ok(stream) => answer(stream, &handler, port, &seen),
                    Err(_) => std::thread::sleep(Duration::from_millis(5)),
                }
            }
        })
    };
    Ok(Fake {
        port,
        seen,
        stop,
        thread: Some(thread),
    })
}

fn is_whole(request: &[u8]) -> bool {
    let Some(end) = request.windows(4).position(|window| window == b"\r\n\r\n") else {
        return false;
    };
    let stated = String::from_utf8(request[..end].to_vec())
        .ok()
        .and_then(|head| {
            head.lines()
                .filter_map(|line| line.split_once(':'))
                .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
                .and_then(|(_, value)| value.trim().parse::<usize>().ok())
        });
    request.len() >= end + 4 + stated.unwrap_or(0)
}

fn answer(
    mut stream: TcpStream,
    handler: &impl Fn(&Seen, u16) -> Reply,
    port: u16,
    seen: &Arc<Mutex<Vec<Seen>>>,
) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let mut request = Vec::new();
    let mut chunk = [0u8; 1024];
    while !is_whole(&request) {
        match stream.read(&mut chunk) {
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Ok(0) | Err(_) => break,
            Ok(count) => request.extend_from_slice(&chunk[..count]),
        }
    }
    let text = String::from_utf8(request)
        .unwrap_or_else(|bad| bad.into_bytes().escape_ascii().to_string());
    let target = text
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .unwrap_or("")
        .to_owned();
    let mut call = Seen {
        target,
        authorization: None,
        request: text,
    };
    call.authorization = call.header("authorization");
    if let Ok(mut log) = seen.lock() {
        log.push(call.clone());
    }
    let reply = handler(&call, port);
    std::thread::sleep(reply.pause);
    if reply.silent {
        return;
    }
    let stated = reply.body.len() + if reply.short { 16 } else { 0 };
    let mut head = format!(
        "HTTP/1.1 {} X\r\nContent-Length: {stated}\r\nConnection: close\r\nContent-Type: application/json\r\n",
        reply.status,
    );
    if let Some(location) = &reply.location {
        head.push_str(&format!("Location: {location}\r\n"));
    }
    for link in &reply.links {
        head.push_str(&format!("Link: {link}\r\n"));
    }
    head.push_str("\r\n");
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.flush();
    std::thread::sleep(reply.stall);
    if let Some(release) = &reply.release
        && let Err(RecvTimeoutError::Timeout) = release.recv_timeout(HOLD)
    {
        return;
    }
    let _ = stream.write_all(&reply.body);
}
