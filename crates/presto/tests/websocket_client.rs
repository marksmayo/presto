//! The WebSocket client against a server written here, on a local port: what it does with an
//! upgrade that is cut short, a connection that closes or stays quiet, and frames a browser
//! sends that a plain text message is not.

use presto::websocket::WebSocket;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc;
use std::time::Duration;

/// A server on a free port that reads the upgrade request, then runs `serve` on the connection.
/// Hands back the URL and a sender: the server's connection is held open until it is sent to
/// (or dropped).
fn server(serve: impl FnOnce(&mut TcpStream) + Send + 'static) -> (String, mpsc::Sender<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("ws://{}/devtools/browser/x", listener.local_addr().unwrap());
    let (release, held) = mpsc::channel::<()>();
    std::thread::spawn(move || {
        let (mut s, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(s.try_clone().unwrap());
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line).unwrap() == 0 || line == "\r\n" {
                break;
            }
        }
        serve(&mut s);
        let _ = held.recv();
    });
    (url, release)
}

const UPGRADED: &[u8] = b"HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\r\n";

#[test]
fn an_upgrade_cut_off_in_its_headers_is_an_error_saying_so() {
    let (url, release) = server(|s| {
        s.write_all(b"HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\n").unwrap();
        // Closed here, before the blank line that ends the headers.
        s.shutdown(std::net::Shutdown::Both).unwrap();
    });
    let e = WebSocket::connect(&url).err().expect("no upgrade").to_string();
    assert_eq!(e, "the connection closed during the upgrade");
    drop(release);
}

#[test]
fn a_connection_the_browser_closed_is_said_so_by_a_wait_for_a_message() {
    let (url, release) = server(|s| {
        s.write_all(UPGRADED).unwrap();
        s.shutdown(std::net::Shutdown::Both).unwrap();
    });
    let mut ws = WebSocket::connect(&url).unwrap();
    let e = ws.recv_text_within(Duration::from_secs(5)).unwrap_err().to_string();
    assert_eq!(e, "the browser closed the connection");
    drop(release);
}

#[test]
fn a_wait_for_a_message_that_does_not_come_in_time_is_none_not_an_error() {
    let (url, release) = server(|s| s.write_all(UPGRADED).unwrap());
    let mut ws = WebSocket::connect(&url).unwrap();
    assert_eq!(ws.recv_text_within(Duration::from_millis(30)).unwrap(), None);
    // The server is let go: it held the connection open until now.
    release.send(()).unwrap();
}

#[test]
fn a_binary_frame_is_skipped_and_a_masked_text_frame_is_unmasked() {
    let (url, release) = server(|s| {
        s.write_all(UPGRADED).unwrap();
        // A binary frame (the protocol sends none), then a masked "hello".
        s.write_all(&[0x82, 0x02, 0xde, 0xad]).unwrap();
        let key = [0x01u8, 0x02, 0x03, 0x04];
        let masked: Vec<u8> = b"hello".iter().enumerate().map(|(i, b)| b ^ key[i % 4]).collect();
        let mut frame = vec![0x81, 0x80 | 5];
        frame.extend_from_slice(&key);
        frame.extend_from_slice(&masked);
        s.write_all(&frame).unwrap();
    });
    let mut ws = WebSocket::connect(&url).unwrap();
    assert_eq!(ws.recv_text().unwrap(), "hello");
    drop(release);
}
