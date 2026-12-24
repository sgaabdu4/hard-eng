use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

const ASKED: Duration = Duration::from_secs(5);
const LONGEST_HEAD: usize = 64 * 1024;

struct Now {
    port: u16,
    next: u64,
    open: HashMap<u64, Pair>,
}

struct Pair {
    ends: [TcpStream; 2],
    /// One side has said all, and the other can still answer.
    is_half: bool,
}

type Shared = Arc<Mutex<Now>>;

/// One address that shows the app of the base until a request to the other address, and then the app of HEAD.
pub(crate) struct Deploy {
    pub(crate) live: String,
    pub(crate) switch: String,
}

impl Deploy {
    /// The threads end with the process, and with it each connection.
    pub(crate) fn between(base: u16, head: u16) -> io::Result<Deploy> {
        let shared = Shared::new(Mutex::new(Now {
            port: base,
            next: 0,
            open: HashMap::new(),
        }));
        let (live, live_at) = listener()?;
        let (switch, switch_at) = listener()?;
        let held = Arc::clone(&shared);
        thread::Builder::new().spawn(move || {
            for client in live.incoming().flatten() {
                let _ = join(client, &held);
            }
        })?;
        thread::Builder::new().spawn(move || {
            for asked in switch.incoming().flatten() {
                let _ = deploy(asked, head, &shared);
            }
        })?;
        Ok(Deploy {
            live: format!("http://{live_at}"),
            switch: format!("http://{switch_at}/"),
        })
    }
}

fn listener() -> io::Result<(TcpListener, SocketAddr)> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let at = listener.local_addr()?;
    Ok((listener, at))
}

fn now(shared: &Shared) -> MutexGuard<'_, Now> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

fn join(client: TcpStream, shared: &Shared) -> io::Result<()> {
    let mut now = now(shared);
    let app = TcpStream::connect((Ipv4Addr::LOCALHOST, now.port))?;
    let id = now.next;
    now.next += 1;
    let ways = [
        (client.try_clone()?, app.try_clone()?),
        (app.try_clone()?, client.try_clone()?),
    ];
    let pair = Pair {
        ends: [client, app],
        is_half: false,
    };
    now.open.insert(id, pair);
    for (from, to) in ways {
        let shared = Arc::clone(shared);
        thread::Builder::new().spawn(move || pass(from, to, id, &shared))?;
    }
    Ok(())
}

fn pass(mut from: TcpStream, mut to: TcpStream, id: u64, shared: &Shared) {
    let is_whole = io::copy(&mut from, &mut to).is_ok() && to.shutdown(Shutdown::Write).is_ok();
    let mut now = now(shared);
    if let Some(pair) = now.open.get_mut(&id)
        && is_whole
        && !pair.is_half
    {
        pair.is_half = true;
    } else if let Some(pair) = now.open.remove(&id) {
        close(&pair.ends);
    }
}

fn close(ends: &[TcpStream]) {
    for end in ends {
        let _ = end.shutdown(Shutdown::Both);
    }
}

fn deploy(mut asked: TcpStream, head: u16, shared: &Shared) -> io::Result<()> {
    asked.set_read_timeout(Some(ASKED))?;
    let mut text: Vec<u8> = Vec::new();
    let mut part = [0; 4096];
    while !text.windows(4).any(|end| end == b"\r\n\r\n") {
        let count = asked.read(&mut part)?;
        if count == 0 || text.len() > LONGEST_HEAD {
            return Ok(());
        }
        text.extend(part.iter().take(count));
    }
    let mut now = now(shared);
    now.port = head;
    for (_, pair) in now.open.drain() {
        close(&pair.ends);
    }
    drop(now);
    asked.write_all(b"HTTP/1.1 200 OK\r\ncontent-type: text/plain\r\ncontent-length: 27\r\nconnection: close\r\naccess-control-allow-origin: *\r\n\r\nThe new version is deployed")
}
