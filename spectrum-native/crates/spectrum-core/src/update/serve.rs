//! Tests: a stand-in for GitHub's release downloads. Serves `files` by path (404 otherwise), honours
//! `Range: bytes=N-` with 206 unless `ranges` is false, and records each request's head.

use std::collections::HashMap;
use std::io::{Read as _, Write as _};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

pub(crate) type Heads = Arc<Mutex<Vec<String>>>;

pub(crate) fn serve(files: HashMap<String, Vec<u8>>, ranges: bool) -> (String, Heads) {
    let heads: Heads = Arc::default();
    let seen = heads.clone();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut head = Vec::new();
            let mut byte = [0u8; 1];
            while !head.ends_with(b"\r\n\r\n") && stream.read(&mut byte).unwrap_or(0) == 1 {
                head.push(byte[0]);
            }
            let head = String::from_utf8_lossy(&head).into_owned();
            seen.lock().unwrap().push(head.clone());
            let path = head.split(' ').nth(1).unwrap_or("").to_owned();
            let from = head
                .lines()
                .find_map(|l| {
                    l.to_ascii_lowercase()
                        .strip_prefix("range: bytes=")
                        .map(str::to_owned)
                })
                .and_then(|r| r.trim_end_matches('-').parse::<usize>().ok())
                .filter(|_| ranges);
            let (status, body) = match files.get(&path) {
                None => ("404 Not Found", Vec::new()),
                Some(body) => match from {
                    Some(n) if n < body.len() => ("206 Partial Content", body[n..].to_vec()),
                    Some(_) => ("416 Range Not Satisfiable", Vec::new()),
                    None => ("200 OK", body.clone()),
                },
            };
            let _ = write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(&body);
        }
    });
    (format!("http://127.0.0.1:{port}"), heads)
}

pub(crate) fn run<F: std::future::Future>(f: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(f)
}
