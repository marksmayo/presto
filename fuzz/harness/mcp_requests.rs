//! A JSON-RPC message sent to `presto mcp` by the AI agent on the other end of its stdio.

use presto::mcp::McpServer;
use presto::testing::{node, FakeDevice, FakeScreen};
use serde_json::Value;

fn server(allow_control: bool) -> McpServer {
    McpServer::new(
        Box::new(|| {
            let mut d = FakeDevice::new();
            d.add_screen("home", FakeScreen::new(vec![node("Sign in", [100, 100, 300, 160]).goes_to("welcome")]));
            d.add_screen("welcome", FakeScreen::new(vec![node("Welcome", [100, 100, 300, 160])]));
            d.show("home");
            Ok(Box::new(d))
        }),
        allow_control,
    )
}

/// Handles `data` as one message, by a server that refuses the tools that change something and,
/// unless the message calls one, by one that allows them. A `run` runs flow commands, host code
/// included (the flow and script targets fuzz that), and a `save` writes a file: here they only
/// have to be refused.
pub fn run(data: &[u8]) {
    let Ok(msg) = serde_json::from_slice::<Value>(data) else { return };
    let asks_to_change = msg["method"] == "tools/call" && msg["params"]["name"].as_str().is_some_and(presto::mcp::changes_something);
    let _ = server(false).handle(&msg);
    if !asks_to_change {
        let _ = server(true).handle(&msg);
    }
}
