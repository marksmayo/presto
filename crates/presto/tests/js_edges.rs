//! Scripts and `${...}` expressions: values set after the engine started, quotes around braces,
//! and what `http` sends.

use presto::js::Js;
use std::io::{Read, Write};

#[test]
fn a_variable_set_after_the_engine_started_is_the_one_an_expression_reads() {
    let js = Js::new("android");
    assert_eq!(js.expand("${1 + 1}").unwrap(), "2");
    assert!(js.started());
    js.set_var("LATE", "one");
    assert_eq!(js.expand("${LATE}").unwrap(), "one");
    js.set_var("LATE", "two");
    assert_eq!(js.expand("${LATE}").unwrap(), "two");
}

#[test]
fn copied_text_set_after_the_engine_started_replaces_the_earlier() {
    let js = Js::new("android");
    js.set_copied_text("first");
    assert_eq!(js.expand("${maestro.copiedText}").unwrap(), "first");
    js.set_copied_text("second");
    assert_eq!(js.expand("${maestro.copiedText}").unwrap(), "second");
}

#[test]
fn true_and_false_are_conditions_without_an_engine() {
    let js = Js::new("android");
    assert!(js.truthy(" true ").unwrap());
    assert!(!js.truthy("false").unwrap());
    assert!(!js.started());
}

#[test]
fn a_brace_inside_a_quoted_string_does_not_end_the_expression() {
    let js = Js::new("android");
    assert_eq!(js.expand("a ${'}'} b").unwrap(), "a } b");
    assert_eq!(js.expand("a ${\"}\"} b").unwrap(), "a } b");
    assert_eq!(js.expand("a ${`}`} b").unwrap(), "a } b");
    // An escaped quote does not end the string either.
    assert_eq!(js.expand("${'it\\'s }'} ok").unwrap(), "it's } ok");
    // Braces nest.
    assert_eq!(js.expand("${({a: 1}).a} one").unwrap(), "1 one");
}

#[test]
fn http_is_for_http_and_https_only_and_a_failed_curl_says_so() {
    let js = Js::new("android");
    js.run_script("output.ftp = http.get('ftp://example.com/x');", &[]).unwrap();
    assert_eq!(js.expand("${output.ftp.ok} ${output.ftp.status} ${output.ftp.error}").unwrap(), "false 0 only http and https URLs");
    // Nothing listens on the port: curl fails, and so does the call.
    let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    js.run_script(&format!("output.down = http.get('http://127.0.0.1:{closed}/');"), &[]).unwrap();
    assert_eq!(js.expand("${output.down.ok} ${output.down.status} ${output.down.error}").unwrap(), "false 0 curl failed");
}

#[test]
fn a_body_that_starts_with_at_is_sent_as_text_not_read_from_a_file() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("secret.txt"), "TOPSECRET").unwrap();
    let (port, server) = capture_one_request();
    let js = Js::new("android");
    js.set_var("FILE", &dir.path().join("secret.txt").to_string_lossy().replace('\\', "/"));
    js.run_script(&format!("output.r = http.post('http://127.0.0.1:{port}/p', {{ body: '@' + FILE }});"), &[]).unwrap();
    let req = server.join().unwrap();
    assert!(req.contains("secret.txt") && !req.contains("TOPSECRET"), "{req}");
}

/// A one-request HTTP server: returns the raw request it received.
fn capture_one_request() -> (u16, std::thread::JoinHandle<String>) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let handle = std::thread::spawn(move || {
        let (mut s, _) = listener.accept().unwrap();
        s.set_read_timeout(Some(std::time::Duration::from_millis(500))).unwrap();
        let mut got = Vec::new();
        let mut buf = [0u8; 8192];
        while let Ok(n) = s.read(&mut buf) {
            if n == 0 {
                break;
            }
            got.extend_from_slice(&buf[..n]);
            let text = String::from_utf8_lossy(&got);
            if let Some(head) = text.find("\r\n\r\n") {
                let len = text[..head].lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap_or(0))).unwrap_or(0);
                if got.len() >= head + 4 + len {
                    break;
                }
            }
        }
        let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok");
        String::from_utf8_lossy(&got).to_string()
    });
    (port, handle)
}

#[test]
fn http_sends_its_headers_and_body_and_the_form_values_that_are_text() {
    let (port, server) = capture_one_request();
    let js = Js::new("android");
    js.run_script(&format!("output.r = http.post('http://127.0.0.1:{port}/p', {{ headers: {{ 'X-Test': 'yes', 'X-N': 5 }}, body: {{ a: 1 }} }});"), &[]).unwrap();
    assert_eq!(js.expand("${output.r.status} ${output.r.body}").unwrap(), "200 ok");
    let req = server.join().unwrap();
    assert!(req.starts_with("POST /p "), "{req}");
    assert!(req.contains("X-Test: yes") && req.contains("X-N: 5"), "{req}");
    assert!(req.ends_with("{\"a\":1}"), "{req}");
}

#[test]
fn a_form_value_that_looks_like_a_file_is_text_and_a_file_without_a_type_is_sent_untyped() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("note.txt"), "hello file").unwrap();
    let (port, server) = capture_one_request();
    let js = Js::new("android");
    js.set_var("FILE", &dir.path().join("note.txt").to_string_lossy().replace('\\', "/"));
    js.run_script(&format!("output.r = http.post('http://127.0.0.1:{port}/f', {{ multipartForm: {{ note: '@not-a-file', count: 3, doc: {{ filePath: FILE }} }} }});"), &[]).unwrap();
    let req = server.join().unwrap();
    assert!(req.contains("name=\"note\"") && req.contains("@not-a-file"), "{req}");
    assert!(req.contains("name=\"count\"") && req.contains("\r\n3\r\n"), "{req}");
    assert!(req.contains("name=\"doc\"; filename=\"note.txt\"") && req.contains("hello file"), "{req}");
}

#[test]
fn a_read_only_global_set_as_a_variable_is_left_alone_before_and_after_the_engine_started() {
    for name in ["undefined", "NaN", "Infinity"] {
        let before = Js::new("android");
        before.set_var(name, "1");
        assert_eq!(before.expand(&format!("${{{name}}}")).unwrap(), name);
        let after = Js::new("android");
        after.expand("${1}").unwrap();
        after.set_var(name, "1");
        assert_eq!(after.expand(&format!("${{{name}}}")).unwrap(), name);
        after.set_var("ok", "fine");
        assert_eq!(after.expand("${ok}").unwrap(), "fine");
    }
}

#[test]
fn copied_text_is_ignored_when_a_script_replaced_maestro() {
    let js = Js::new("android");
    js.run_script("maestro = 1", &[]).unwrap();
    js.set_copied_text("text");
    assert_eq!(js.expand("${maestro}").unwrap(), "1");
}

#[test]
fn copied_text_set_before_the_engine_started_is_there_when_it_starts() {
    let js = Js::new("android");
    js.set_copied_text("early");
    assert!(!js.started());
    assert_eq!(js.expand("${maestro.copiedText}").unwrap(), "early");
}
