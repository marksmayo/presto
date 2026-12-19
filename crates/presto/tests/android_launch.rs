//! The agent's ready line gives the host its token, against a fake adb server. One test in its
//! own binary: it sets ADB_SERVER_SOCKET for the process.

use std::io::{Read, Write};
use std::net::TcpListener;

/// A fake adb server for one shell: it answers with `stdout` as shell protocol packets (id 1),
/// then waits for the client to go. Returns the shell command it was asked to run.
fn serve(stdout: String) -> (u16, std::thread::JoinHandle<String>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let h = std::thread::spawn(move || {
        let (mut s, _) = l.accept().unwrap();
        let mut asked = String::new();
        for _ in 0..2 {
            let mut len = [0u8; 4];
            s.read_exact(&mut len).unwrap();
            let mut req = vec![0u8; usize::from_str_radix(std::str::from_utf8(&len).unwrap(), 16).unwrap()];
            s.read_exact(&mut req).unwrap();
            asked = String::from_utf8(req).unwrap();
            s.write_all(b"OKAY").unwrap();
        }
        s.write_all(stdout.as_bytes()).unwrap();
        // Bounded: a host that never lets go of the shell fails the test, it does not hang it.
        s.set_read_timeout(Some(std::time::Duration::from_secs(10))).unwrap();
        let _ = std::io::copy(&mut s, &mut std::io::sink());
        asked
    });
    (port, h)
}

fn launch(stdout: &str) -> (anyhow::Result<Option<(presto::android::Display, String)>>, String) {
    let (port, server) = serve(stdout.to_string());
    std::env::set_var("ADB_SERVER_SOCKET", format!("tcp:127.0.0.1:{port}"));
    let script = presto::android::agent_start_script("/data/local/tmp/presto-agent-1.jar", "", true);
    let got = presto::android::launch_ready(&presto::android::Adb::new("emulator-5554"), &script);
    (got, server.join().unwrap())
}

#[test]
fn the_host_takes_the_agents_token_from_its_ready_line() {
    let t = "0123456789abcdef0123456789abcdef";
    let (got, asked) = launch(&format!("listening on 127.0.0.1:7999 token={t} {{\"width\":1080,\"height\":2400,\"rotation\":0,\"sdk\":34}}\n"));
    let (display, token) = got.unwrap().unwrap();
    assert_eq!((display.width, display.height, display.sdk, token.as_str()), (1080, 2400, 34, t));
    // What the device's shell was asked to run has no token in it.
    assert!(!asked.contains(t) && !asked.contains("token"), "{asked}");

    // A ready line with no token: the agent cannot be reached.
    let (got, _) = launch("listening on 127.0.0.1:7999 {}\n");
    assert!(got.unwrap_err().to_string().contains("token"));

    // A jar that is not on the device yet.
    let (got, _) = launch("missing\n");
    assert!(got.unwrap().is_none());
}
