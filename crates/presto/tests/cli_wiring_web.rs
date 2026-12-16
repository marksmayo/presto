//! `presto test` on the web, run as a user runs it, with real Chrome (PRESTO_WEB=1, as the other
//! web tests): the reports it writes, the failure it saves, a retry, flow variables and shards.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::thread;

fn enabled() -> bool {
    std::env::var_os("PRESTO_WEB").is_some()
}

/// A page that says "Hello World", on a port of its own.
fn page() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    thread::spawn(move || {
        for s in listener.incoming() {
            let Ok(mut s) = s else { continue };
            thread::spawn(move || {
                let mut buf = [0u8; 2048];
                let _ = s.read(&mut buf);
                let body = "<!doctype html><title>t</title><h1>Hello World</h1>";
                let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            });
        }
    });
    port
}

fn flow(dir: &Path, name: &str, port: u16, steps: &str) -> PathBuf {
    let f = dir.join(name);
    std::fs::write(&f, format!("url: http://127.0.0.1:{port}/\n---\n- launchApp\n{steps}")).unwrap();
    f
}

fn presto(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_presto")).args(["--platform", "web"]).args(args).output().unwrap()
}

fn text(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

fn find(dir: &Path, name: &str) -> Option<PathBuf> {
    for e in std::fs::read_dir(dir).ok()?.flatten() {
        let p = e.path();
        if p.is_dir() {
            if let Some(f) = find(&p, name) {
                return Some(f);
            }
        } else if p.file_name().is_some_and(|n| n == name) {
            return Some(p);
        }
    }
    None
}

#[test]
fn each_report_format_is_written_where_asked() {
    if !enabled() {
        return;
    }
    let port = page();
    let d = tempfile::tempdir().unwrap();
    let f = flow(d.path(), "hello.yaml", port, "- assertVisible: Hello World\n");
    let f = f.to_str().unwrap();

    let junit = d.path().join("out").join("r.xml");
    let o = presto(&["test", f, "--format", "junit", "--output", junit.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    assert!(text(&o).contains("Passed") && text(&o).contains("hello ("), "{}", text(&o));
    assert!(std::fs::read_to_string(&junit).unwrap().contains("status=\"SUCCESS\""));

    let html = d.path().join("r.html");
    let o = presto(&["test", f, "--format", "html", "--output", html.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    assert!(std::fs::read_to_string(&html).unwrap().to_lowercase().contains("<html"));

    let json = d.path().join("r.json");
    let o = presto(&["test", f, "--format", "json", "--output", json.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    serde_json::from_str::<serde_json::Value>(&std::fs::read_to_string(&json).unwrap()).unwrap();

    let allure = d.path().join("allure");
    let o = presto(&["test", f, "--format", "allure", "--output", allure.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    let names: Vec<String> = std::fs::read_dir(&allure).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    assert!(names.iter().any(|n| n.ends_with("-result.json")), "{names:?}");

    let none = d.path().join("none.xml");
    let o = presto(&["test", f, "--format", "noop", "--output", none.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    assert!(!none.exists(), "noop writes nothing");

    let o = presto(&["test", f, "--format", "bogus"]);
    assert_eq!(o.status.code(), Some(2), "{}", text(&o));
    assert!(text(&o).contains("--format bogus: use junit, html, json, allure or noop"), "{}", text(&o));
}

#[test]
fn a_failing_flow_exits_one_saves_what_the_screen_showed_and_a_retry_says_so() {
    if !enabled() {
        return;
    }
    let port = page();
    let d = tempfile::tempdir().unwrap();
    let f = flow(d.path(), "nope.yaml", port, "- assertVisible: Not on this page\n");
    let debug = d.path().join("debug");
    let o = presto(&["test", f.to_str().unwrap(), "--find-timeout", "300", "--retries", "1", "--debug-output", debug.to_str().unwrap()]);
    let t = text(&o);
    assert_eq!(o.status.code(), Some(1), "{t}");
    assert!(t.contains("Retrying nope (1 of 1)"), "{t}");
    assert!(t.contains("Failed") && t.contains("nope (") && t.contains("1/1 Flow Failed") && t.contains("Debug output:"), "{t}");
    assert!(find(&debug, "failure.png").is_some(), "a screenshot of the failure under {}", debug.display());
    let screen = std::fs::read_to_string(find(&debug, "screen.txt").expect("the screen at the failure")).unwrap();
    assert!(screen.contains("Hello World"), "{screen}");
}

#[test]
fn flow_variables_from_the_command_line_and_the_shard_reach_the_flow() {
    if !enabled() {
        return;
    }
    let port = page();
    let d = tempfile::tempdir().unwrap();
    // `-e` wins over the file's value, and the shard's number is a variable (as in Maestro).
    let env = d.path().join("vars.env");
    std::fs::write(&env, "WHO=Nobody\n").unwrap();
    let a = flow(d.path(), "a.yaml", port, "- assertVisible: Hello ${WHO}\n");
    let o = presto(&["test", a.to_str().unwrap(), "--env-file", env.to_str().unwrap(), "-e", "WHO=World"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    // Two browsers, one flow each: each is told its shard (1 or 2), which the flow checks.
    let b = flow(d.path(), "b.yaml", port, "- assertTrue: ${MAESTRO_SHARD_ID == '1' || MAESTRO_SHARD_ID == '2'}
- assertVisible: Hello World
");
    let c = flow(d.path(), "c.yaml", port, "- assertTrue: ${MAESTRO_SHARD_ID == '1' || MAESTRO_SHARD_ID == '2'}
- assertVisible: Hello World
");
    let o = presto(&["--device", "chrome,chrome", "test", b.to_str().unwrap(), c.to_str().unwrap(), "--shard-split", "2"]);
    let t = text(&o);
    assert_eq!(o.status.code(), Some(0), "{t}");
    assert!(t.contains("Flow b") && t.contains("Flow c") && t.contains("2/2 Flows Passed"), "{t}");
}
