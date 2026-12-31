//! WebDriver classic under the DevTools Protocol client, for Safari (safaridriver speaks
//! classic WebDriver over HTTP, and only part of BiDi): each CDP call the web device makes is
//! run here as safaridriver's commands, and answered in CDP's shape. Classic has no events: the
//! ones the device follows are made here from what the commands find (a load at a navigation's
//! end, a dialog at a command it held up, a tab come or gone after input). A tab's window handle
//! stands for both CDP's target and its session.

use crate::bidi::{pointer_actions, webdriver_key, Pointers};
use crate::chrome::Transport;
use anyhow::Result;
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// A WebDriver command's error: its code (`no such window`) and message.
#[derive(Debug, Clone, PartialEq)]
pub struct WdError {
    pub error: String,
    pub message: String,
}

impl WdError {
    pub fn new(error: &str, message: &str) -> WdError {
        WdError { error: error.to_string(), message: message.to_string() }
    }
}

impl std::fmt::Display for WdError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.message.is_empty() {
            write!(f, "{}", self.error)
        } else {
            write!(f, "{}: {}", self.error, self.message)
        }
    }
}

/// A WebDriver session's commands: `path` is after the session's own (`/url`).
pub trait Driver {
    fn command(&mut self, method: &str, path: &str, body: Option<&Value>) -> Result<Value, WdError>;
}

/// A page script, run by safaridriver as an asynchronous one: the scripts every document is to
/// run first (once a document: classic WebDriver has none of its own), then the expression,
/// by indirect eval (as a script's completion value, the way CDP evaluates it), awaited if
/// asked. With `true` for the scripts, it only asks that the page has them: a page that lacks
/// them answers `{needPreload}` and runs nothing. What it answers: `{value}`, or `{thrown}` with
/// what was thrown. The settle's tracker
/// (web_tracker.js), run here late, has its action begin where the document began, as it does
/// run first: a scroll's timers set just after it is installed are no action's work.
pub const EVALUATE_JS: &str = "const [expression, preload, awaited, byValue, done] = arguments;
if (preload === true && !window.__prestoPreloaded) { done({needPreload: true}); return; }
if (preload && preload !== true && !window.__prestoPreloaded) { window.__prestoPreloaded = true; for (const s of preload) { try { (0, eval)(s); } catch (e) {} } if (window.__presto) window.__presto.marked = 0; }
const fail = (e) => done({thrown: String(e)});
let v;
try { v = (0, eval)(expression); } catch (e) { fail(e); return; }
const give = (r) => done({value: byValue && r !== undefined ? r : null});
if (awaited && v && typeof v.then === 'function') v.then(give, fail); else give(v);";

/// The CDP client's transport over a WebDriver classic session (see the module).
pub struct Classic<D: Driver> {
    driver: D,
    /// The replies and events made here, for the client to read.
    ready: VecDeque<String>,
    /// The window the session's commands go to (classic WebDriver's current one), once known.
    pub current: Option<String>,
    /// The scripts every document runs first (`Page.addScriptToEvaluateOnNewDocument`).
    preload: Vec<String>,
    /// The windows whose page has had them: a call there need only ask that it still has.
    preloaded: std::collections::HashSet<String>,
    /// The events the calls being run have made: handed on before their answers.
    events: Vec<Value>,
    /// Navigations made: each one's loader id.
    navigations: u64,
    /// `Browser.getVersion`'s product ("Safari/26.1").
    product: String,
    /// The windows (tabs) known to be open.
    pub handles: Vec<String>,
    /// Where the mouse is, as the browser has it.
    pointers: Pointers,
    /// Whether a dialog is open (told of, not yet answered).
    dialog: bool,
    /// Until when calls look for tabs input opened (see `TAB_WATCH`).
    pub watch_until: Option<Instant>,
    /// The tabs input opened whose pages have not yet been seen loaded, and since when.
    pub opening: Vec<(String, Instant)>,
    /// PRESTO_SAFARI_NAV=plain: navigations are made as Selenium's are (see `nav_plain`).
    plain: bool,
}

/// How long a tab input opened is looked at for its page's load (as the web device waits for an
/// opened tab's page up to 5 s).
const OPENING_LOOK: Duration = Duration::from_secs(5);

/// How long a wait for news sleeps between looks at the tabs still opening.
const OPENING_POLL: Duration = Duration::from_millis(20);

/// Whether a tab's page has loaded: not still the blank document a new tab starts on until its
/// page answers.
const LOADED_JS: &str = "return location.href !== 'about:blank' && document.readyState === 'complete'";

/// The page load time a navigation is given when scripts are to run first: a moment, so that
/// safaridriver lets the navigation go (it answers once the page has loaded, or the time is up
/// and the page goes on loading) and the scripts can go in as the new document begins.
const EARLY_PAGE_LOAD_MS: u64 = 1;

/// The page load time a session has, put back after such a navigation (WebDriver's default).
const PAGE_LOAD_MS: u64 = 300_000;

/// The page load time a Back is given: a page slower than this goes on loading after it.
const BACK_LOAD_MS: u64 = 10_000;

/// How long a navigation let go is looked at for its new document to load.
const EARLY_LOAD_WAIT: Duration = Duration::from_secs(30);

/// Whether the new document has loaded (see `LOADED_JS`), as an expression a look runs: not the
/// one being left (see `LEAVE_JS`), which has loaded too.
const LOADED_EXPRESSION: &str = "location.href !== 'about:blank' && !document.__prestoLeft && document.readyState === 'complete'";

/// Marks the document a navigation to `arguments[0]` leaves: Safari goes on running scripts on
/// it until the new one comes, and a look there would find it loaded. One that only goes to
/// another place on the page already open (its URL but for the fragment) keeps its document,
/// which is not marked; the very same URL is loaded again, fragment or not. (On the document: a
/// window can outlive a blank one.)
const LEAVE_JS: &str = "const at = location.href, to = new URL(arguments[0], at).href; if (to === at || !to.includes('#') || to.split('#')[0] !== at.split('#')[0]) document.__prestoLeft = true;";

/// What a look runs under PRESTO_TIMINGS: whether the document has loaded, then what it saw.
const DIAGNOSTIC_EXPRESSION: &str = "(() => { const n = performance.getEntriesByType('navigation')[0] || {}; return [location.href !== 'about:blank' && !document.__prestoLeft && document.readyState === 'complete', document.readyState, n.responseEnd, n.domContentLoadedEventEnd, n.loadEventEnd]; })()";

/// Whether PRESTO_SAFARI_NAV asks for a plain navigation: the page load time left as it is and
/// the navigation waited for, as Selenium makes it (an experiment, off unless set to `plain`).
fn nav_plain(value: Option<&str>) -> bool {
    value == Some("plain")
}

/// Whether a look's answer says the document has loaded: `true`, or a diagnostic report whose
/// first item is.
fn look_loaded(value: Option<&Value>) -> bool {
    value.is_some_and(|v| v == &json!(true) || v.get(0) == Some(&json!(true)))
}

/// A look's line for PRESTO_TIMINGS: its time and what it saw.
fn look_line(n: u32, ms: u128, value: Option<&Value>) -> String {
    let saw = |i: usize| value.and_then(|v| v.get(i)).map_or("-".to_string(), |x| x.to_string());
    format!("look {n} took {ms} ms: loaded {} readyState {} responseEnd {} domContentLoadedEventEnd {} loadEventEnd {}", saw(0), saw(1), saw(2), saw(3), saw(4))
}

/// The navigation's line for PRESTO_TIMINGS: how long `POST /url` took and what it answered.
fn url_line(ms: u128, answer: &Result<Value, WdError>) -> String {
    match answer {
        Ok(v) => format!("POST /url took {ms} ms and answered ok {v}"),
        Err(e) => format!("POST /url took {ms} ms and answered error {e}"),
    }
}

/// How long after input calls look for the tabs it opened or closed (as the web tracker counts a
/// tab a page opens as work pending for 5 s).
const TAB_WATCH: Duration = Duration::from_secs(5);

/// What a CDP call is answered with: its result, or an error's message.
type Answered = std::result::Result<Value, String>;

/// The news that the tab `h` has gone.
fn gone(h: &str) -> Value {
    json!({"method": "Target.detachedFromTarget", "params": {"sessionId": h, "targetId": h}})
}

/// The news that the page of the tab `ctx` has loaded.
fn loaded(ctx: Option<&str>) -> Value {
    json!({"method": "Page.loadEventFired", "sessionId": ctx, "params": {}})
}

/// The answer of a call that has nothing to answer but that it is done.
fn done(_: Value) -> Value {
    json!({})
}

/// A script's value, as `Runtime.evaluate` answers it.
fn value(v: Value) -> Answered {
    Ok(json!({"result": {"value": v}}))
}

impl<D: Driver> Classic<D> {
    pub fn new(driver: D, product: &str) -> Classic<D> {
        Classic { driver, ready: VecDeque::new(), current: None, preload: Vec::new(), preloaded: Default::default(), events: Vec::new(), navigations: 0, product: product.to_string(), handles: Vec::new(), pointers: Pointers::default(), dialog: false, watch_until: None, opening: Vec::new(), plain: nav_plain(std::env::var("PRESTO_SAFARI_NAV").ok().as_deref()) }
    }

    /// A command on the tab `ctx`: its window made the current one first, if it is not.
    fn on(&mut self, ctx: Option<&str>, method: &str, path: &str, body: Option<&Value>) -> Result<Value, WdError> {
        let switched = match ctx.filter(|c| !c.is_empty() && self.current.as_deref() != Some(*c)) {
            Some(ctx) => self.driver.command("POST", "/window", Some(&json!({"handle": ctx}))).map(|_| self.current = Some(ctx.to_string())),
            None => Ok(()),
        };
        // A window that cannot be switched to is looked into as one a command found gone.
        let r = switched.and_then(|()| self.driver.command(method, path, body));
        match &r {
            Err(e) if e.error == HELD => self.dialog_opened(ctx),
            // The tab closed (Safari's Back closes a tab a page opened by itself, whenever it
            // comes): whether tabs went, told of.
            Err(e) if e.error == "no such window" => self.look_for_tabs(),
            _ => {}
        }
        r
    }

    /// A script run on the tab `ctx`, given `arg`: what it returned.
    fn script(&mut self, ctx: Option<&str>, js: &str, arg: &Value) -> Result<Value, WdError> {
        self.on(ctx, "POST", "/execute/sync", Some(&json!({"script": js, "args": [arg]})))
    }

    /// `EVALUATE_JS` run on the tab `ctx` with these arguments.
    fn page_script(&mut self, ctx: Option<&str>, args: &Value) -> Result<Value, WdError> {
        self.on(ctx, "POST", "/execute/async", Some(&json!({"script": EVALUATE_JS, "args": args})))
    }

    /// The events made, handed on for the client to read.
    fn hand_on(&mut self) {
        self.ready.extend(self.events.drain(..).map(|e| e.to_string()));
    }

    /// The page load time set to `ms`. (One that cannot be is left as it is.)
    fn page_load(&mut self, ctx: Option<&str>, ms: u64) {
        let _ = self.on(ctx, "POST", "/timeouts", Some(&json!({"pageLoad": ms})));
    }

    /// Looks at the document a navigation let go has, running the scripts every document is to
    /// run first on it, until it has loaded: classic WebDriver has no such scripts of its own,
    /// and a page that builds a closed shadow root as it starts has built it by the time the
    /// navigation answers. A look at the document being left (marked: see `LEAVE_JS`), or at one
    /// being replaced, is no more than a look again. False when a dialog held a look up, or the page did not
    /// load in time.
    fn install_until_loaded(&mut self, ctx: Option<&str>) -> bool {
        self.install_looked(ctx, crate::safari::timing_start().is_some())
    }

    /// `install_until_loaded`, its looks traced (under PRESTO_TIMINGS) if `timed`: the first
    /// three and the last, with what each saw of the document.
    fn install_looked(&mut self, ctx: Option<&str>, timed: bool) -> bool {
        let end = std::time::Instant::now() + EARLY_LOAD_WAIT;
        let args = json!([if timed { DIAGNOSTIC_EXPRESSION } else { LOADED_EXPRESSION }, self.preload, false, true]);
        let mut looks = 0u32;
        let mut last = String::new();
        let proved = loop {
            looks += 1;
            let began = Instant::now();
            let answer = self.page_script(ctx, &args);
            if timed {
                last = look_line(looks, began.elapsed().as_millis(), answer.as_ref().ok().and_then(|v| v.get("value")));
                if looks <= 3 {
                    crate::safari::mark(format_args!("{last}"));
                }
            }
            match answer {
                Ok(v) if look_loaded(v.get("value")) => {
                    self.preloaded.insert(ctx.unwrap_or_default().to_string());
                    break true;
                }
                Err(e) if e.error == HELD => break false,
                _ => {}
            }
            if std::time::Instant::now() > end {
                break false;
            }
        };
        if timed && looks > 3 {
            crate::safari::mark(format_args!("{last}"));
        }
        crate::safari::mark(format_args!("page load looked at {looks} times, proved {proved}"));
        proved
    }

    /// A dialog held a command up: told of, once, as Chrome's opening is. WebDriver tells a
    /// prompt (it takes text) from the rest, and no more: an alert is told of as a confirm.
    fn dialog_opened(&mut self, ctx: Option<&str>) {
        if self.dialog {
            return;
        }
        let message = self.driver.command("GET", "/alert/text", None).ok().and_then(|m| m.as_str().map(String::from)).unwrap_or_default();
        self.told_of_dialog(ctx, message);
    }

    /// Whether a dialog is open, told of if it was not yet. Safari answers a click or a
    /// navigation whose page opened a dialog as done, and holds up the command after it: the
    /// dialog is looked for at once.
    fn dialog_shown(&mut self, ctx: Option<&str>) -> bool {
        if self.dialog {
            return true;
        }
        match self.driver.command("GET", "/alert/text", None) {
            Ok(Value::String(message)) => {
                self.told_of_dialog(ctx, message);
                true
            }
            _ => false,
        }
    }

    /// The open dialog with this message, told of (see `dialog_opened`).
    fn told_of_dialog(&mut self, ctx: Option<&str>, message: String) {
        self.dialog = true;
        let kind = if self.driver.command("POST", "/alert/text", Some(&json!({"text": ""}))).is_ok() { "prompt" } else { "confirm" };
        let ctx = ctx.map(String::from).or_else(|| self.current.clone());
        self.events.push(json!({"method": "Page.javascriptDialogOpening", "sessionId": ctx, "params": {"type": kind, "message": message, "defaultPrompt": ""}}));
    }

    /// One CDP call on the tab `ctx` (a window handle), run as safaridriver's commands.
    fn run(&mut self, method: &str, params: &Value, ctx: Option<&str>) -> Answered {
        let wd = |e: WdError| e.to_string();
        match method {
            "Target.setDiscoverTargets" | "Page.enable" | "Network.enable" | "Page.screencastFrameAck" => Ok(json!({})),
            "Browser.getVersion" => Ok(json!({"product": self.product, "userAgent": ""})),
            "Target.attachToTarget" => Ok(json!({"sessionId": params["targetId"]})),
            "Target.getTargets" => {
                let handles = self.driver.command("GET", "/window/handles", None).map_err(wd)?;
                // One window is the current one: no round trip to ask.
                self.current = match handles.as_array().map(Vec::as_slice) {
                    Some([only]) => only.as_str().map(String::from),
                    Some([]) => None,
                    _ => self.driver.command("GET", "/window", None).map_err(wd)?.as_str().map(String::from),
                };
                // A new session's only window is blank: its address is not asked (a round trip
                // for nothing). With more windows, or once a page has been opened, the current
                // one's is.
                let url = if self.navigations == 0 && handles.as_array().is_some_and(|h| h.len() == 1) {
                    "about:blank".to_string()
                } else {
                    match self.driver.command("GET", "/url", None).map_err(wd)? {
                        Value::String(u) if !u.is_empty() => u,
                        _ => "about:blank".to_string(),
                    }
                };
                self.handles = handles.as_array().into_iter().flatten().filter_map(|h| h.as_str().map(String::from)).collect();
                let infos: Vec<Value> = self.handles.iter().map(|h| json!({"targetId": h, "type": "page", "url": if Some(h) == self.current.as_ref() { url.as_str() } else { "" }})).collect();
                Ok(json!({"targetInfos": infos}))
            }
            "Target.createTarget" => {
                let made = self.driver.command("POST", "/window/new", Some(&json!({"type": "tab"}))).map_err(wd)?;
                let handle = made["handle"].as_str().unwrap_or_default().to_string();
                self.handles.push(handle.clone());
                Ok(json!({"targetId": handle}))
            }
            "Target.closeTarget" => {
                let target = params["targetId"].as_str().unwrap_or_default().to_string();
                self.on(Some(&target), "DELETE", "/window", None).map_err(wd)?;
                self.current = None;
                self.handles.retain(|h| *h != target);
                self.events.push(gone(&target));
                Ok(json!({"success": true}))
            }
            // WebDriver's own actions (a drag's whole sequence), sent as they are to their tab.
            "input.performActions" => {
                let ctx = params["context"].as_str();
                self.on(ctx, "POST", "/actions", Some(&json!({"actions": params["actions"]}))).map_err(wd).map(done)
            }
            // Back in the tab's history: `back`, or `close` for a `tab` a page opened that has
            // nowhere to go back to. WebDriver's own, which answers once the page is there: a
            // script's answers at once, and safaridriver, asked for a script as the page then
            // changes, can answer nothing ever again.
            "browsingContext.traverseHistory" => {
                if params["tab"] == true && self.script(ctx, "return history.length <= 1", &Value::Null).map_err(wd)? == true {
                    return value(json!("close"));
                }
                self.page_load(ctx, BACK_LOAD_MS);
                let r = self.on(ctx, "POST", "/back", None);
                self.page_load(None, PAGE_LOAD_MS);
                match r {
                    Err(e) if e.error != "timeout" && e.error != "no such window" && e.error != HELD => Err(wd(e)),
                    _ => value(json!("back")),
                }
            }
            // The top frame alone: frames from other origins are not read on Safari.
            "Page.getFrameTree" => Ok(json!({"frameTree": {"frame": {"id": ctx, "url": ""}, "childFrames": []}})),
            "Page.navigate" => {
                // With scripts every document is to run first, the navigation is let go: they go
                // in as the new document begins (see `install_until_loaded`).
                let early = !self.preload.is_empty();
                // (Plain, the page load time is left as it is: the navigation answers once loaded.)
                let moment = early && !self.plain;
                if moment {
                    // A tab whose page has had the scripts has a document to leave: a blank one has
                    // not. (One that cannot be marked is left as it is: the navigation is still made.)
                    if self.preloaded.contains(ctx.unwrap_or_default()) {
                        let _ = self.script(ctx, LEAVE_JS, &params["url"]);
                    }
                    self.page_load(ctx, EARLY_PAGE_LOAD_MS);
                }
                let began = Instant::now();
                let mut r = self.on(ctx, "POST", "/url", Some(&json!({"url": params["url"]})));
                crate::safari::mark(format_args!("navigation answered"));
                crate::safari::mark(format_args!("{}", url_line(began.elapsed().as_millis(), &r)));
                // A look that ran a script to the end proves no dialog was open (one holds scripts up).
                let mut proved = false;
                if early {
                    if matches!(&r, Err(e) if e.error == "timeout") {
                        r = Ok(Value::Null);
                    }
                    if r.is_ok() {
                        proved = self.install_until_loaded(ctx);
                        if !proved {
                            r = Err(WdError::new(HELD, ""));
                        }
                    }
                }
                if moment {
                    self.page_load(ctx, PAGE_LOAD_MS);
                }
                // Held up by a dialog the page opened as it loaded (which Safari can answer as
                // done): back with it open.
                if matches!(&r, Err(e) if e.error == HELD) || (!proved && self.dialog_shown(ctx)) {
                    return Ok(json!({"frameId": ""}));
                }
                match r {
                    Ok(_) => {
                        // Classic WebDriver answers a navigation once its page has loaded.
                        self.events.push(loaded(ctx));
                        self.navigations += 1;
                        Ok(json!({"frameId": "", "loaderId": self.navigations.to_string()}))
                    }
                    Err(e) => Ok(json!({"frameId": "", "errorText": e.to_string()})),
                }
            }
            "Page.handleJavaScriptDialog" => {
                if let Some(t) = params["promptText"].as_str().filter(|t| !t.is_empty()) {
                    self.driver.command("POST", "/alert/text", Some(&json!({"text": t}))).map_err(wd)?;
                }
                let accept = params["accept"].as_bool().unwrap_or(true);
                self.driver.command("POST", if accept { "/alert/accept" } else { "/alert/dismiss" }, None).map_err(wd)?;
                self.dialog = false;
                self.watch_until = Some(Instant::now() + TAB_WATCH);
                self.events.push(json!({"method": "Page.javascriptDialogClosed", "sessionId": ctx, "params": {"result": accept}}));
                Ok(json!({}))
            }
            "Page.addScriptToEvaluateOnNewDocument" => {
                let source = params["source"].as_str().unwrap_or_default().to_string();
                let at = match self.preload.iter().position(|s| *s == source) {
                    Some(i) => i,
                    None => {
                        self.preloaded.clear();
                        self.preload.push(source);
                        self.preload.len() - 1
                    }
                };
                Ok(json!({"identifier": (at + 1).to_string()}))
            }
            "Runtime.evaluate" => {
                if !params["contextId"].is_null() {
                    return Err("isolated worlds are not on Safari".to_string());
                }
                let tab = ctx.unwrap_or_default().to_string();
                let sources = if self.preload.is_empty() { Value::Null } else { json!(self.preload) };
                // A page that has had the scripts is only asked that it still has them; one that
                // lacks them (a new document) says so, and is given them.
                let mut preload = if !self.preload.is_empty() && self.preloaded.contains(&tab) { json!(true) } else { sources.clone() };
                loop {
                    let args = json!([params["expression"], preload, params["awaitPromise"].as_bool().unwrap_or(false), params["returnByValue"].as_bool().unwrap_or(false)]);
                    return match self.page_script(ctx, &args) {
                        Ok(v) if v.get("needPreload") == Some(&json!(true)) && preload == json!(true) => {
                            self.preloaded.remove(&tab);
                            preload = sources.clone();
                            continue;
                        }
                        Ok(v) => {
                            if !self.preload.is_empty() {
                                self.preloaded.insert(tab);
                            }
                            match v.get("thrown") {
                                Some(t) => Ok(json!({"exceptionDetails": {"text": t}})),
                                None => value(v["value"].clone()),
                            }
                        }
                        Err(e) if e.error == "javascript error" => Ok(json!({"exceptionDetails": {"text": e.to_string()}})),
                        Err(e) => Err(e.to_string()),
                    };
                }
            }
            "Page.createIsolatedWorld" => Err("isolated worlds are not on Safari".to_string()),
            "Page.captureScreenshot" => self.on(ctx, "GET", "/screenshot", None).map(|data| json!({"data": data})).map_err(wd),
            // From a page of the site's own (see the web device's clear_state): the cookies it sees.
            "Storage.clearDataForOrigin" => self.on(ctx, "DELETE", "/cookie", None).map_err(wd).map(done),
            "Emulation.setDeviceMetricsOverride" if params["mobile"] != true => {
                // The window is sized: as much bigger than the viewport asked for as it is now.
                let chrome = self.script(ctx, "return [outerWidth - innerWidth, outerHeight - innerHeight]", &Value::Null).map_err(wd)?;
                let (dw, dh) = (chrome[0].as_i64().unwrap_or(0), chrome[1].as_i64().unwrap_or(0));
                let (w, h) = (params["width"].as_i64().unwrap_or(0), params["height"].as_i64().unwrap_or(0));
                self.on(ctx, "POST", "/window/rect", Some(&json!({"width": w + dw, "height": h + dh}))).map_err(wd).map(done)
            }
            "Emulation.setDeviceMetricsOverride" | "Emulation.setTouchEmulationEnabled" => Err("a phone is not on Safari: WebDriver sets no device scale, touch or mobile viewport".to_string()),
            "Emulation.setUserAgentOverride" => Err("a user agent of its own is not on Safari".to_string()),
            "Emulation.setEmulatedMedia" => Err("dark mode is not on Safari: WebDriver sets no colour scheme".to_string()),
            "Emulation.setGeolocationOverride" => Err("a location is not on Safari: WebDriver sets none".to_string()),
            "Browser.setPermission" => Err("permissions are not on Safari: WebDriver sets none".to_string()),
            "Network.emulateNetworkConditions" => Err("airplane mode is not on Safari: WebDriver takes no network offline".to_string()),
            "Page.startScreencast" | "Page.stopScreencast" => Err("recording is not on Safari: WebDriver has no screencast".to_string()),
            other => Err(format!("{other} is not on Safari: it has no WebDriver classic counterpart here")),
        }
    }


    /// One source's input, gathered: its sequence of actions sent, and each call answered.
    fn flush(&mut self, g: Group, answers: &mut Vec<String>) {
        let mut source = g.source;
        source["actions"] = json!(g.actions);
        let answered = self.on(g.ctx.as_deref(), "POST", "/actions", Some(&json!({"actions": [source]}))).map_err(|e| e.to_string()).map(done);
        for id in g.ids {
            answers.push(answer(id, answered.clone()));
        }
    }

    /// Whether input opened tabs, or closed them (window.open, a link to a new tab,
    /// window.close()): each told of, as Chrome tells of its targets.
    fn look_for_tabs(&mut self) {
        let Ok(now) = self.driver.command("GET", "/window/handles", None) else { return };
        let now: Vec<String> = now.as_array().into_iter().flatten().filter_map(|h| h.as_str().map(String::from)).collect();
        if !self.handles.is_empty() {
            for h in now.iter().filter(|h| !self.handles.contains(h)) {
                self.events.push(json!({"method": "Target.targetCreated", "params": {"targetInfo": {"targetId": h, "type": "page", "url": ""}}}));
                self.opening.push((h.clone(), Instant::now()));
            }
            for h in self.handles.iter().filter(|h| !now.contains(h)) {
                if self.current.as_ref() == Some(h) {
                    self.current = None;
                }
                self.events.push(gone(h));
            }
        }
        self.opening.retain(|(h, _)| now.contains(h));
        self.handles = now;
    }

    /// Whether the tabs input opened have loaded their pages: each that has is told of, as
    /// Chrome tells of a load (a new tab is blank until its page answers, and classic WebDriver
    /// tells of no load). One gone, held up by a dialog (told of), or looked at for
    /// OPENING_LOOK is let go; one Safari lists but cannot yet switch to ("no such window" while
    /// still listed) is not loaded yet. With nothing to tell, a short sleep (of `timeout` at
    /// most).
    fn look_at_opening(&mut self, timeout: Duration) {
        self.opening.retain(|(_, at)| at.elapsed() < OPENING_LOOK);
        for (h, _) in self.opening.clone() {
            let r = self.script(Some(&h), LOADED_JS, &Value::Null);
            // (A window gone is no longer listed: the look for tabs its "no such window" made
            // has let it go.)
            if r == Ok(Value::Bool(false)) || matches!(&r, Err(e) if e.error == "no such window") {
                continue;
            }
            self.opening.retain(|(o, _)| *o != h);
            if r == Ok(Value::Bool(true)) {
                self.events.push(loaded(Some(&h)));
            }
        }
        if self.events.is_empty() {
            std::thread::sleep(timeout.min(OPENING_POLL));
        }
        self.hand_on();
    }
}

/// One input source's actions gathered from calls sent together, on one tab.
struct Group {
    ctx: Option<String>,
    /// The source, without its actions.
    source: Value,
    actions: Vec<Value>,
    /// The calls they came from.
    ids: Vec<u64>,
}

/// A CDP input call as a WebDriver input source (without its actions) and its actions. A touch
/// is the mouse: Safari on the Mac takes no touch input from WebDriver. Each tab's mouse is its own.
fn input_actions(method: &str, params: &Value, ctx: Option<&str>, pointers: &mut Pointers) -> Option<(Value, Vec<Value>)> {
    let round = |v: &Value| v.as_f64().map(|f| f.round() as i64);
    let mouse = json!({"type": "pointer", "id": "mouse", "parameters": {"pointerType": "mouse"}});
    match method {
        "Input.dispatchMouseEvent" | "Input.dispatchTouchEvent" => {
            let at = if method == "Input.dispatchMouseEvent" { params } else { &params["touchPoints"][0] };
            Some((mouse, pointer_actions(params["type"].as_str().unwrap_or_default(), round(&at["x"]), round(&at["y"]), pointers.mouse.entry(ctx.unwrap_or_default().to_string()).or_default())))
        }
        "Input.dispatchKeyEvent" => {
            let key = params["key"].as_str().or_else(|| params["text"].as_str()).unwrap_or_default();
            let kind = if params["type"] == "keyUp" { "keyUp" } else { "keyDown" };
            Some((json!({"type": "key", "id": "keyboard"}), vec![json!({"type": kind, "value": webdriver_key(key)})]))
        }
        _ => None,
    }
}

/// The error of a command a dialog held up.
const HELD: &str = "unexpected alert open";

/// A CDP call's answer as the client reads it. One a dialog held up is no answer (Chrome's
/// comes once the dialog is closed): the dialog's news, before it, ends the wait.
fn answer(id: u64, answered: Answered) -> String {
    let answered = match answered {
        Err(e) if e.starts_with(HELD) => Ok(json!({})),
        a => a,
    };
    match answered {
        Ok(result) => json!({"id": id, "result": result}),
        Err(e) => json!({"id": id, "error": {"message": e}}),
    }
    .to_string()
}

impl<D: Driver> Transport for Classic<D> {
    fn send_text(&mut self, text: &str) -> Result<()> {
        self.send_texts(&[text])
    }

    fn send_texts(&mut self, texts: &[&str]) -> Result<()> {
        let mut answers = Vec::with_capacity(texts.len());
        // A run of one source's input (a click's move, press and release; a word's keys): one
        // sequence of actions, one command.
        let mut group: Option<Group> = None;
        // The tab of the last input sent, if any was.
        let mut input: Option<Option<String>> = None;
        for t in texts {
            let m: Value = serde_json::from_str(t)?;
            let id = m["id"].as_u64().unwrap_or(0);
            let method = m["method"].as_str().unwrap_or_default();
            let ctx = m["sessionId"].as_str().map(String::from);
            if let Some((source, actions)) = input_actions(method, &m["params"], ctx.as_deref(), &mut self.pointers) {
                input = Some(ctx.clone());
                match &mut group {
                    Some(g) if g.ctx == ctx && g.source["id"] == source["id"] => {
                        g.actions.extend(actions);
                        g.ids.push(id);
                    }
                    _ => {
                        if let Some(g) = group.take() {
                            self.flush(g, &mut answers);
                        }
                        group = Some(Group { ctx, source, actions, ids: vec![id] });
                    }
                }
                continue;
            }
            if let Some(g) = group.take() {
                self.flush(g, &mut answers);
            }
            if method == "input.performActions" {
                input = Some(m["params"]["context"].as_str().map(String::from));
            }
            let answered = self.run(method, &m["params"], ctx.as_deref());
            answers.push(answer(id, answered));
        }
        if let Some(g) = group.take() {
            self.flush(g, &mut answers);
        }
        // After input: whether it opened a dialog (Safari answers a click that opened one as
        // done).
        if let Some(ctx) = &input {
            self.dialog_shown(ctx.as_deref());
        }
        // After input, and for a while after (Safari tells of a tab a link opened a moment after
        // the click's answer): whether tabs came or went.
        if input.is_some() {
            self.watch_until = Some(Instant::now() + TAB_WATCH);
        }
        // Not while a dialog holds the page (Safari holds this up too, and no tab opens until it is
        // answered): the look comes with the first call after the answer.
        if !self.dialog && (input.is_some() || self.watch_until.is_some_and(|t| Instant::now() < t)) {
            self.look_for_tabs();
        }
        // The events first: a browser tells of what a call did (a tab it opened, a dialog that
        // held it up) before it answers.
        self.hand_on();
        self.ready.extend(answers);
        Ok(())
    }

    fn recv_text(&mut self, timeout: Duration) -> Result<Option<String>> {
        // Nothing to hand on: news of a tab input opened, should its page have loaded.
        if self.ready.is_empty() && !self.opening.is_empty() {
            self.look_at_opening(timeout);
        }
        Ok(self.ready.pop_front())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chrome::Cdp;

    /// How the fake answers a command (its method, path and body).
    type Answer = Box<dyn FnMut(&str, &str, &Value) -> Result<Value, WdError>>;

    /// safaridriver's side: the commands sent, and how each is answered.
    struct Fake {
        sent: Vec<(String, String, Value)>,
        answer: Answer,
    }

    impl Driver for Fake {
        fn command(&mut self, method: &str, path: &str, body: Option<&Value>) -> Result<Value, WdError> {
            let body = body.cloned().unwrap_or(Value::Null);
            self.sent.push((method.to_string(), path.to_string(), body.clone()));
            (self.answer)(method, path, &body)
        }
    }

    fn fake(answer: impl FnMut(&str, &str, &Value) -> Result<Value, WdError> + 'static) -> Fake {
        Fake { sent: Vec::new(), answer: Box::new(answer) }
    }

    /// A CDP client on a fake safaridriver whose current window is `tab-1`.
    fn cdp(answer: impl FnMut(&str, &str, &Value) -> Result<Value, WdError> + 'static) -> Cdp<Classic<Fake>> {
        let mut c = Classic::new(fake(answer), "Safari/26.1");
        c.current = Some("tab-1".to_string());
        let mut c = Cdp::new(c);
        // Everything here is answered at the send: a call left unanswered is a failure.
        c.call_timeout = Duration::from_millis(50);
        c
    }

    #[test]
    fn tabs_are_windows() {
        let mut c = cdp(|m, p, _| match (m, p) {
            ("GET", "/window/handles") => Ok(json!(["tab-1", "tab-2"])),
            ("GET", "/window") => Ok(json!("tab-2")),
            ("GET", "/url") => Ok(json!("")),
            ("POST", "/window/new") => Ok(json!({"handle": "tab-3", "type": "tab"})),
            ("DELETE", "/window") => Ok(json!(["tab-1", "tab-2"])),
            _ => Ok(Value::Null),
        });
        // The tabs there: the current one's address asked (Safari's first is blank).
        let t = c.call(None, "Target.getTargets", json!({})).unwrap();
        assert_eq!(
            t,
            json!({"targetInfos": [{"targetId": "tab-1", "type": "page", "url": ""}, {"targetId": "tab-2", "type": "page", "url": "about:blank"}]})
        );
        assert_eq!(c.transport().current.as_deref(), Some("tab-2"));
        // A tab of its own: its window is its session.
        assert_eq!(c.call(None, "Target.createTarget", json!({"url": "about:blank"})).unwrap(), json!({"targetId": "tab-3"}));
        assert_eq!(sent(&c).last().unwrap().2, json!({"type": "tab"}));
        assert_eq!(c.call(None, "Target.attachToTarget", json!({"targetId": "tab-3", "flatten": true})).unwrap(), json!({"sessionId": "tab-3"}));
        // Closed from its own window, and gone: an event, as Chrome's is.
        assert_eq!(c.call(None, "Target.closeTarget", json!({"targetId": "tab-3"})).unwrap(), json!({"success": true}));
        let s = sent(&c);
        let n = s.len();
        assert_eq!((s[n - 2].1.as_str(), &s[n - 2].2), ("/window", &json!({"handle": "tab-3"})));
        assert_eq!((s[n - 1].0.as_str(), s[n - 1].1.as_str()), ("DELETE", "/window"));
        assert_eq!(c.transport().current, None, "no window is current once its window is closed");
        assert_eq!(c.next_event(Duration::ZERO).unwrap().unwrap(), json!({"method": "Target.detachedFromTarget", "params": {"sessionId": "tab-3", "targetId": "tab-3"}}));
    }

    #[test]
    fn one_tab_is_the_current_window_without_asking() {
        // One window: it is the current one, so `GET /window` is a round trip for nothing.
        let mut c = cdp(|m, p, _| match (m, p) {
            ("GET", "/window/handles") => Ok(json!(["tab-9"])),
            _ => Ok(Value::Null),
        });
        let t = c.call(None, "Target.getTargets", json!({})).unwrap();
        assert_eq!(t["targetInfos"][0]["targetId"], "tab-9");
        assert_eq!(c.transport().current.as_deref(), Some("tab-9"));
        let paths: Vec<String> = sent(&c).into_iter().map(|s| s.1).collect();
        assert!(!paths.contains(&"/window".to_string()), "{paths:?}");
    }

    #[test]
    fn one_window_is_taken_as_blank_without_asking_its_address() {
        // A new session's only window is blank: `GET /url` is a round trip for nothing.
        let mut c = cdp(|m, p, _| match (m, p) {
            ("GET", "/window/handles") => Ok(json!(["tab-9"])),
            _ => Ok(Value::Null),
        });
        let t = c.call(None, "Target.getTargets", json!({})).unwrap();
        assert_eq!(t, json!({"targetInfos": [{"targetId": "tab-9", "type": "page", "url": "about:blank"}]}));
        let paths: Vec<String> = sent(&c).into_iter().map(|s| s.1).collect();
        assert_eq!(paths, ["/window/handles"], "{paths:?}");
    }

    #[test]
    fn one_window_that_has_navigated_is_asked_its_address() {
        // Only a new session's window is blank: once a page has been opened in it, it has that
        // page's address.
        let mut c = cdp(|m, p, _| match (m, p) {
            ("GET", "/window/handles") => Ok(json!(["tab-9"])),
            ("GET", "/url") => Ok(json!("https://example.test/")),
            _ => Ok(Value::Null),
        });
        c.call(None, "Target.getTargets", json!({})).unwrap();
        c.call(Some("tab-9"), "Page.navigate", json!({"url": "https://example.test/"})).unwrap();
        let t = c.call(None, "Target.getTargets", json!({})).unwrap();
        assert_eq!(t, json!({"targetInfos": [{"targetId": "tab-9", "type": "page", "url": "https://example.test/"}]}));
    }

    #[test]
    fn no_windows_leaves_no_current_window() {
        let mut c = cdp(|m, p, _| match (m, p) {
            ("GET", "/window/handles") => Ok(json!([])),
            _ => Ok(Value::Null),
        });
        let t = c.call(None, "Target.getTargets", json!({})).unwrap();
        assert_eq!(t, json!({"targetInfos": []}));
        assert_eq!(c.transport().current, None);
    }

    /// A click that opens a dialog: Safari holds up every command but the dialog's own until it is
    /// answered. `tabs_after` is the window list once it is answered.
    fn dialog_driver(tabs_after: &'static [&'static str]) -> impl FnMut(&str, &str, &Value) -> Result<Value, WdError> {
        let mut open = false;
        let mut accepted = false;
        move |m, p, _| match (m, p) {
            ("POST", "/actions") if !open && !accepted => {
                open = true;
                Ok(Value::Null)
            }
            ("GET", "/alert/text") if open => Ok(json!("Sure?")),
            ("POST", "/alert/accept") if open => {
                open = false;
                accepted = true;
                Ok(Value::Null)
            }
            (_, "/alert/text") => Err(WdError::new("no such alert", "")),
            _ if open => Err(WdError::new("unexpected alert open", "")),
            ("GET", "/window/handles") if accepted => Ok(json!(tabs_after)),
            ("GET", "/window/handles") => Ok(json!(["tab-1"])),
            _ => Ok(Value::Null),
        }
    }

    #[test]
    fn a_click_that_opened_a_dialog_asks_for_no_tabs_while_it_is_open() {
        let mut c = cdp(dialog_driver(&["tab-1"]));
        let m = "Input.dispatchMouseEvent";
        let opening = |e: &Value| e["method"] == "Page.javascriptDialogOpening";
        let a = c
            .calls(Some("tab-1"), &[(m, json!({"type": "mousePressed", "x": 1, "y": 1})), (m, json!({"type": "mouseReleased", "x": 1, "y": 1}))], &opening)
            .unwrap();
        assert!(matches!(a, crate::chrome::Answer::Stopped(_)), "the dialog went untold");
        let before: Vec<String> = sent(&c).into_iter().map(|s| s.1).collect();
        assert!(!before.contains(&"/window/handles".to_string()), "tabs asked while the dialog was open: {before:?}");
    }

    #[test]
    fn a_tab_a_dialogs_click_opened_is_told_of_once_the_dialog_is_answered() {
        // The skip only defers the look: the click that opened the dialog also opened tab-2.
        let mut c = cdp(dialog_driver(&["tab-1", "tab-2"]));
        // Know the tabs first (a look only tells of a change against a known list).
        c.call(None, "Target.getTargets", json!({})).unwrap();
        let m = "Input.dispatchMouseEvent";
        let opening = |e: &Value| e["method"] == "Page.javascriptDialogOpening";
        c.calls(Some("tab-1"), &[(m, json!({"type": "mousePressed", "x": 1, "y": 1})), (m, json!({"type": "mouseReleased", "x": 1, "y": 1}))], &opening)
            .unwrap();
        c.call(Some("tab-1"), "Page.handleJavaScriptDialog", json!({"accept": true})).unwrap();
        // Any command inside the watch window looks for tabs.
        c.call(Some("tab-1"), "Runtime.evaluate", json!({"expression": "1"})).ok();
        let mut told = false;
        while let Some(e) = c.next_event(Duration::ZERO).unwrap() {
            told |= e["method"] == "Target.targetCreated" && e["params"]["targetInfo"]["targetId"] == "tab-2";
        }
        assert!(told, "tab-2 was never told of");
    }

    #[test]
    fn what_needs_no_command_is_answered_here() {
        let mut c = cdp(|_, _, _| Ok(Value::Null));
        for m in ["Target.setDiscoverTargets", "Page.enable", "Network.enable", "Page.screencastFrameAck"] {
            assert_eq!(c.call(Some("tab-1"), m, json!({})).unwrap(), json!({}), "{m}");
        }
        assert_eq!(c.call(None, "Browser.getVersion", json!({})).unwrap(), json!({"product": "Safari/26.1", "userAgent": ""}));
        // The top frame alone: frames are not read across origins on Safari.
        assert_eq!(c.call(Some("tab-1"), "Page.getFrameTree", json!({})).unwrap(), json!({"frameTree": {"frame": {"id": "tab-1", "url": ""}, "childFrames": []}}));
        assert!(sent(&c).is_empty());
    }

    /// The calls `texts` sent together, all answered: their results.
    fn batch(c: &mut Cdp<Classic<Fake>>, calls: &[(&str, Value)]) -> Value {
        match c.calls(Some("tab-1"), calls, &|_| false).unwrap() {
            crate::chrome::Answer::Reply(v) | crate::chrome::Answer::Stopped(v) => v,
        }
    }

    fn handles(list: &'static [&'static str]) -> impl FnMut(&str, &str, &Value) -> Result<Value, WdError> {
        move |m, p, _| match (m, p) {
            ("GET", "/window/handles") => Ok(json!(list)),
            _ => Ok(Value::Null),
        }
    }

    #[test]
    fn a_click_is_one_sequence_of_a_mouse_pointers_actions() {
        let mut c = cdp(handles(&["tab-1"]));
        let m = "Input.dispatchMouseEvent";
        let r = batch(
            &mut c,
            &[(m, json!({"type": "mouseMoved", "x": 10.4, "y": 20.6})), (m, json!({"type": "mousePressed", "x": 10, "y": 21, "clickCount": 1})), (m, json!({"type": "mouseReleased", "x": 10, "y": 21}))],
        );
        assert_eq!(r, json!({}));
        let s = sent(&c);
        assert_eq!((s[0].0.as_str(), s[0].1.as_str()), ("POST", "/actions"));
        assert_eq!(
            s[0].2,
            json!({"actions": [{"type": "pointer", "id": "mouse", "parameters": {"pointerType": "mouse"}, "actions": [
                {"type": "pointerMove", "x": 10, "y": 21, "duration": 0},
                {"type": "pointerDown", "button": 0},
                {"type": "pointerUp", "button": 0},
            ]}]})
        );
        // Then whether it opened a dialog, and whether it opened (or closed) a tab.
        assert_eq!(s[1].1, "/alert/text");
        assert_eq!(s[2].1, "/window/handles");
        assert_eq!(s.len(), 3, "{s:?}");
    }

    #[test]
    fn a_dialog_a_click_opened_is_told_of_with_the_clicks_answer() {
        // Safari answers the click as done, the prompt it opened open: the dialog is looked for
        // then, not found at the next command (typing into the prompt would be lost).
        let mut open = false;
        let mut c = cdp(move |m, p, _| match (m, p) {
            ("POST", "/actions") if !open => {
                open = true;
                Ok(Value::Null)
            }
            ("GET", "/alert/text") if open => Ok(json!("Your name?")),
            ("POST", "/alert/text") if open => Ok(Value::Null),
            (_, "/alert/text") => Err(WdError::new("no such alert", "")),
            ("GET", "/window/handles") => Ok(json!(["tab-1"])),
            _ if open => Err(WdError::new("unexpected alert open", "")),
            _ => Ok(Value::Null),
        });
        let m = "Input.dispatchMouseEvent";
        let opening = |e: &Value| e["method"] == "Page.javascriptDialogOpening";
        let a = c.calls(Some("tab-1"), &[(m, json!({"type": "mousePressed", "x": 1, "y": 1})), (m, json!({"type": "mouseReleased", "x": 1, "y": 1}))], &opening).unwrap();
        let crate::chrome::Answer::Stopped(e) = a else { panic!("the dialog went untold") };
        assert_eq!(e, json!({"method": "Page.javascriptDialogOpening", "sessionId": "tab-1", "params": {"type": "prompt", "message": "Your name?", "defaultPrompt": ""}}));
    }

    #[test]
    fn input_with_no_dialog_after_it_tells_of_none() {
        let mut c = cdp(|m, p, _| match (m, p) {
            (_, "/alert/text") => Err(WdError::new("no such alert", "")),
            _ => Ok(Value::Null),
        });
        batch(&mut c, &[("Input.dispatchKeyEvent", json!({"type": "keyDown", "key": "a"}))]);
        assert!(c.queued_event().is_none());
        assert!(!c.transport().dialog);
    }

    #[test]
    fn each_tab_has_its_own_mouse() {
        // Where the mouse is, is the tab's own, as over BiDi: a press in another tab at the same
        // point moves there first.
        let mut c = cdp(handles(&["tab-1", "tab-2"]));
        let m = "Input.dispatchMouseEvent";
        let press = [(m, json!({"type": "mousePressed", "x": 5, "y": 6})), (m, json!({"type": "mouseReleased", "x": 5, "y": 6}))];
        batch(&mut c, &press);
        c.calls(Some("tab-2"), &press, &|_| false).unwrap();
        let moves = |s: &(String, String, Value)| s.2["actions"][0]["actions"].as_array().map_or(0, |a| a.iter().filter(|a| a["type"] == "pointerMove").count());
        let s: Vec<_> = sent(&c).into_iter().filter(|s| s.1 == "/actions").collect();
        assert_eq!(s.len(), 2, "{s:?}");
        assert_eq!((moves(&s[0]), moves(&s[1])), (1, 1), "{s:?}");
        batch(&mut c, &press);
        let s: Vec<_> = sent(&c).into_iter().filter(|s| s.1 == "/actions").collect();
        assert_eq!(moves(&s[2]), 0, "tab-1's mouse is still where it was: {s:?}");
    }

    #[test]
    fn a_touch_is_the_mouse_on_a_mac() {
        // Safari on the Mac takes no touch input from WebDriver: a finger is the mouse.
        let mut c = cdp(handles(&["tab-1"]));
        let t = "Input.dispatchTouchEvent";
        batch(&mut c, &[(t, json!({"type": "touchStart", "touchPoints": [{"x": 5, "y": 6}]})), (t, json!({"type": "touchMove", "touchPoints": [{"x": 5, "y": 60}]})), (t, json!({"type": "touchEnd", "touchPoints": []}))]);
        let s = sent(&c);
        let source = &s[0].2["actions"][0];
        assert_eq!(source["parameters"]["pointerType"], json!("mouse"));
        assert_eq!(source["actions"].as_array().unwrap().len(), 4, "move, down, move, up: {source}");
    }

    #[test]
    fn typing_is_one_sequence_of_key_actions() {
        let mut c = cdp(handles(&["tab-1"]));
        let k = "Input.dispatchKeyEvent";
        batch(&mut c, &[(k, json!({"type": "keyDown", "key": "a", "text": "a"})), (k, json!({"type": "keyUp", "key": "a"})), (k, json!({"type": "keyDown", "key": "Enter", "text": "\r"})), (k, json!({"type": "keyUp", "key": "Enter"}))]);
        let s = sent(&c);
        assert_eq!(
            s[0].2,
            json!({"actions": [{"type": "key", "id": "keyboard", "actions": [
                {"type": "keyDown", "value": "a"}, {"type": "keyUp", "value": "a"},
                {"type": "keyDown", "value": "\u{E007}"}, {"type": "keyUp", "value": "\u{E007}"},
            ]}]})
        );
    }

    #[test]
    fn the_mouse_and_the_keyboard_go_in_turn() {
        let mut c = cdp(handles(&["tab-1"]));
        batch(&mut c, &[("Input.dispatchMouseEvent", json!({"type": "mousePressed", "x": 1, "y": 1})), ("Input.dispatchKeyEvent", json!({"type": "keyDown", "key": "b"})), ("Input.dispatchMouseEvent", json!({"type": "mouseReleased", "x": 1, "y": 1}))]);
        let ids: Vec<Value> = sent(&c).iter().filter(|s| s.1 == "/actions").map(|s| s.2["actions"][0]["id"].clone()).collect();
        assert_eq!(ids, [json!("mouse"), json!("keyboard"), json!("mouse")]);
    }

    #[test]
    fn webdriver_actions_sent_as_they_are_go_to_their_tab() {
        let mut c = cdp(handles(&["tab-1", "tab-2"]));
        let actions = json!([{"type": "pointer", "id": "mouse", "actions": [{"type": "pointerDown", "button": 0}]}]);
        c.call(None, "input.performActions", json!({"context": "tab-2", "actions": actions})).unwrap();
        let s = sent(&c);
        assert_eq!(s[0].2, json!({"handle": "tab-2"}));
        assert_eq!((s[1].1.as_str(), &s[1].2), ("/actions", &json!({"actions": actions})));
    }

    #[test]
    fn a_tab_input_opened_or_closed_is_told_of_before_the_inputs_answer() {
        let mut c = cdp(handles(&["tab-1", "tab-9"]));
        c.transport_mut().handles = vec!["tab-1".into(), "tab-2".into()];
        let m = "Input.dispatchMouseEvent";
        batch(&mut c, &[(m, json!({"type": "mousePressed", "x": 1, "y": 1})), (m, json!({"type": "mouseReleased", "x": 1, "y": 1}))]);
        let made = c.queued_event().unwrap();
        assert_eq!(made, json!({"method": "Target.targetCreated", "params": {"targetInfo": {"targetId": "tab-9", "type": "page", "url": ""}}}));
        let gone = c.queued_event().unwrap();
        assert_eq!(gone, json!({"method": "Target.detachedFromTarget", "params": {"sessionId": "tab-2", "targetId": "tab-2"}}));
        assert_eq!(c.transport().handles, ["tab-1", "tab-9"]);
    }

    /// safaridriver with a dialog open: every command but the dialog's own held up by it.
    fn with_dialog(kind: &'static str) -> impl FnMut(&str, &str, &Value) -> Result<Value, WdError> {
        let mut open = true;
        move |m, p, _| match (m, p) {
            ("GET", "/alert/text") if open => Ok(json!("Sure?")),
            // Text goes to a prompt alone.
            ("POST", "/alert/text") if open && kind == "prompt" => Ok(Value::Null),
            ("POST", "/alert/text") if open => Err(WdError::new("element not interactable", "")),
            ("POST", "/alert/accept" | "/alert/dismiss") if open => {
                open = false;
                Ok(Value::Null)
            }
            (_, "/alert/text" | "/alert/accept" | "/alert/dismiss") => Err(WdError::new("no such alert", "")),
            _ if open => Err(WdError::new("unexpected alert open", "")),
            _ => Ok(json!({"value": 2})),
        }
    }

    #[test]
    fn a_dialog_that_holds_a_call_up_is_told_of_and_ends_its_wait() {
        let mut c = cdp(with_dialog("confirm"));
        let opening = |e: &Value| e["method"] == "Page.javascriptDialogOpening";
        let a = c.call_until(Some("tab-1"), "Runtime.evaluate", json!({"expression": "1"}), &opening).unwrap();
        let crate::chrome::Answer::Stopped(e) = a else { panic!("the call's wait went on") };
        // An alert or a confirm (WebDriver tells them apart no more than that): two buttons.
        assert_eq!(e, json!({"method": "Page.javascriptDialogOpening", "sessionId": "tab-1", "params": {"type": "confirm", "message": "Sure?", "defaultPrompt": ""}}));
        // Told of once.
        let a = c.call_until(Some("tab-1"), "Runtime.evaluate", json!({"expression": "1"}), &opening).unwrap();
        assert!(matches!(a, crate::chrome::Answer::Reply(_)));
        // Answered: the page runs again.
        c.call(Some("tab-1"), "Page.handleJavaScriptDialog", json!({"accept": false, "promptText": ""})).unwrap();
        assert!(sent(&c).iter().any(|s| s.1 == "/alert/dismiss"));
        assert_eq!(c.next_event(Duration::ZERO).unwrap().unwrap()["method"], json!("Page.javascriptDialogClosed"));
        assert_eq!(c.call(Some("tab-1"), "Runtime.evaluate", json!({"expression": "1", "returnByValue": true})).unwrap(), json!({"result": {"value": 2}}));
    }

    #[test]
    fn a_prompt_is_one_that_takes_text_and_its_answer_is_typed_in_it() {
        let mut c = cdp(with_dialog("prompt"));
        let m = "Input.dispatchMouseEvent";
        batch(&mut c, &[(m, json!({"type": "mousePressed", "x": 1, "y": 1})), (m, json!({"type": "mouseReleased", "x": 1, "y": 1}))]);
        let e = c.queued_event().unwrap();
        assert_eq!(e["params"]["type"], json!("prompt"));
        c.call(Some("tab-1"), "Page.handleJavaScriptDialog", json!({"accept": true, "promptText": "Ann"})).unwrap();
        // (Input being recent, each call is followed by a look for tabs.)
        let s: Vec<_> = sent(&c).into_iter().filter(|s| s.1 != "/window/handles").collect();
        let n = s.len();
        assert_eq!((s[n - 2].1.as_str(), &s[n - 2].2), ("/alert/text", &json!({"text": "Ann"})));
        assert_eq!(s[n - 1].1, "/alert/accept");
    }

    #[test]
    fn a_navigation_with_scripts_to_run_first_is_let_go_and_the_scripts_go_in_as_the_new_document_begins() {
        // Classic WebDriver answers a navigation once its page has loaded: past the moment a page
        // that builds a closed shadow root as it starts has built it, and the scripts every
        // document is to run first (the shadow root hook) go in on the next call. With such
        // scripts the navigation is let go at once (a page load time of a moment), the scripts
        // go in on looks at the new document, and the navigation is over when it has loaded.
        let mut looks = 0;
        let mut c = cdp(move |m, p, _| match (m, p) {
            ("POST", "/timeouts") => Ok(Value::Null),
            ("POST", "/url") => Err(WdError::new("timeout", "")),
            ("POST", "/execute/async") => {
                looks += 1;
                Ok(json!({"value": looks >= 3}))
            }
            _ => Ok(Value::Null),
        });
        c.call(Some("tab-1"), "Page.addScriptToEvaluateOnNewDocument", json!({"source": "window.hook = 1"})).unwrap();
        let r = c.call(Some("tab-1"), "Page.navigate", json!({"url": "http://x/"})).unwrap();
        assert_eq!(r, json!({"frameId": "", "loaderId": "1"}));
        assert_eq!(c.queued_event().unwrap()["method"], json!("Page.loadEventFired"));
        let s = sent(&c);
        let kinds: Vec<&str> = s.iter().map(|s| s.1.as_str()).collect();
        assert_eq!(kinds, ["/timeouts", "/url", "/execute/async", "/execute/async", "/execute/async", "/timeouts"], "{s:?}");
        assert!(!kinds.contains(&"/alert/text"), "a load that ran a script proves no dialog is open: no look for one");
        assert_eq!(s[0].2, json!({"pageLoad": EARLY_PAGE_LOAD_MS}));
        for look in &s[2..5] {
            assert_eq!(look.2["args"][1], json!(["window.hook = 1"]), "each look carries the scripts: {look:?}");
        }
        assert_eq!(s[5].2, json!({"pageLoad": PAGE_LOAD_MS}), "and the page load time is put back");
    }

    #[test]
    fn a_navigation_marks_the_document_it_leaves_before_it_goes() {
        // Safari runs a script on the page being left until the new one comes: that page has
        // loaded, and is not to be taken for the one asked for.
        let mut c = cdp(|m, p, _| match (m, p) {
            ("POST", "/url") => Err(WdError::new("timeout", "")),
            ("POST", "/execute/async") => Ok(json!({"value": true})),
            _ => Ok(Value::Null),
        });
        c.call(Some("tab-1"), "Page.addScriptToEvaluateOnNewDocument", json!({"source": "hook()"})).unwrap();
        // (The page there has been seen by a call.)
        c.call(Some("tab-1"), "Runtime.evaluate", json!({"expression": "1"})).unwrap();
        c.call(Some("tab-1"), "Page.navigate", json!({"url": "http://x/b"})).unwrap();
        let s = &sent(&c)[1..];
        let kinds: Vec<&str> = s.iter().map(|s| s.1.as_str()).collect();
        assert_eq!(kinds, ["/execute/sync", "/timeouts", "/url", "/execute/async", "/timeouts"]);
        assert_eq!(s[0].2, json!({"script": LEAVE_JS, "args": ["http://x/b"]}));
    }

    #[test]
    fn a_new_tabs_first_navigation_has_no_document_to_mark() {
        // A blank tab is never taken for a page: marking it is a round trip for nothing. Its
        // second navigation leaves a page.
        let mut c = cdp(|m, p, _| match (m, p) {
            ("POST", "/window/new") => Ok(json!({"handle": "tab-2"})),
            ("POST", "/execute/async") => Ok(json!({"value": true})),
            _ => Ok(Value::Null),
        });
        c.call(None, "Target.createTarget", json!({"url": "about:blank"})).unwrap();
        c.call(Some("tab-2"), "Page.addScriptToEvaluateOnNewDocument", json!({"source": "hook()"})).unwrap();
        let marks = |c: &Cdp<Classic<Fake>>| sent(c).iter().filter(|s| s.2["script"] == LEAVE_JS).count();
        c.call(Some("tab-2"), "Page.navigate", json!({"url": "http://x/a"})).unwrap();
        assert_eq!(marks(&c), 0);
        c.call(Some("tab-2"), "Page.navigate", json!({"url": "http://x/b"})).unwrap();
        assert_eq!(marks(&c), 1);
    }

    #[test]
    fn a_look_at_a_document_marked_as_left_is_not_loaded() {
        let rt = rquickjs::Runtime::new().unwrap();
        let ctx = rquickjs::Context::full(&rt).unwrap();
        ctx.with(|ctx| {
            // (This engine has no URL of its own; the addresses here are whole.)
            ctx.eval::<(), _>("globalThis.URL = function (to) { this.href = to; };").unwrap();
            // On a loaded page at `at`, going to `to`: whether a look then takes it as loaded.
            let looked = |at: &str, to: &str| -> bool {
                let js = format!(
                    "globalThis.location = {{href: '{at}'}}; globalThis.document = {{readyState: 'complete'}}; \
                     (function () {{ {LEAVE_JS} }})('{to}'); {LOADED_EXPRESSION}"
                );
                ctx.eval(js.as_str()).unwrap()
            };
            assert!(!looked("http://x/a", "http://x/b"));
            assert!(!looked("http://x/a", "http://x/a"), "the same address is loaded again");
            assert!(!looked("http://x/a", "http://x/b#c"));
            assert!(!looked("http://x/a#b", "http://x/a"));
            assert!(!looked("http://x/a#b", "http://x/a#b"), "the very same address is loaded again, fragment or not");
            // A place on the page already open: the document stays, and no other comes.
            assert!(looked("http://x/a", "http://x/a#b"));
            assert!(looked("http://x/a#b", "http://x/a#c"));
            // The new document carries no mark.
            assert!(ctx.eval::<bool, _>(format!("document = {{readyState: 'complete'}}; {LOADED_EXPRESSION}").as_str()).unwrap());
        });
    }

    #[test]
    fn a_navigation_with_scripts_to_run_first_that_failed_still_looks_for_a_dialog() {
        // Nothing proved the page ran a script, so a dialog is still looked for.
        let mut c = cdp(|m, p, _| match (m, p) {
            ("POST", "/url") => Err(WdError::new("unknown error", "gone")),
            ("GET", "/alert/text") => Ok(json!("Not found")),
            ("POST", "/alert/text") => Err(WdError::new("element not interactable", "")),
            _ => Ok(Value::Null),
        });
        c.call(Some("tab-1"), "Page.addScriptToEvaluateOnNewDocument", json!({"source": "window.hook = 1"})).unwrap();
        let r = c.call(Some("tab-1"), "Page.navigate", json!({"url": "http://x/"})).unwrap();
        assert_eq!(r, json!({"frameId": ""}));
        assert_eq!(c.queued_event().unwrap()["method"], json!("Page.javascriptDialogOpening"));
    }

    #[test]
    fn a_navigation_with_scripts_to_run_first_that_a_dialog_holds_up_ends_unloaded() {
        let mut c = cdp(|m, p, _| match (m, p) {
            ("POST", "/execute/async") => Err(WdError::new(HELD, "")),
            ("GET", "/alert/text") => Ok(json!("Sure?")),
            ("POST", "/alert/text") => Err(WdError::new("element not interactable", "")),
            _ => Ok(Value::Null),
        });
        c.call(Some("tab-1"), "Page.addScriptToEvaluateOnNewDocument", json!({"source": "window.hook = 1"})).unwrap();
        let r = c.call(Some("tab-1"), "Page.navigate", json!({"url": "http://x/"})).unwrap();
        assert_eq!(r, json!({"frameId": ""}));
    }

    #[test]
    fn a_dialog_that_held_a_navigation_up_ends_it_unloaded() {
        let mut c = cdp(with_dialog("alert"));
        let r = c.call_until(Some("tab-1"), "Page.navigate", json!({"url": "http://x/"}), &|_| false).unwrap();
        let crate::chrome::Answer::Reply(r) = r else { panic!() };
        assert_eq!(r, json!({"frameId": ""}));
        assert_eq!(c.queued_event().unwrap()["method"], json!("Page.javascriptDialogOpening"));
    }

    #[test]
    fn a_navigation_safari_answered_with_its_pages_dialog_open_ends_unloaded() {
        // Safari answers a navigation whose page alerted as it loaded as done: the alert is the
        // page's, its load still to come (the clearing of a site's storage from its "not found"
        // page dismisses it first, or the clearing script is what the alert holds up).
        let mut c = cdp(|m, p, _| match (m, p) {
            ("POST", "/url") => Ok(Value::Null),
            ("GET", "/alert/text") => Ok(json!("Not found")),
            ("POST", "/alert/text") => Err(WdError::new("element not interactable", "")),
            _ => Err(WdError::new("unexpected alert open", "")),
        });
        let r = c.call(Some("tab-1"), "Page.navigate", json!({"url": "http://x/.presto-clear-state"})).unwrap();
        assert_eq!(r, json!({"frameId": ""}));
        let e = c.queued_event().unwrap();
        assert_eq!((&e["method"], &e["params"]["message"]), (&json!("Page.javascriptDialogOpening"), &json!("Not found")));
        assert!(c.queued_event().is_none(), "no load");
    }

    #[test]
    fn a_tab_input_opened_is_looked_at_until_its_page_has_loaded() {
        // A tab a page opens is blank until its page answers, and classic WebDriver tells of no
        // load: a wait for news looks at the tab until its page has loaded.
        let mut looks = 0;
        let mut c = cdp(move |m, p, _| match (m, p) {
            ("GET", "/window/handles") => Ok(json!(["tab-1", "tab-9"])),
            ("POST", "/execute/sync") => {
                looks += 1;
                Ok(json!(looks > 1))
            }
            _ => Ok(Value::Null),
        });
        c.transport_mut().handles = vec!["tab-1".into()];
        let m = "Input.dispatchMouseEvent";
        batch(&mut c, &[(m, json!({"type": "mousePressed", "x": 1, "y": 1})), (m, json!({"type": "mouseReleased", "x": 1, "y": 1}))]);
        assert_eq!(c.queued_event().unwrap()["method"], json!("Target.targetCreated"));
        assert_eq!(c.next_event(Duration::from_millis(1)).unwrap(), None, "still blank");
        let s = sent(&c);
        let n = s.len();
        assert_eq!((s[n - 2].1.as_str(), &s[n - 2].2), ("/window", &json!({"handle": "tab-9"})));
        assert_eq!((s[n - 1].1.as_str(), &s[n - 1].2["script"]), ("/execute/sync", &json!(LOADED_JS)));
        assert_eq!(c.next_event(Duration::from_millis(1)).unwrap().unwrap(), json!({"method": "Page.loadEventFired", "sessionId": "tab-9", "params": {}}));
        // Loaded: looked at no more.
        let n = sent(&c).len();
        assert_eq!(c.next_event(Duration::ZERO).unwrap(), None);
        assert_eq!(sent(&c).len(), n);
    }

    #[test]
    fn a_tab_input_opened_that_cannot_be_switched_to_yet_is_looked_at_until_its_page_has_loaded() {
        // Safari lists a new tab's window before it can be switched to ("no such window"): not
        // yet ready, not gone, while it is listed.
        let mut refusals = 0;
        let mut c = cdp(move |m, p, b| match (m, p) {
            ("GET", "/window/handles") => Ok(json!(["tab-1", "tab-9"])),
            ("POST", "/window") if b["handle"] == "tab-9" && refusals < 2 => {
                refusals += 1;
                Err(WdError::new("no such window", ""))
            }
            ("POST", "/execute/sync") => Ok(json!(true)),
            _ => Ok(Value::Null),
        });
        c.transport_mut().handles = vec!["tab-1".into()];
        let m = "Input.dispatchMouseEvent";
        batch(&mut c, &[(m, json!({"type": "mousePressed", "x": 1, "y": 1})), (m, json!({"type": "mouseReleased", "x": 1, "y": 1}))]);
        assert_eq!(c.queued_event().unwrap()["method"], json!("Target.targetCreated"));
        assert_eq!(c.next_event(Duration::from_millis(1)).unwrap(), None, "not yet switched to");
        assert_eq!(c.next_event(Duration::from_millis(1)).unwrap(), None, "not yet switched to");
        assert_eq!(c.transport().opening.len(), 1);
        assert_eq!(c.next_event(Duration::from_millis(1)).unwrap().unwrap(), json!({"method": "Page.loadEventFired", "sessionId": "tab-9", "params": {}}));
        assert_eq!(c.transport().current.as_deref(), Some("tab-9"));
    }

    #[test]
    fn a_tab_that_cannot_be_switched_to_and_is_no_longer_listed_is_told_gone() {
        // The switch's "no such window" is looked into as a command's is: a tab no longer
        // listed is gone, and let go.
        let mut c = cdp(|m, p, _| match (m, p) {
            ("GET", "/window/handles") => Ok(json!(["tab-1"])),
            ("POST", "/window") => Err(WdError::new("no such window", "")),
            _ => Ok(Value::Null),
        });
        c.transport_mut().handles = vec!["tab-1".into(), "tab-9".into()];
        c.transport_mut().opening = vec![("tab-9".into(), Instant::now())];
        assert_eq!(c.next_event(Duration::ZERO).unwrap().unwrap(), json!({"method": "Target.detachedFromTarget", "params": {"sessionId": "tab-9", "targetId": "tab-9"}}));
        assert!(c.transport().opening.is_empty());
    }

    #[test]
    fn a_tab_input_opened_that_is_gone_or_never_loads_is_let_go() {
        let mut c = cdp(|m, p, _| match (m, p) {
            ("POST", "/execute/sync") => Err(WdError::new("no such window", "")),
            _ => Ok(Value::Null),
        });
        c.transport_mut().opening = vec![("tab-9".into(), Instant::now()), ("tab-8".into(), Instant::now() - OPENING_LOOK)];
        assert_eq!(c.next_event(Duration::ZERO).unwrap(), None);
        assert!(c.transport().opening.is_empty());
        assert_eq!(sent(&c).iter().filter(|s| s.1 == "/execute/sync").count(), 1, "the one past its time not looked at");
    }

    #[test]
    fn a_tracker_run_late_has_its_action_begin_where_its_document_began() {
        // Run before the page's own scripts (Chrome, Firefox), the tracker's action begins as the
        // document does; run here, at the first script after, it begins there too.
        let rt = rquickjs::Runtime::new().unwrap();
        let ctx = rquickjs::Context::full(&rt).unwrap();
        ctx.with(|ctx| {
            ctx.eval::<(), _>("globalThis.window = globalThis;").unwrap();
            let run = format!("(function () {{ {EVALUATE_JS} }})('window.__presto.marked', ['window.__presto = {{marked: 1234}}'], false, true, (r) => {{ globalThis.out = r; }}); out.value");
            assert_eq!(ctx.eval::<i32, _>(run.as_str()).unwrap(), 0);
            // A document's own tracker is left as it is from then on.
            ctx.eval::<(), _>("window.__presto.marked = 99").unwrap();
            assert_eq!(ctx.eval::<i32, _>(run.as_str()).unwrap(), 99);
        });
    }

    #[test]
    fn scripts_every_document_runs_first_are_sent_until_the_page_has_them() {
        let mut c = cdp(|_, _, _| Ok(json!({"value": 1})));
        c.call(Some("tab-1"), "Page.addScriptToEvaluateOnNewDocument", json!({"source": "window.t = 1"})).unwrap();
        for _ in 0..3 {
            c.call(Some("tab-1"), "Runtime.evaluate", json!({"expression": "1", "returnByValue": true})).unwrap();
        }
        let s = sent(&c);
        assert_eq!(s[0].2["args"][1], json!(["window.t = 1"]), "the first call installs them");
        assert_eq!(s[1].2["args"][1], json!(true), "then only asks that they are there");
        assert_eq!(s[2].2["args"][1], json!(true));
    }

    #[test]
    fn a_page_that_lacks_them_is_given_them_and_the_expression_still_runs_once_after() {
        // A new document (a link followed, a form posted): it answers that it has none, and the
        // call is made again with the scripts.
        let calls = std::rc::Rc::new(std::cell::Cell::new(0));
        let n = calls.clone();
        let mut c = cdp(move |_, _, _| {
            n.set(n.get() + 1);
            Ok(if n.get() == 2 { json!({"needPreload": true}) } else { json!({"value": n.get()}) })
        });
        c.call(Some("tab-1"), "Page.addScriptToEvaluateOnNewDocument", json!({"source": "window.t = 1"})).unwrap();
        c.call(Some("tab-1"), "Runtime.evaluate", json!({"expression": "1", "returnByValue": true})).unwrap();
        let r = c.call(Some("tab-1"), "Runtime.evaluate", json!({"expression": "2", "returnByValue": true})).unwrap();
        assert_eq!(r, json!({"result": {"value": 3}}));
        let s = sent(&c);
        assert_eq!(s.len(), 3, "{s:?}");
        assert_eq!((s[1].2["args"][0].clone(), s[1].2["args"][1].clone()), (json!("2"), json!(true)));
        assert_eq!((s[2].2["args"][0].clone(), s[2].2["args"][1].clone()), (json!("2"), json!(["window.t = 1"])));
        // And it has them from then on.
        c.call(Some("tab-1"), "Runtime.evaluate", json!({"expression": "3"})).unwrap();
        assert_eq!(sent(&c)[3].2["args"][1], json!(true));
    }

    #[test]
    fn a_script_added_later_and_another_tabs_page_are_sent_the_scripts() {
        let mut c = cdp(|_, _, _| Ok(json!({"value": 1})));
        c.call(Some("tab-1"), "Page.addScriptToEvaluateOnNewDocument", json!({"source": "a()"})).unwrap();
        c.call(Some("tab-1"), "Runtime.evaluate", json!({"expression": "1"})).unwrap();
        c.call(Some("tab-2"), "Runtime.evaluate", json!({"expression": "1"})).unwrap();
        c.call(Some("tab-1"), "Page.addScriptToEvaluateOnNewDocument", json!({"source": "b()"})).unwrap();
        c.call(Some("tab-1"), "Runtime.evaluate", json!({"expression": "1"})).unwrap();
        let s = sent(&c).into_iter().filter(|s| s.1 == "/execute/async").collect::<Vec<_>>();
        assert_eq!(s[1].2["args"][1], json!(["a()"]), "tab-2's page has not had them");
        assert_eq!(s[2].2["args"][1], json!(["a()", "b()"]), "the new script is for the page too");
    }

    #[test]
    fn the_evaluating_script_answers_that_a_page_lacks_the_scripts_without_running_the_expression() {
        let rt = rquickjs::Runtime::new().unwrap();
        let ctx = rquickjs::Context::full(&rt).unwrap();
        ctx.with(|ctx| {
            ctx.eval::<(), _>("globalThis.window = globalThis; globalThis.ran = 0;").unwrap();
            let run = |preload: &str| format!("globalThis.out = null; (function () {{ {EVALUATE_JS} }})('ran += 1', {preload}, false, true, (r) => {{ globalThis.out = r; }}); JSON.stringify(out)");
            assert_eq!(ctx.eval::<String, _>(run("true").as_str()).unwrap(), r#"{"needPreload":true}"#);
            assert_eq!(ctx.eval::<i32, _>("ran").unwrap(), 0);
            ctx.eval::<(), _>("window.__prestoPreloaded = true").unwrap();
            assert_eq!(ctx.eval::<String, _>(run("true").as_str()).unwrap(), r#"{"value":1}"#);
        });
    }

    #[test]
    fn a_screenshot_is_the_windows() {
        let mut c = cdp(|_, _, _| Ok(json!("iVBOR")));
        assert_eq!(c.call(Some("tab-1"), "Page.captureScreenshot", json!({"format": "png"})).unwrap(), json!({"data": "iVBOR"}));
        assert_eq!(sent(&c)[0], ("GET".to_string(), "/screenshot".to_string(), Value::Null));
    }

    #[test]
    fn a_sites_cookies_are_deleted_from_its_own_page() {
        let mut c = cdp(|_, _, _| Ok(Value::Null));
        c.call(Some("tab-1"), "Storage.clearDataForOrigin", json!({"origin": "http://x", "storageTypes": "all"})).unwrap();
        assert_eq!(sent(&c)[0], ("DELETE".to_string(), "/cookie".to_string(), Value::Null));
    }

    #[test]
    fn a_viewport_is_the_window_sized_around_it() {
        // The window's size is set: as much bigger than the viewport asked for as it is now.
        let mut c = cdp(|_, p, _| Ok(if p == "/execute/sync" { json!([0, 92]) } else { Value::Null }));
        c.call(Some("tab-1"), "Emulation.setDeviceMetricsOverride", json!({"width": 800, "height": 1280, "deviceScaleFactor": 0, "mobile": false})).unwrap();
        let s = sent(&c);
        assert_eq!((s[1].0.as_str(), s[1].1.as_str(), &s[1].2), ("POST", "/window/rect", &json!({"width": 800, "height": 1372})));
    }

    #[test]
    fn what_safari_cannot_do_says_so() {
        let mut c = cdp(|_, _, _| Ok(Value::Null));
        let cases = [
            ("Emulation.setDeviceMetricsOverride", json!({"width": 412, "height": 839, "deviceScaleFactor": 2.625, "mobile": true}), "phone"),
            ("Emulation.setTouchEmulationEnabled", json!({"enabled": true}), "phone"),
            ("Emulation.setUserAgentOverride", json!({"userAgent": "UA"}), "user agent"),
            ("Emulation.setEmulatedMedia", json!({}), "dark mode"),
            ("Emulation.setGeolocationOverride", json!({"latitude": 1.0}), "location"),
            ("Browser.setPermission", json!({"permission": {"name": "geolocation"}}), "permissions"),
            ("Network.emulateNetworkConditions", json!({"offline": true}), "airplane mode"),
            ("Page.startScreencast", json!({}), "recording"),
            ("Page.stopScreencast", json!({}), "recording"),
            ("Fetch.enable", json!({}), "Fetch.enable"),
        ];
        for (m, p, says) in cases {
            let e = c.call(Some("tab-1"), m, p).unwrap_err().to_string();
            assert!(e.contains(says) && e.contains("Safari"), "{m}: {e}");
        }
        assert!(sent(&c).is_empty());
    }

    #[test]
    fn a_tab_input_opens_a_moment_later_is_told_of_at_a_call_soon_after() {
        // Safari tells of a tab a link or window.open made a moment after the click's answer:
        // for a while after input, calls look for tabs too.
        let mut c = cdp(|m, p, _| match (m, p) {
            ("GET", "/window/handles") => Ok(json!(["tab-1", "tab-5"])),
            _ => Ok(json!({"value": 1})),
        });
        c.transport_mut().handles = vec!["tab-1".into()];
        c.call(Some("tab-1"), "Runtime.evaluate", json!({"expression": "1"})).unwrap();
        assert!(!sent(&c).iter().any(|s| s.1 == "/window/handles"), "no input yet: no look");
        c.transport_mut().watch_until = Some(std::time::Instant::now() + Duration::from_secs(5));
        c.call(Some("tab-1"), "Runtime.evaluate", json!({"expression": "1"})).unwrap();
        assert_eq!(c.queued_event().unwrap()["method"], json!("Target.targetCreated"));
        // Input starts the while.
        c.transport_mut().watch_until = None;
        c.call(Some("tab-1"), "Input.dispatchKeyEvent", json!({"type": "keyDown", "key": "a"})).unwrap();
        assert!(c.transport().watch_until.is_some_and(|t| t > std::time::Instant::now() + Duration::from_secs(4)));
        // Once over, calls look no more.
        c.transport_mut().watch_until = Some(std::time::Instant::now() - Duration::from_millis(1));
        let n = sent(&c).len();
        c.call(Some("tab-1"), "Runtime.evaluate", json!({"expression": "1"})).unwrap();
        assert_eq!(sent(&c).len(), n + 1);
    }

    #[test]
    fn a_tab_found_gone_by_a_call_is_told_of_whenever_it_closed() {
        // Safari's Back closes a tab a page opened by itself, long after any input: the call that
        // finds its window gone looks for tabs, and the tab's going is told of.
        let mut c = cdp(|m, p, _| match (m, p) {
            ("GET", "/window/handles") => Ok(json!(["tab-1"])),
            ("POST", "/execute/async") => Err(WdError::new("no such window", "")),
            _ => Ok(Value::Null),
        });
        c.transport_mut().handles = vec!["tab-1".into(), "tab-2".into()];
        // (Its call answers nothing, as Chrome's does on a tab that went meanwhile.)
        assert_eq!(c.call(Some("tab-2"), "Runtime.evaluate", json!({"expression": "1"})).unwrap(), Value::Null);
        assert_eq!(c.queued_event().unwrap(), json!({"method": "Target.detachedFromTarget", "params": {"sessionId": "tab-2", "targetId": "tab-2"}}));
        assert_eq!(c.transport().current, None);
    }

    #[test]
    fn a_tab_that_closed_itself_is_no_longer_the_current_window() {
        let mut c = cdp(handles(&["tab-1"]));
        c.transport_mut().handles = vec!["tab-1".into(), "tab-2".into()];
        c.transport_mut().current = Some("tab-2".into());
        c.call(None, "input.performActions", json!({"context": "tab-2", "actions": []})).unwrap();
        assert_eq!(c.transport().current, None);
        // The next call on a tab switches to its window (after the actions, the looks for a
        // dialog and for tabs).
        c.call(Some("tab-1"), "Page.captureScreenshot", json!({})).unwrap();
        assert_eq!(sent(&c)[3],("POST".to_string(), "/window".to_string(), json!({"handle": "tab-1"})));
    }

    #[test]
    fn input_and_a_call_after_it_go_in_turn_and_a_call_posted_is_answered_too() {
        let mut c = cdp(handles(&["tab-1"]));
        batch(&mut c, &[("Input.dispatchKeyEvent", json!({"type": "keyDown", "key": "a"})), ("Runtime.evaluate", json!({"expression": "1"}))]);
        let paths: Vec<String> = sent(&c).iter().map(|s| s.1.clone()).collect();
        assert_eq!(paths, ["/actions", "/execute/async", "/alert/text", "/window/handles"]);
        c.post(Some("tab-1"), "Page.captureScreenshot", json!({})).unwrap();
        // (Then, input being recent, a look for tabs.)
        let s = sent(&c);
        assert_eq!(s[s.len() - 2].1, "/screenshot");
    }

    #[test]
    fn a_call_on_another_tab_switches_to_its_window_first() {
        let mut c = cdp(|_, _, _| Ok(json!({"value": 1})));
        c.call(Some("tab-2"), "Runtime.evaluate", json!({"expression": "1"})).unwrap();
        c.call(Some("tab-2"), "Runtime.evaluate", json!({"expression": "1"})).unwrap();
        let s = sent(&c);
        assert_eq!((s[0].0.as_str(), s[0].1.as_str(), &s[0].2), ("POST", "/window", &json!({"handle": "tab-2"})));
        assert_eq!(s.len(), 3, "switched once: {s:?}");
        assert_eq!(c.transport().current.as_deref(), Some("tab-2"));
    }

    #[test]
    fn a_navigation_answers_once_loaded_and_its_load_is_an_event() {
        let mut c = cdp(|_, _, _| Ok(Value::Null));
        let r = c.call(Some("tab-1"), "Page.navigate", json!({"url": "http://x/"})).unwrap();
        assert_eq!(r["loaderId"].as_str().map(|s| !s.is_empty()), Some(true), "{r}");
        // Then whether its page opened a dialog as it loaded.
        assert_eq!(sent(&c), [("POST".to_string(), "/url".to_string(), json!({"url": "http://x/"})), ("GET".to_string(), "/alert/text".to_string(), Value::Null)]);
        let load = c.next_event(Duration::ZERO).unwrap().unwrap();
        assert_eq!(load, json!({"method": "Page.loadEventFired", "sessionId": "tab-1", "params": {}}));
    }

    #[test]
    fn a_navigation_that_fails_says_why_in_its_error_text() {
        let mut c = cdp(|_, _, _| Err(WdError::new("unknown error", "Could not connect to the server.")));
        let r = c.call(Some("tab-1"), "Page.navigate", json!({"url": "http://127.0.0.1:1/"})).unwrap();
        assert_eq!(r, json!({"frameId": "", "errorText": "unknown error: Could not connect to the server."}));
        assert_eq!(c.next_event(Duration::ZERO).unwrap(), None);
    }

    /// A Back on `tab-1` (`tab`: one a page opened): its answer, and the commands it sent.
    fn back(tab: bool, answer: impl FnMut(&str, &str, &Value) -> Result<Value, WdError> + 'static) -> (Result<Value, String>, Vec<(String, Value)>) {
        let mut c = cdp(answer);
        let r = c.call(Some("tab-1"), "browsingContext.traverseHistory", json!({"tab": tab})).map_err(|e| e.to_string());
        (r, sent(&c).into_iter().map(|(_, p, b)| (p, b)).collect())
    }

    #[test]
    fn a_back_is_webdrivers_own_and_a_page_slow_to_load_is_let_go_on_loading() {
        // A script's history.back() answers at once, and safaridriver, asked for a script as the
        // page then changes, can answer nothing ever again (28 of 278 Backs; none of 480 of its own).
        let went = json!({"result": {"value": "back"}});
        for slow in [false, true] {
            let (r, s) = back(false, move |_, p, _| if slow && p == "/back" { Err(WdError::new("timeout", "")) } else { Ok(Value::Null) });
            assert_eq!(r.unwrap(), went, "slow {slow}");
            assert_eq!(s, [("/timeouts".to_string(), json!({"pageLoad": 10_000})), ("/back".to_string(), Value::Null), ("/timeouts".to_string(), json!({"pageLoad": 300_000}))]);
        }
        let (r, _) = back(false, |_, p, _| if p == "/back" { Err(WdError::new("unknown error", "gone")) } else { Ok(Value::Null) });
        assert!(r.unwrap_err().contains("unknown error: gone"));
    }

    #[test]
    fn a_back_on_a_tab_a_page_opened_asks_first_whether_it_has_anywhere_to_go() {
        let (r, s) = back(true, |_, p, _| Ok(json!(p == "/execute/sync")));
        assert_eq!(r.unwrap(), json!({"result": {"value": "close"}}));
        assert_eq!(s.len(), 1, "{s:?}");
        let (r, s) = back(true, |_, _, _| Ok(json!(false)));
        assert_eq!(r.unwrap(), json!({"result": {"value": "back"}}));
        assert_eq!(s[2].0, "/back", "{s:?}");
    }

    #[test]
    fn a_back_that_closed_its_tab_or_met_a_dialog_has_gone_back() {
        for e in ["no such window", HELD] {
            let (r, _) = back(false, move |_, p, _| if p == "/back" { Err(WdError::new(e, "")) } else { Ok(Value::Null) });
            assert!(r.is_ok(), "{e}: {r:?}");
        }
    }

    fn sent(c: &Cdp<Classic<Fake>>) -> Vec<(String, String, Value)> {
        c.transport().driver.sent.clone()
    }

    #[test]
    fn a_page_script_is_run_in_the_page_and_its_value_comes_back() {
        let mut c = cdp(|_, _, _| Ok(json!({"value": {"state": [3, true]}})));
        let r = c.call(Some("tab-1"), "Runtime.evaluate", json!({"expression": "f()", "returnByValue": true, "awaitPromise": true})).unwrap();
        assert_eq!(r, json!({"result": {"value": {"state": [3, true]}}}));
        let s = sent(&c);
        assert_eq!(s.len(), 1, "{s:?}");
        assert_eq!((s[0].0.as_str(), s[0].1.as_str()), ("POST", "/execute/async"));
        // The expression, no script to install first, awaited, by value.
        assert_eq!(s[0].2["args"], json!(["f()", null, true, true]));
        assert!(s[0].2["script"].as_str().unwrap().contains("eval"));
    }

    #[test]
    fn a_script_that_throws_comes_back_as_cdp_exception_details() {
        let mut c = cdp(|_, _, _| Ok(json!({"thrown": "Error: boom"})));
        let r = c.call(Some("tab-1"), "Runtime.evaluate", json!({"expression": "boom()"})).unwrap();
        assert_eq!(r, json!({"exceptionDetails": {"text": "Error: boom"}}));
        // As a script safaridriver could not run is.
        let mut c = cdp(|_, _, _| Err(WdError::new("javascript error", "SyntaxError: Unexpected token")));
        let r = c.call(Some("tab-1"), "Runtime.evaluate", json!({"expression": "{"})).unwrap();
        assert_eq!(r, json!({"exceptionDetails": {"text": "javascript error: SyntaxError: Unexpected token"}}));
    }

    #[test]
    fn scripts_to_run_in_every_document_are_run_before_a_script_in_one_that_has_not_had_them() {
        // Classic WebDriver has no preload scripts: each script sent carries them, and the page
        // runs them first, once a document.
        let mut c = cdp(|_, _, _| Ok(json!({"value": null})));
        assert_eq!(c.call(Some("tab-1"), "Page.addScriptToEvaluateOnNewDocument", json!({"source": "track()"})).unwrap(), json!({"identifier": "1"}));
        // The same script again is the one already kept.
        c.call(Some("tab-1"), "Page.addScriptToEvaluateOnNewDocument", json!({"source": "track()"})).unwrap();
        c.call(Some("tab-1"), "Runtime.evaluate", json!({"expression": "1"})).unwrap();
        let s = sent(&c);
        assert_eq!(s.len(), 1, "kept here, nothing sent for them: {s:?}");
        assert_eq!(s[0].2["args"], json!(["1", ["track()"], false, false]));
    }

    #[test]
    fn there_are_no_isolated_worlds() {
        let mut c = cdp(|_, _, _| Ok(Value::Null));
        let e = c.call(Some("tab-1"), "Page.createIsolatedWorld", json!({"frameId": "f", "worldName": "presto"})).unwrap_err().to_string();
        assert!(e.contains("not on Safari"), "{e}");
        let e = c.call(Some("tab-1"), "Runtime.evaluate", json!({"expression": "1", "contextId": 3})).unwrap_err().to_string();
        assert!(e.contains("not on Safari"), "{e}");
        assert!(sent(&c).is_empty());
    }

    #[test]
    fn the_plain_navigation_switch_is_read_from_its_value() {
        assert!(nav_plain(Some("plain")));
        assert!(!nav_plain(None));
        assert!(!nav_plain(Some("")));
        assert!(!nav_plain(Some("Plain")));
    }

    #[test]
    fn a_look_is_loaded_by_its_answer_alone_or_by_the_first_of_its_report() {
        assert!(look_loaded(Some(&json!(true))));
        assert!(!look_loaded(Some(&json!(false))));
        assert!(look_loaded(Some(&json!([true, "complete", 1, 2, 3]))));
        assert!(!look_loaded(Some(&json!([false, "loading", null, null, null]))));
        assert!(!look_loaded(Some(&Value::Null)));
        assert!(!look_loaded(None));
    }

    #[test]
    fn a_look_line_gives_its_time_and_what_it_saw() {
        assert_eq!(
            look_line(2, 15, Some(&json!([false, "interactive", 120.5, 300, 0]))),
            "look 2 took 15 ms: loaded false readyState \"interactive\" responseEnd 120.5 domContentLoadedEventEnd 300 loadEventEnd 0"
        );
        assert_eq!(look_line(1, 3, Some(&json!(false))), "look 1 took 3 ms: loaded - readyState - responseEnd - domContentLoadedEventEnd - loadEventEnd -");
    }

    #[test]
    fn a_navigation_line_gives_its_time_and_its_answer() {
        assert_eq!(url_line(135, &Ok(Value::Null)), "POST /url took 135 ms and answered ok null");
        assert_eq!(url_line(9, &Err(WdError::new("timeout", ""))), "POST /url took 9 ms and answered error timeout");
    }

    #[test]
    fn timed_looks_ask_for_what_the_page_saw_and_end_when_it_has_loaded() {
        let mut looks = 0;
        let mut c = cdp(move |_, p, _| {
            assert_eq!(p, "/execute/async");
            looks += 1;
            Ok(json!({"value": [looks >= 5, "complete", 10, 20, 30]}))
        });
        assert!(c.transport_mut().install_looked(Some("tab-1"), true));
        let s = sent(&c);
        assert_eq!(s.len(), 5, "{s:?}");
        assert_eq!(s[0].2["args"][0], json!(DIAGNOSTIC_EXPRESSION));
        assert!(DIAGNOSTIC_EXPRESSION.contains(LOADED_EXPRESSION) && DIAGNOSTIC_EXPRESSION.contains("loadEventEnd"));
    }

    #[test]
    fn untimed_looks_ask_the_expression_alone() {
        let mut c = cdp(|_, _, _| Ok(json!({"value": true})));
        assert!(c.transport_mut().install_looked(Some("tab-1"), false));
        assert_eq!(sent(&c)[0].2["args"][0], json!(LOADED_EXPRESSION));
    }

    #[test]
    fn a_plain_navigation_waits_for_the_page_with_no_page_load_time_of_a_moment() {
        let mut c = cdp(|m, p, _| match (m, p) {
            ("POST", "/execute/async") => Ok(json!({"value": true})),
            _ => Ok(Value::Null),
        });
        c.transport_mut().plain = true;
        c.call(Some("tab-1"), "Page.addScriptToEvaluateOnNewDocument", json!({"source": "window.hook = 1"})).unwrap();
        let r = c.call(Some("tab-1"), "Page.navigate", json!({"url": "http://x/"})).unwrap();
        assert_eq!(r, json!({"frameId": "", "loaderId": "1"}));
        let kinds: Vec<String> = sent(&c).into_iter().map(|s| s.1).collect();
        assert_eq!(kinds, ["/url", "/execute/async"], "{kinds:?}");
    }
}
