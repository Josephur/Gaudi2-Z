//! Built-in zero-dependency HTTP/1.1 server for the live CPU-Z web interface (`--web`).

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use crate::discover::{BootCache, collect_host_snapshot_with_cache};
use crate::feedback_web::{Feedback, Headers};
use crate::json::serialize_host_snapshot;
use crate::render_html::render_cpuz_html;

pub fn serve_web(bind_addr: &str, device_filter: Option<String>) -> io::Result<()> {
    let listener = TcpListener::bind(bind_addr)?;
    let actual = listener.local_addr()?;
    eprintln!("gaudi2-z web interface listening on http://{actual}/");
    eprintln!("  Endpoints:  /  (CPU-Z UI)   |   /api/snapshot  (live JSON)   |   /api/health");
    eprintln!("  Press Ctrl-C to stop.");

    let filter = Arc::new(device_filter);
    let cache = Arc::new(BootCache::new());
    let feedback = Arc::new(Feedback::default());
    for incoming in listener.incoming() {
        let Ok(stream) = incoming else {
            continue;
        };
        let filter_cloned = Arc::clone(&filter);
        let cache_cloned = Arc::clone(&cache);
        let feedback = Arc::clone(&feedback);
        thread::spawn(move || {
            let _ = handle_client(
                stream,
                actual,
                filter_cloned.as_deref(),
                &cache_cloned,
                &feedback,
            );
        });
    }
    Ok(())
}

fn handle_client(
    mut stream: TcpStream,
    listener: std::net::SocketAddr,
    device_filter: Option<&str>,
    cache: &BootCache,
    feedback: &Feedback,
) -> io::Result<()> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));

    let mut reader = BufReader::new(stream.try_clone()?).take(64 * 1024);
    let mut req_line = String::new();
    if reader.read_line(&mut req_line)? == 0 {
        return Ok(());
    }
    let mut lines = Vec::new();
    loop {
        let mut header_line = String::new();
        let n = reader.read_line(&mut header_line)?;
        if n == 0 || lines.len() >= 64 {
            return Ok(());
        }
        if header_line == "\r\n" || header_line == "\n" {
            break;
        }
        lines.push(header_line);
    }
    let headers = Headers::parse(listener, &lines);
    let mut parts = req_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let raw_target = parts.next().unwrap_or("/");
    if method == "POST" && raw_target.starts_with("/api/feedback/") {
        let (status, body) = headers
            .and_then(|h| feedback.action(h, &raw_target["/api/feedback/".len()..]))
            .unwrap_or_else(|| ("403 Forbidden", "{}".to_string()));
        return write_response(
            &mut stream,
            status,
            "application/json",
            body.as_bytes(),
            false,
        );
    }
    if method != "GET" && method != "HEAD" {
        return write_response(
            &mut stream,
            "405 Method Not Allowed",
            "text/plain; charset=utf-8",
            b"Method Not Allowed\n",
            method == "HEAD",
        );
    }

    let (path, query) = match raw_target.split_once('?') {
        Some((p, q)) => (p, Some(q)),
        None => (raw_target, None),
    };

    let req_filter = query
        .and_then(|q| {
            q.split('&')
                .find_map(|pair| pair.strip_prefix("device="))
                .filter(|v| !v.is_empty())
        })
        .or(device_filter);

    let force_full = query
        .map(|q| {
            q.split('&')
                .any(|pair| pair == "full=1" || pair == "full=true")
        })
        .unwrap_or(false);
    if force_full {
        cache.clear();
    }

    match path {
        "/" | "/index.html" => {
            let snap = collect_host_snapshot_with_cache(req_filter, Some(cache));
            let mut html = render_cpuz_html(&snap, true);
            if method == "GET" {
                if let Some(headers) = headers {
                    feedback.attach(&mut html, headers.host, &snap, req_filter, Some(cache));
                }
            }
            write_response(
                &mut stream,
                "200 OK",
                "text/html; charset=utf-8",
                html.as_bytes(),
                method == "HEAD",
            )
        }
        "/api/snapshot" => {
            let snap = collect_host_snapshot_with_cache(req_filter, Some(cache));
            let body = serialize_host_snapshot(&snap);
            write_response(
                &mut stream,
                "200 OK",
                "application/json; charset=utf-8",
                body.as_bytes(),
                method == "HEAD",
            )
        }
        "/api/health" => write_response(
            &mut stream,
            "200 OK",
            "application/json; charset=utf-8",
            b"{\"ok\":true,\"tool\":\"gaudi2-z\"}\n",
            method == "HEAD",
        ),
        _ => write_response(
            &mut stream,
            "404 Not Found",
            "text/plain; charset=utf-8",
            b"Not Found\n",
            method == "HEAD",
        ),
    }
}

fn write_response(
    stream: &mut TcpStream,
    status: &str,
    content_type: &str,
    body: &[u8],
    head_only: bool,
) -> io::Result<()> {
    let header = format!(
        "HTTP/1.1 {status}\r\n\
         Content-Type: {content_type}\r\n\
         Content-Length: {}\r\n\
         Cache-Control: no-store\r\n\
         X-Content-Type-Options: nosniff\r\n\
         Connection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(header.as_bytes())?;
    if !head_only {
        stream.write_all(body)?;
    }
    stream.flush()
}
