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

#[test]
fn a_module_named_with_a_dot_and_no_extension_is_found() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("login.page.js"), "module.exports = { title: 'page' }").unwrap();
    std::fs::write(dir.path().join("login.js"), "module.exports = { title: 'wrong' }").unwrap();
    let js = Js::new("android");
    js.set_module_dirs(vec![dir.path().to_path_buf()]);
    js.run_script("output.t = require('./login.page').title", &[]).unwrap();
    assert_eq!(js.expand("${output.t}").unwrap(), "page");
}

#[test]
fn a_form_file_whose_name_holds_curls_own_marks_is_sent_whole() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a;type=x,b.txt"), "odd name").unwrap();
    let (port, server) = capture_one_request();
    let js = Js::new("android");
    js.set_var("FILE", &dir.path().join("a;type=x,b.txt").to_string_lossy().replace('\\', "/"));
    js.run_script(&format!("output.r = http.post('http://127.0.0.1:{port}/f', {{ multipartForm: {{ doc: {{ filePath: FILE, mediaType: 'text/plain' }} }} }});"), &[]).unwrap();
    assert_eq!(js.expand("${output.r.status}").unwrap(), "200", "curl read the file");
    let req = server.join().unwrap();
    assert!(req.contains("odd name") && req.contains("text/plain"), "{req}");
}

#[test]
fn a_module_that_throws_as_it_loads_is_loaded_again_by_the_next_require() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("flaky.js"),
        "exports.half = 1; output.tries = (output.tries || 0) + 1; if (output.tries < 2) throw new Error('not yet'); exports.ready = 'yes';",
    )
    .unwrap();
    let js = Js::new("android");
    js.set_module_dirs(vec![dir.path().to_path_buf()]);
    let e = js.run_script("require('./flaky')", &[]).unwrap_err();
    assert!(format!("{e:#}").contains("not yet"), "{e:#}");
    // As a `retry` runs it again: not the exports the first try left half filled.
    js.run_script("output.ready = require('./flaky').ready", &[]).unwrap();
    assert_eq!(js.expand("${output.ready} ${output.tries}").unwrap(), "yes 2");
    // One that loaded is loaded once.
    js.run_script("require('./flaky')", &[]).unwrap();
    assert_eq!(js.expand("${output.tries}").unwrap(), "2");
}

/// A server that sends /login to /home, where only GET and HEAD are let in: its port, and the
/// requests it was sent ("POST /login").
fn redirecting_server() -> (u16, std::sync::Arc<std::sync::Mutex<Vec<String>>>) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let log = seen.clone();
    std::thread::spawn(move || {
        for s in listener.incoming() {
            let mut s = s.unwrap();
            s.set_read_timeout(Some(std::time::Duration::from_millis(300))).unwrap();
            let mut got = Vec::new();
            let mut buf = [0u8; 4096];
            while !String::from_utf8_lossy(&got).contains("\r\n\r\n") {
                match s.read(&mut buf) {
                    Ok(n) if n > 0 => got.extend_from_slice(&buf[..n]),
                    _ => break,
                }
            }
            let text = String::from_utf8_lossy(&got).to_string();
            let first = text.lines().next().unwrap_or_default().trim_end_matches(" HTTP/1.1").to_string();
            let form = text.to_ascii_lowercase().contains("content-type: application/x-www-form-urlencoded");
            log.lock().unwrap().push(format!("{first}{}", if form { " as a form" } else { "" }));
            let answer = match first.as_str() {
                f if f.ends_with(" /login") => "302 Found\r\nLocation: /home\r\nContent-Length: 0",
                "GET /home" | "HEAD /home" => "200 OK\r\nContent-Length: 4",
                _ => "405 Method Not Allowed\r\nContent-Length: 0",
            };
            let body = if first == "GET /home" { "home" } else { "" };
            let _ = write!(s, "HTTP/1.1 {answer}\r\nConnection: close\r\n\r\n{body}");
        }
    });
    (port, seen)
}

#[test]
fn a_post_that_is_redirected_gets_the_page_it_is_sent_to() {
    let (port, seen) = redirecting_server();
    let js = Js::new("android");
    for opts in ["{ body: { user: 'a' } }", "{ multipartForm: { user: 'a' } }", "{}"] {
        js.run_script(&format!("output.r = http.post('http://127.0.0.1:{port}/login', {opts});"), &[]).unwrap();
        assert_eq!(js.expand("${output.r.status} ${output.r.body}").unwrap(), "200 home", "{opts}");
        let sent: Vec<String> = seen.lock().unwrap().drain(..).collect();
        assert_eq!(sent.len(), 2, "{sent:?}");
        assert!(sent[0].starts_with("POST /login") && sent[1] == "GET /home", "{opts}: {sent:?}");
        // With no body there is no form to name.
        assert!(opts != "{}" || sent[0] == "POST /login", "{sent:?}");
    }
}

#[test]
fn a_head_request_is_answered_without_a_body_to_wait_for() {
    let (port, seen) = redirecting_server();
    let js = Js::new("android");
    js.run_script(&format!("output.r = http.request('http://127.0.0.1:{port}/home', {{ method: 'HEAD' }});"), &[]).unwrap();
    assert_eq!(js.expand("${output.r.ok} ${output.r.status} [${output.r.body}] ${output.r.error}").unwrap(), "true 200 [] null");
    assert_eq!(*seen.lock().unwrap(), ["HEAD /home"]);
}

#[test]
fn another_method_and_a_get_with_a_body_are_sent_as_named() {
    for (call, first) in [
        ("http.put(URL, { body: 'x' })", "PUT /p "),
        ("http.delete(URL)", "DELETE /p "),
        ("http.request(URL, { method: 'GET', body: 'x' })", "GET /p "),
    ] {
        let (port, server) = capture_one_request();
        let js = Js::new("android");
        js.set_var("URL", &format!("http://127.0.0.1:{port}/p"));
        js.run_script(&format!("output.r = {call};"), &[]).unwrap();
        assert_eq!(js.expand("${output.r.status}").unwrap(), "200", "{call}");
        let req = server.join().unwrap();
        assert!(req.starts_with(first), "{call}: {req}");
        assert_eq!(req.ends_with("\r\n\r\nx"), call.contains("body"), "{call}: {req}");
    }
}
