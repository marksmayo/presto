//! With PRESTO_DEBUG set the device traces each request on stderr, and asks the agent for its
//! settle's workings too. One test in its own binary: the variable is read once, by the first
//! request, for the whole process.

use presto::agent::{read_frame, write_frame, AgentClient};
use presto::android::{AndroidAgent, Display};
use presto::android_device::AndroidDevice;
use presto::device::Device;
use serde_json::{json, Value};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

#[test]
fn a_traced_run_asks_for_the_settles_workings_and_still_gets_every_reply() {
    std::env::set_var("PRESTO_DEBUG", "1");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let seen: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(Vec::new()));
    let log = seen.clone();
    thread::spawn(move || {
        let (mut s, _) = listener.accept().unwrap();
        let _hello = read_frame(&mut s).unwrap();
        while let Ok(req) = read_frame(&mut s) {
            log.lock().unwrap().push(req.clone());
            let reply = match req["op"].as_str() {
                Some("screen") => json!({"ok": true, "seq": 1, "windows": [{"pkg": "com.app", "type": 1}], "nodes": [{"d": 1, "w": 0, "b": [0, 0, 10, 10], "f": 34, "k": "android.widget.TextView", "t": "Row"}]}),
                Some("exec") => json!({"ok": true, "code": 0, "out": "x".repeat(500), "windows": [], "nodes": [], "png": "p"}),
                _ => json!({"ok": true, "seq": 1, "status": 0, "changed": true}),
            };
            if write_frame(&mut s, &reply).is_err() {
                return;
            }
        }
    });
    let client = AgentClient::connect(addr, "t").unwrap();
    let agent = AndroidAgent::stand_in(client, Display { width: 1080, height: 2400, rotation: 0, sdk: 34 });
    let mut d = AndroidDevice::stand_in(agent);
    assert_eq!(d.screen().unwrap().elements.len(), 1);
    let (code, out) = d.exec(&["echo", "x"]).unwrap();
    assert_eq!((code, out.len()), (0, 500));
    d.settle(Duration::from_millis(50), Duration::from_secs(1)).unwrap();
    let settle = seen.lock().unwrap().iter().find(|r| r["op"] == "settle").cloned().unwrap();
    assert_eq!(settle["trace"], true, "the agent is asked for the settle's workings: {settle}");
    // A long request is cut in the trace, between characters and not inside one.
    for n in 0..3 {
        d.input_text(&format!("{}{}", "a".repeat(n), "\u{20ac}".repeat(200))).unwrap();
        d.settle(Duration::from_millis(50), Duration::from_secs(1)).unwrap();
    }
}
