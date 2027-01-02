//! `presto mcp`: a Model Context Protocol server over stdio, so an AI agent can look at the
//! device's screen and drive the app with flow commands, one call at a time. The device stays
//! connected between calls; it is connected on the first call that needs it.
//!
//! Tools: `look` (what is on screen, a line per element), `screenshot` (a PNG), and on the web
//! `console` and `network` (what the page logged and asked for). The rest change something:
//! `open`, `tap`, `type` and `run` (any flow commands, as YAML) answer with each step's result
//! and the screen after, and `save` writes what passed as a flow. They are listed and callable
//! only when the server is started with `--allow-control` (a flow can run host code).

use crate::device::Device;
use crate::flow::parse_flow;
use crate::runner::{RunOptions, Runner, StepStatus};
use crate::screen::ScreenTree;
use anyhow::Result;
use serde_json::Value;
use std::path::Path;
use std::time::Duration;

pub type DeviceFactory = Box<dyn FnMut() -> Result<Box<dyn Device>>>;

pub struct McpServer {
    connect: DeviceFactory,
    device: Option<Box<dyn Device>>,
    app_id: Option<String>,
    allow_control: bool,
    /// What passed since the last save, each command as a flow's list item, and the app the
    /// first of them was for: the flow's.
    kept: String,
    kept_app: String,
}

/// Whether tool `name` changes something (the device, a file): `--allow-control`'s to offer.
pub fn changes_something(name: &str) -> bool {
    matches!(name, "open" | "tap" | "type" | "run" | "save")
}

const PROTOCOL_VERSION: &str = "2025-06-18";

impl McpServer {
    pub fn new(connect: DeviceFactory, allow_control: bool) -> Self {
        McpServer { connect, device: None, app_id: None, allow_control, kept: String::new(), kept_app: String::new() }
    }

    /// The reply to one JSON-RPC message; notifications get none.
    pub fn handle(&mut self, msg: &Value) -> Option<Value> {
        let id = msg.get("id")?.clone();
        let method = msg["method"].as_str().unwrap_or("");
        let result = match method {
            "initialize" => {
                let version = msg["params"]["protocolVersion"].as_str().unwrap_or(PROTOCOL_VERSION);
                Ok(object([
                    ("capabilities", fixed(r#"{"tools": {}}"#)),
                    ("instructions", INSTRUCTIONS.into()),
                    ("protocolVersion", version.into()),
                    ("serverInfo", object([("name", "presto".into()), ("version", env!("CARGO_PKG_VERSION").into())])),
                ]))
            }
            "ping" => Ok(fixed("{}")),
            "tools/list" => {
                let mut tools = fixed(&crate::embedded::MCP_TOOLS);
                if !self.allow_control {
                    tools["tools"].as_array_mut().expect("a list").retain(|t| !t["name"].as_str().is_some_and(changes_something));
                }
                Ok(tools)
            }
            "tools/call" => Ok(self.call_tool(&msg["params"])),
            _ => Err((-32601, format!("method {method} is not supported"))),
        };
        Some(match result {
            Ok(r) => object([("jsonrpc", "2.0".into()), ("id", id), ("result", r)]),
            Err((code, message)) => object([("jsonrpc", "2.0".into()), ("id", id), ("error", object([("code", code.into()), ("message", message.into())]))]),
        })
    }

    fn device(&mut self) -> Result<&mut Box<dyn Device>> {
        if self.device.is_none() {
            self.device = Some((self.connect)()?);
        }
        Ok(self.device.as_mut().unwrap())
    }

    fn call_tool(&mut self, params: &Value) -> Value {
        let args = &params["arguments"];
        let name = params["name"].as_str().unwrap_or("");
        let outcome = match name {
            _ if changes_something(name) && !self.allow_control => Ok((format!("{name} needs presto mcp --allow-control"), true)),
            "look" => self.device().and_then(|d| d.screen()).map(|s| (describe_screen(&s), false)),
            "console" => self.page_text("(window.__prestoLog || []).join('\\n') || 'nothing logged'"),
            "network" => self.page_text(NETWORK_JS),
            "save" => self.save(args),
            "open" | "tap" | "type" | "run" => match commands(name, args) {
                Some(c) => self.run(&c, args),
                None => Ok((format!("{name} needs {}", match name { "open" => "app", "tap" => "text or id", "type" => "text", _ => "commands" }), true)),
            },
            "screenshot" => {
                return match self.device().and_then(|d| d.screenshot()) {
                    Ok(png) => {
                        let image = object([("type", "image".into()), ("mimeType", "image/png".into()), ("data", base64(&png).into())]);
                        object([("content", Value::Array(vec![image])), ("isError", false.into())])
                    }
                    Err(e) => text_result(&format!("{e:#}"), true),
                }
            }
            other => Ok((format!("no tool named {other}"), true)),
        };
        match outcome {
            Ok((text, is_error)) => text_result(&text, is_error),
            Err(e) => text_result(&format!("{e:#}"), true),
        }
    }

    fn page_text(&mut self, js: &str) -> Result<(String, bool)> {
        Ok((self.device()?.page_text(js)?, false))
    }

    /// Runs `commands`, a flow's list; those that passed are kept for `save`.
    fn run(&mut self, commands: &str, args: &Value) -> Result<(String, bool)> {
        if let Some(app) = args["appId"].as_str().or(args["app"].as_str()) {
            self.app_id = Some(app.to_string());
        }
        let app = self.app_id.clone().unwrap_or_else(|| "unknown.app".into());
        let flow = match parse_flow(&format!("appId: {}\n---\n{commands}\n", literal(&app)), None) {
            Ok(f) => f,
            Err(e) => return Ok((e.to_string(), true)),
        };
        let timeout = Duration::from_millis(args["timeoutMs"].as_u64().unwrap_or(10_000));
        let opts = RunOptions { lookup_timeout: timeout, optional_lookup_timeout: timeout, condition_timeout: timeout.min(Duration::from_secs(7)), keep_recording: true, ..Default::default() };
        let dev = self.device()?;
        let result = Runner::new(dev.as_mut(), opts).run_flow(&flow);
        let mut text = String::new();
        for s in &result.steps {
            let word = match s.status {
                StepStatus::Passed => "passed",
                StepStatus::Failed => "FAILED",
                StepStatus::Warned => "warned",
                StepStatus::Skipped => "skipped",
            };
            text.push_str(&format!("{:indent$}{word} {} ({} ms){}\n", "", s.name, s.duration.as_millis(), s.error.as_ref().map(|e| format!(": {e}")).unwrap_or_default(), indent = 2 * s.depth.saturating_sub(1)));
        }
        let failed = result.error.is_some();
        let passed = result.steps.iter().filter(|s| s.depth == 1 && s.status != StepStatus::Failed).count();
        if self.kept.is_empty() {
            self.kept_app = app.clone();
        }
        for item in items(commands, !failed).iter().take(passed) {
            self.kept.push_str(item.trim_end());
            // Of another app than the flow's, it has to say which.
            if app != self.kept_app && matches!(item.trim_end(), "- launchApp" | "- stopApp" | "- killApp" | "- clearState") {
                self.kept.push_str(&format!(": {}", literal(&app)));
            }
            self.kept.push('\n');
        }
        if let Some(e) = &result.error {
            text.push_str(&format!("error: {e}\n"));
        }
        text.push_str("\nScreen now:\n");
        text.push_str(&describe_screen(&self.device()?.screen()?));
        Ok((text, failed))
    }

    /// What passed, as a flow: written to `path` if given one, the next flow then its own.
    fn save(&mut self, args: &Value) -> Result<(String, bool)> {
        if self.kept.is_empty() {
            return Ok(("nothing to save: no command has passed since the last save".into(), true));
        }
        let flow = format!("appId: {}\n---\n{}", literal(&self.kept_app), self.kept);
        let Some(path) = args["path"].as_str() else { return Ok((flow, false)) };
        let path = std::path::absolute(Path::new(path))?;
        if path.exists() && args["overwrite"] != true {
            return Ok((format!("{} is there already: another path, or overwrite: true", path.display()), true));
        }
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(&path, &flow)?;
        self.kept.clear();
        Ok((format!("saved {}\n\n{flow}", path.display()), false))
    }
}

/// `s` as a flow's text that is `s`: a flow would run a `${...}` in it, which an agent can have
/// read off a page.
fn literal(s: &str) -> Value {
    s.replace("${", "${'${'}").into()
}

/// What tool `name` does as flow commands (JSON values are YAML). None: it was not told what it
/// needs.
fn commands(name: &str, args: &Value) -> Option<String> {
    let text = |k: &str| args[k].as_str().map(literal);
    Some(match name {
        "open" => format!("- launchApp: {}", text("app")?),
        "tap" => {
            let mut on = serde_json::Map::new();
            for k in ["id", "text"] {
                on.extend(text(k).map(|v| (k.to_string(), v)));
            }
            if on.is_empty() {
                return None;
            }
            on.extend(args["index"].as_u64().map(|i| ("index".to_string(), i.into())));
            format!("- tapOn: {}", Value::Object(on))
        }
        "type" => format!("- inputText: {}{}", text("text")?, if args["enter"] == true { "\n- pressKey: Enter" } else { "" }),
        _ => args["commands"].as_str()?.to_string(),
    })
}

/// A flow's list as its items, each from its `- ` on, indented as at the margin. A list written
/// another way (`[a, b]`) is one item, a runFlow of it, if `whole` of it passed.
fn items(list: &str, whole: bool) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut margin = None;
    for line in list.lines() {
        let text = line.trim_start();
        let indent = line.len() - text.len();
        if margin.is_none() {
            if text.is_empty() || text.starts_with('#') || text == "---" {
                continue;
            }
            if text != "-" && !text.starts_with("- ") {
                return if whole { vec![format!("- runFlow:\n    commands:\n      {}", list.trim().replace('\n', "\n      "))] } else { vec![] };
            }
            margin = Some(indent);
        }
        if margin == Some(indent) && text.starts_with('-') {
            out.push(String::new());
        }
        if let Some(item) = out.last_mut() {
            item.push_str(line.get(margin.unwrap_or(0).min(indent)..).unwrap_or_default());
            item.push('\n');
        }
    }
    out
}

/// The page's own requests, then what they were: the browser's own record, nothing kept by presto.
const NETWORK_JS: &str = "performance.getEntriesByType('navigation').concat(performance.getEntriesByType('resource')).slice(-200).map((e) => `${e.responseStatus || '?'} ${e.initiatorType} ${Math.round(e.duration)} ms ${e.name.slice(0, 500)}`).join('\\n')";

fn text_result(text: &str, is_error: bool) -> Value {
    let content = object([("type", "text".into()), ("text", text.into())]);
    object([("content", Value::Array(vec![content])), ("isError", is_error.into())])
}

// The fixed replies are JSON text, parsed when sent, and the rest is put together by `object`:
// a json! literal expands into its own run of map inserts in the binary. (Keys print in sorted
// order either way.)

fn fixed(json: &str) -> Value {
    serde_json::from_str(json).expect("a fixed reply is JSON")
}

/// An object of these fields.
pub fn object<const N: usize>(fields: [(&str, Value); N]) -> Value {
    let mut m = serde_json::Map::new();
    for (k, v) in fields {
        m.insert(k.to_string(), v);
    }
    Value::Object(m)
}

const INSTRUCTIONS: &str = "Drive an app (Android, iOS) or a web page: `look` to see the screen, `screenshot` for a picture, `console` and `network` for what a web page logged and asked for, and, only when presto mcp was started with --allow-control, `open`, `tap` and `type`, `run` for any other Maestro flow command (assertVisible, swipe...), and `save` to keep what passed as a flow, a test to run again.";

/// One line per element a selector could match that has a label or an id.
pub fn describe_screen(s: &ScreenTree) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    for (i, e) in s.elements.iter().enumerate() {
        let label = e.shown();
        if !s.matchable(i) || (label.is_empty() && e.id.is_empty()) {
            continue;
        }
        // Written straight into the description: no string made for each part of a line.
        let b = e.bounds;
        if !label.is_empty() {
            let _ = write!(out, "\"{label}\" ");
        }
        if !e.id.is_empty() {
            let _ = write!(out, "#{} ", e.id.rsplit('/').next().unwrap_or(&e.id));
        }
        let _ = write!(out, "[{},{} {}x{}]", b.left, b.top, b.width(), b.height());
        if e.clickable() {
            out.push_str(" clickable");
        }
        out.push('\n');
    }
    out
}

/// Standard, padded base64 (RFC 4648), for the screenshot an MCP image carries.
pub fn base64(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    // Into bytes sized once, four per three in ('=' where the last group runs short), then
    // one String of them (all ASCII): not a char at a time.
    let mut out = vec![b'='; bytes.len().div_ceil(3) * 4];
    for (o, c) in out.as_chunks_mut::<4>().0.iter_mut().zip(bytes.chunks(3)) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for (i, d) in o.iter_mut().take(c.len() + 1).enumerate() {
            *d = ABC[(n >> (18 - 6 * i) & 63) as usize];
        }
    }
    String::from_utf8(out).unwrap_or_default()
}
