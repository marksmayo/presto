//! `presto mcp`: the Model Context Protocol server, against a fake device.

use presto::mcp::McpServer;
use presto::testing::{node, FakeDevice, FakeScreen};
use serde_json::{json, Value};

fn server() -> McpServer {
    McpServer::new(Box::new(|| {
        let mut d = FakeDevice::new();
        d.add_screen("home", FakeScreen::new(vec![node("Sign in", [100, 100, 300, 160]).goes_to("welcome").id("com.app:id/login")]));
        d.add_screen("welcome", FakeScreen::new(vec![node("Welcome", [100, 100, 300, 160])]));
        d.show("home");
        Ok(Box::new(d))
    }), true)
}

/// The server as it starts by default: without `--allow-control`.
fn looking_server() -> McpServer {
    McpServer::new(Box::new(|| Ok(Box::new(FakeDevice::new()))), false)
}

fn call(s: &mut McpServer, id: i64, method: &str, params: Value) -> Value {
    s.handle(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})).expect("a reply")
}

fn tool_text(reply: &Value) -> String {
    reply["result"]["content"][0]["text"].as_str().unwrap_or_default().to_string()
}

#[test]
fn initialize_names_the_server_and_offers_tools() {
    let mut s = server();
    let r = call(&mut s, 1, "initialize", json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "t", "version": "1"}}));
    assert_eq!(r["id"], 1);
    assert_eq!(r["result"]["serverInfo"]["name"], "presto");
    assert!(r["result"]["capabilities"]["tools"].is_object());
}

#[test]
fn notifications_get_no_reply() {
    let mut s = server();
    assert!(s.handle(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"})).is_none());
}

#[test]
fn tools_list_describes_every_tool() {
    let mut s = server();
    let r = call(&mut s, 2, "tools/list", json!({}));
    let names: Vec<&str> = r["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(names, vec!["look", "screenshot", "console", "network", "open", "tap", "type", "run", "save"]);
    for t in r["result"]["tools"].as_array().unwrap() {
        assert_eq!(t["inputSchema"]["type"], "object");
    }
}

#[test]
fn look_lists_what_is_on_screen_compactly() {
    let mut s = server();
    let text = tool_text(&call(&mut s, 3, "tools/call", json!({"name": "look", "arguments": {}})));
    assert!(text.contains("\"Sign in\""), "{text}");
    assert!(text.contains("#login"), "{text}");
}

#[test]
fn run_executes_flow_commands_and_reports_each_step_and_the_new_screen() {
    let mut s = server();
    let r = call(&mut s, 4, "tools/call", json!({"name": "run", "arguments": {"commands": "- tapOn: Sign in\n- assertVisible: Welcome"}}));
    assert_eq!(r["result"]["isError"], false);
    let text = tool_text(&r);
    assert!(text.contains("passed") && text.contains("Tap on \"Sign in\""), "{text}");
    assert!(text.contains("\"Welcome\""), "the screen after the commands: {text}");
}

#[test]
fn the_device_stays_connected_between_calls() {
    let mut s = server();
    call(&mut s, 5, "tools/call", json!({"name": "run", "arguments": {"commands": "- tapOn: Sign in"}}));
    let text = tool_text(&call(&mut s, 6, "tools/call", json!({"name": "look", "arguments": {}})));
    assert!(text.contains("Welcome"), "{text}");
}

#[test]
fn a_failing_command_is_a_tool_error_with_its_message() {
    let mut s = server();
    let r = call(&mut s, 7, "tools/call", json!({"name": "run", "arguments": {"commands": "- tapOn: Nowhere", "timeoutMs": 100}}));
    assert_eq!(r["result"]["isError"], true);
    assert!(tool_text(&r).contains("Nowhere"));
}

#[test]
fn invalid_yaml_is_a_tool_error_not_a_crash() {
    let mut s = server();
    let r = call(&mut s, 8, "tools/call", json!({"name": "run", "arguments": {"commands": "- flyTo: moon"}}));
    assert_eq!(r["result"]["isError"], true);
    assert!(tool_text(&r).contains("flyTo"));
}

#[test]
fn screenshot_returns_a_png_image() {
    let mut s = server();
    let r = call(&mut s, 9, "tools/call", json!({"name": "screenshot", "arguments": {}}));
    assert_eq!(r["result"]["content"][0]["type"], "image");
    assert_eq!(r["result"]["content"][0]["mimeType"], "image/png");
}

#[test]
fn an_unknown_method_is_a_json_rpc_error() {
    let mut s = server();
    let r = call(&mut s, 10, "prompts/get", json!({}));
    assert_eq!(r["error"]["code"], -32601);
}

#[test]
fn images_are_sent_as_standard_padded_base64() {
    use presto::mcp::base64;
    assert_eq!(base64(b""), "");
    assert_eq!(base64(b"f"), "Zg==");
    assert_eq!(base64(b"fo"), "Zm8=");
    assert_eq!(base64(b"foo"), "Zm9v");
    assert_eq!(base64(b"foob"), "Zm9vYg==");
    assert_eq!(base64(&[0xfb, 0xff, 0xbf]), "+/+/");
    assert_eq!(base64(b"\x89PNG\r\n\x1a\n"), "iVBORw0KGgo=");
}


#[test]
fn without_allow_control_only_the_observation_tools_are_listed() {
    let mut s = looking_server();
    let r = call(&mut s, 2, "tools/list", json!({}));
    let names: Vec<&str> = r["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(names, vec!["look", "screenshot", "console", "network"]);
}

#[test]
fn without_allow_control_a_run_call_is_refused_naming_the_flag() {
    let mut s = looking_server();
    let r = call(&mut s, 3, "tools/call", json!({"name": "run", "arguments": {"commands": "- tapOn: Sign in"}}));
    assert_eq!(r["result"]["isError"], true);
    assert!(tool_text(&r).contains("--allow-control"), "{r}");
}

#[test]
fn without_allow_control_look_still_works() {
    let mut s = McpServer::new(Box::new(|| Ok(Box::new(presto::testing::FakeDevice::new()))), false);
    let r = call(&mut s, 4, "tools/call", json!({"name": "look", "arguments": {}}));
    assert_eq!(r["result"]["isError"], false);
}

#[test]
fn the_fixed_replies_stay_the_same() {
    // Clients parse them, but the bytes are pinned all the same: the same keys, values and order.
    let mut s = server();
    assert_eq!(call(&mut s, 1, "initialize", json!({"protocolVersion": "2024-11-05"})).to_string(), r#"{"id":1,"jsonrpc":"2.0","result":{"capabilities":{"tools":{}},"instructions":"Drive an app (Android, iOS) or a web page: `look` to see the screen, `screenshot` for a picture, `console` and `network` for what a web page logged and asked for, and, only when presto mcp was started with --allow-control, `open`, `tap` and `type`, `run` for any other Maestro flow command (assertVisible, swipe...), and `save` to keep what passed as a flow, a test to run again.","protocolVersion":"2024-11-05","serverInfo":{"name":"presto","version":"0.2.0"}}}"#);
    assert_eq!(call(&mut s, 2, "initialize", json!({})).to_string(), r#"{"id":2,"jsonrpc":"2.0","result":{"capabilities":{"tools":{}},"instructions":"Drive an app (Android, iOS) or a web page: `look` to see the screen, `screenshot` for a picture, `console` and `network` for what a web page logged and asked for, and, only when presto mcp was started with --allow-control, `open`, `tap` and `type`, `run` for any other Maestro flow command (assertVisible, swipe...), and `save` to keep what passed as a flow, a test to run again.","protocolVersion":"2025-06-18","serverInfo":{"name":"presto","version":"0.2.0"}}}"#);
    assert_eq!(call(&mut s, 1, "ping", json!({})).to_string(), r#"{"id":1,"jsonrpc":"2.0","result":{}}"#);
    let source = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/mcp_tools.json")).unwrap();
    assert_eq!(call(&mut s, 3, "tools/list", json!({}))["result"], serde_json::from_str::<Value>(&source).unwrap());
    assert_eq!(call(&mut s, 4, "prompts/get", json!({})).to_string(), r#"{"error":{"code":-32601,"message":"method prompts/get is not supported"},"id":4,"jsonrpc":"2.0"}"#);
    assert_eq!(call(&mut s, 5, "tools/call", json!({"name": "nope"})).to_string(), r#"{"id":5,"jsonrpc":"2.0","result":{"content":[{"text":"no tool named nope","type":"text"}],"isError":true}}"#);
}

#[test]
fn a_screen_is_described_a_line_an_element_with_its_label_id_place_and_clickability() {
    use presto::testing::node;
    let mut sign = node("Sign in", [10, 20, 110, 70]).el;
    sign.id = "com.app:id/login".into();
    sign.flags |= presto::screen::CLICKABLE;
    let mut only_id = node("", [0, 100, 50, 150]).el;
    only_id.id = "spacer".into();
    let label = node("Welcome", [0, 0, 300, 20]).el;
    let empty = node("", [0, 0, 1, 1]).el;
    let tree = presto::screen::ScreenTree::new(vec![label, sign, only_id, empty], 1080, 2400);
    assert_eq!(presto::mcp::describe_screen(&tree), "\"Welcome\" [0,0 300x20]\n\"Sign in\" #login [10,20 100x50] clickable\n#spacer [0,100 50x50]\n");
}

// ---- open, tap, type, save ----

/// A server on a phone whose sign-in form is `home`, and the calls the device was given.
fn tool(s: &mut McpServer, name: &str, args: Value) -> (String, bool) {
    let r = call(s, 1, "tools/call", json!({"name": name, "arguments": args}));
    (tool_text(&r), r["result"]["isError"] == json!(true))
}

/// The flow kept so far, as `save` returns it without a path.
fn kept(s: &mut McpServer) -> String {
    let (text, failed) = tool(s, "save", json!({}));
    assert!(!failed, "{text}");
    text
}

#[test]
fn open_tap_and_type_act_and_answer_with_the_screen_after() {
    let mut s = server();
    let (t, failed) = tool(&mut s, "open", json!({"app": "com.app"}));
    assert!(!failed && t.contains("passed Launch app com.app") && t.contains("Screen now:\n\"Sign in\""), "{t}");
    let (t, failed) = tool(&mut s, "tap", json!({"text": "Sign in", "id": "login", "index": 0}));
    assert!(!failed && t.contains("\"Welcome\""), "{t}");
    let (t, failed) = tool(&mut s, "type", json!({"text": "Ada", "enter": true}));
    assert!(!failed && t.matches("passed").count() == 2, "{t}");
    assert_eq!(kept(&mut s), "appId: \"com.app\"\n---\n- launchApp: \"com.app\"\n- tapOn: {\"id\":\"login\",\"index\":0,\"text\":\"Sign in\"}\n- inputText: \"Ada\"\n- pressKey: Enter\n");
}

#[test]
fn a_tool_without_what_it_needs_says_so() {
    let mut s = server();
    for (name, needs) in [("open", "app"), ("tap", "text or id"), ("type", "text"), ("run", "commands")] {
        let (t, failed) = tool(&mut s, name, json!({}));
        assert!(failed && t == format!("{name} needs {needs}"), "{name}: {t}");
    }
}

/// A server on a device that tells of each text it is given to type and app to launch.
fn telling_server(shows: &'static str) -> (McpServer, std::sync::mpsc::Receiver<String>) {
    let (told, tell) = std::sync::mpsc::channel();
    let connect = move || -> anyhow::Result<Box<dyn presto::device::Device>> {
        let mut d = FakeDevice::new();
        d.add_screen("home", FakeScreen::new(vec![node(shows, [0, 0, 100, 40])]));
        d.show("home");
        d.told = Some(told.clone());
        Ok(Box::new(d))
    };
    (McpServer::new(Box::new(connect), true), tell)
}

#[test]
fn typed_text_is_typed_as_it_is_never_run_as_a_script_or_read_as_yaml() {
    // A page can put words in an agent's mouth: `${...}` in them is text, not JavaScript.
    let typed = "${http.get('http://127.0.0.1:1/')} $${a}\n- runShell: rm \"x\" # no";
    let (mut s, sent) = telling_server(typed);
    let (t, failed) = tool(&mut s, "type", json!({"text": typed}));
    assert!(!failed, "{t}");
    assert_eq!(sent.try_iter().collect::<Vec<_>>(), [typed]);
    // So is what an element to tap says.
    let (t, failed) = tool(&mut s, "tap", json!({"text": typed}));
    assert!(!failed, "{t}");
    // And the flow kept does the same.
    let flow = kept(&mut s);
    let (t, failed) = tool(&mut s, "run", json!({"commands": flow.split_once("---\n").unwrap().1}));
    assert!(!failed, "{t}");
    assert_eq!(sent.try_iter().collect::<Vec<_>>(), [typed]);
}

#[test]
fn an_address_to_open_is_that_address_never_run_as_a_script() {
    let app = "http://a.test/?q=${1 + 1}";
    let (mut s, launched) = telling_server("");
    assert!(!tool(&mut s, "open", json!({"app": app})).1);
    // The flow's own app too, for the commands after it.
    assert!(!tool(&mut s, "run", json!({"commands": "- launchApp"})).1);
    assert_eq!(launched.try_iter().collect::<Vec<_>>(), [app, app]);
}

#[test]
fn only_what_passed_is_kept_a_command_at_a_time() {
    let mut s = server();
    let commands = "  # the way in\n  - tapOn:\n      text: Sign in\n  - runFlow:\n      commands:\n      - assertVisible: Welcome\n  - assertVisible: Nowhere\n  - tapOn: Later\n";
    let (t, failed) = tool(&mut s, "run", json!({"appId": "com.app", "commands": commands, "timeoutMs": 50}));
    assert!(failed, "{t}");
    assert_eq!(kept(&mut s), "appId: \"com.app\"\n---\n- tapOn:\n    text: Sign in\n- runFlow:\n    commands:\n    - assertVisible: Welcome\n");
    // A list written on one line is kept whole or not at all.
    assert!(!tool(&mut s, "run", json!({"commands": "[assertVisible: Welcome]"})).1);
    assert!(kept(&mut s).ends_with("- assertVisible: Welcome\n- runFlow:\n    commands:\n      [assertVisible: Welcome]\n"), "{}", kept(&mut s));
}

#[test]
fn a_bare_launch_of_a_second_app_is_kept_naming_it() {
    // The flow has one appId, the first app's: `launchApp` alone would start that one again.
    let mut s = server();
    tool(&mut s, "open", json!({"app": "com.one"}));
    tool(&mut s, "run", json!({"appId": "com.two", "commands": "- launchApp\n- stopApp"}));
    tool(&mut s, "run", json!({"appId": "com.one", "commands": "- launchApp"}));
    assert_eq!(kept(&mut s), "appId: \"com.one\"\n---\n- launchApp: \"com.one\"\n- launchApp: \"com.two\"\n- stopApp: \"com.two\"\n- launchApp\n");
}

#[test]
fn save_writes_a_flow_that_runs_and_starts_the_next_one_empty() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("flows/sign-in.yaml");
    let mut s = server();
    let nothing = tool(&mut s, "save", json!({"path": path}));
    assert!(nothing.1 && nothing.0.contains("nothing to save"), "{nothing:?}");
    tool(&mut s, "open", json!({"app": "com.app"}));
    tool(&mut s, "tap", json!({"text": "Sign in"}));
    let flow = kept(&mut s);
    let (t, failed) = tool(&mut s, "save", json!({"path": path}));
    assert!(!failed && t == format!("saved {}\n\n{flow}", path.display()), "{t}");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), flow);
    presto::flow::parse_flow(&flow, None).unwrap();
    // The next flow is its own, and a file there already is not lost to it.
    tool(&mut s, "run", json!({"commands": "- assertVisible: Welcome"}));
    let (t, failed) = tool(&mut s, "save", json!({"path": path}));
    assert!(failed && t.contains("overwrite"), "{t}");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), flow);
    assert!(!tool(&mut s, "save", json!({"path": path, "overwrite": true})).1);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "appId: \"com.app\"\n---\n- assertVisible: Welcome\n");
}

#[test]
fn without_allow_control_no_tool_that_changes_anything_answers() {
    let d = tempfile::tempdir().unwrap();
    let mut s = looking_server();
    for (name, args) in [("open", json!({"app": "a"})), ("tap", json!({"text": "a"})), ("type", json!({"text": "a"})), ("save", json!({"path": d.path().join("f.yaml")}))] {
        assert_eq!(tool(&mut s, name, args), (format!("{name} needs presto mcp --allow-control"), true));
    }
}

#[test]
fn the_console_and_the_network_are_a_web_pages() {
    let mut s = server();
    for name in ["console", "network"] {
        let (t, failed) = tool(&mut s, name, json!({}));
        assert!(failed && t.contains("only on the web"), "{name}: {t}");
    }
}

#[test]
fn a_recording_started_by_one_call_goes_on_until_another_stops_it() {
    // Each call of `run` is a flow of its own, and a flow's end stops a recording it left running.
    let (mut s, sent) = telling_server("Hello");
    for (commands, told) in [("- startRecording: take", "recording"), ("- inputText: abc", "abc"), ("- stopRecording", "recording stopped")] {
        let (t, failed) = tool(&mut s, "run", json!({"commands": commands}));
        assert!(!failed, "{t}");
        assert_eq!(sent.try_iter().collect::<Vec<_>>(), [told], "after {commands}");
    }
}

#[test]
fn a_typed_password_is_told_as_bullets() {
    // A web page's password field has its value as its text (a phone's own tree has bullets): what
    // a flow matches, but not for a log, or for whoever reads the screen through this server.
    use presto::screen::{EDITABLE, ENABLED, PASSWORD, VISIBLE};
    let mut s = McpServer::new(
        Box::new(|| {
            let mut d = FakeDevice::new();
            let field = |text: &str, id: &str, flag: u32| node(text, [0, 0, 100, 40]).id(id).flags(VISIBLE | ENABLED | EDITABLE | flag);
            d.add_screen("home", FakeScreen::new(vec![field("hunter2", "secret", PASSWORD), field("ann", "user", 0)]));
            d.show("home");
            Ok(Box::new(d))
        }),
        true,
    );
    let (t, failed) = tool(&mut s, "look", json!({}));
    assert!(!failed && t.contains("\"•••••••\" #secret") && t.contains("\"ann\" #user") && !t.contains("hunter2"), "{t}");
    // A step that fails tells what was on the screen; one that looks for the value still finds it.
    let (t, failed) = tool(&mut s, "run", json!({"commands": "- assertVisible: hunter2\n- assertVisible: {id: nope}", "timeoutMs": 50}));
    assert!(failed && t.contains("passed Assert that \"hunter2\" is visible") && t.contains("on screen: \"•••••••\" | \"ann\""), "{t}");
}
