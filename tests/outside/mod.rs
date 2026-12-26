//! A server at the address that this machine has in its network, so a call to it leaves the machine for a browser.
use std::io::{Error, Read, Write};
use std::net::{TcpListener, UdpSocket};
use std::sync::{Arc, Mutex, PoisonError};

/// The host, the port, and what has reached the server until now.
pub fn outside() -> Result<(String, u16, impl Fn() -> Vec<String>), Error> {
    let way = UdpSocket::bind("0.0.0.0:0")?;
    // This only asks for the way there and sends nothing.
    way.connect("192.0.2.1:9")?;
    let host = way.local_addr()?.ip().to_string();
    let listener = TcpListener::bind("0.0.0.0:0")?;
    let port = listener.local_addr()?.port();
    let all = Arc::new(Mutex::new(Vec::<String>::new()));
    let kept = Arc::clone(&all);
    let packets = UdpSocket::bind(("0.0.0.0", port))?;
    let told = Arc::clone(&all);
    std::thread::spawn(move || {
        while packets.recv(&mut [0; 4096]).is_ok() {
            told.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push("a packet".to_owned());
        }
    });
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut bytes = [0; 4096];
            let read = stream.read(&mut bytes).unwrap_or_default();
            let asked = bytes[..read].escape_ascii().to_string();
            kept.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(asked);
            let body = "[\"North bed\"]";
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    let asked = move || all.lock().unwrap_or_else(PoisonError::into_inner).clone();
    Ok((host, port, asked))
}
