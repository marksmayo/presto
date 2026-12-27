//! The tools the benchmark runs, and how each runs on this kind of host.

use crate::measure::Runner;
use crate::orchestrate::{newest_build, Tool, DEVICE};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Where the benchmark runs.
#[derive(Debug, Clone)]
pub enum Host {
    /// Windows, with the POSIX-only tools in this WSL distribution.
    WindowsWsl { distro: String },
    /// Linux or macOS: every tool natively.
    Unix,
}

/// Where each tool ran, for the results' notes.
pub fn where_tools_ran(host: &Host, platform: Platform) -> String {
    match (host, platform) {
        (Host::WindowsWsl { distro }, Platform::Android | Platform::Ios) => format!(
            "speedrun (which runs on macOS/Linux only) and presto's Linux build (a supplement, not scored) in WSL ({distro}); maestro-runner natively on Windows (its Linux build cannot forward ports through WSL to the Windows adb server); Maestro (Java 17) and Appium (Node.js, the server in the test's process) natively on Windows; presto natively on Windows. All drive the same emulator through the same Windows adb server."
        ),
        (Host::Unix, Platform::Android) => "Every tool natively on the host, driving the same emulator through the same adb server.".into(),
        (Host::Unix, Platform::Ios) => "Every tool natively on the Mac, driving the same simulator; each tool's runs in a block of their own, every other tool's test runner stopped first.".into(),
        (_, Platform::Web) => where_web_tools_ran(Browser::from_env()),
    }
}

/// The browser a web field drives: Chrome, unless PRESTO_BENCH_WEB_BROWSER names Firefox or Safari.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Browser {
    Chrome,
    Firefox,
    Safari,
}

impl Browser {
    /// The browser called `name` (any case), if it is one a web field drives.
    pub fn named(name: &str) -> Option<Browser> {
        match name.to_ascii_lowercase().as_str() {
            "chrome" => Some(Browser::Chrome),
            "firefox" => Some(Browser::Firefox),
            "safari" => Some(Browser::Safari),
            _ => None,
        }
    }

    /// The browser a setting names, Chrome when it names none (or one there is no field for).
    pub fn parse(setting: Option<&str>) -> Browser {
        setting.and_then(Browser::named).unwrap_or(Browser::Chrome)
    }

    /// This run's: PRESTO_BENCH_WEB_BROWSER.
    pub fn from_env() -> Browser {
        Browser::parse(std::env::var("PRESTO_BENCH_WEB_BROWSER").ok().as_deref())
    }

    /// As a field's name has it: "Chrome", "Firefox", "Safari".
    pub fn name(self) -> &'static str {
        match self {
            Browser::Chrome => "Chrome",
            Browser::Firefox => "Firefox",
            Browser::Safari => "Safari",
        }
    }

    /// As settings and file names have it: "chrome", "firefox", "safari".
    pub fn id(self) -> &'static str {
        match self {
            Browser::Chrome => "chrome",
            Browser::Firefox => "firefox",
            Browser::Safari => "safari",
        }
    }
}

/// Where each tool ran in a web field, for the results' notes.
pub fn where_web_tools_ran(browser: Browser) -> String {
    match browser {
        Browser::Chrome => "Every tool natively on the host, each run driving a headless Chrome of its own (the same Chrome, in a 1280 x 800 window), against the same local server of the app.".into(),
        Browser::Firefox => "Every tool natively on the host, each run driving a headless Firefox of its own (the same pinned Firefox release, in a 1280 x 800 window; Playwright and e2e their own build of Firefox, Playwright's patched one, which stock Firefox cannot stand in for), against the same local server of the app.".into(),
        Browser::Safari => "Every tool natively on the host, one at a time (safaridriver drives one session at a time), each run driving the runner image's Safari in a 1280 x 800 window through safaridriver, against the same local server of the app.".into(),
    }
}

/// `where_web_tools_ran`, said with the idle between runs (`web_run_gap`) when there is one.
pub fn where_web_tools_ran_idling(browser: Browser, gap: std::time::Duration) -> String {
    let base = where_web_tools_ran(browser);
    if gap.is_zero() {
        return base;
    }
    format!("{base} Between runs the harness idles for {} s, outside any run's timer (not measured), so the browser has finished closing the last session: the same for every tool.", gap.as_secs_f64())
}

/// How long the harness idles between a web field's runs, outside any run's timer, from
/// PRESTO_BENCH_RUN_GAP_SECS (none when unset, not a number, or negative). Safari: a session started
/// within about 10 s of the last one ending waits for Safari to finish closing it (9 s against 0.9 s),
/// whichever tool starts it.
pub fn web_run_gap(env: &dyn Fn(&str) -> Option<String>) -> std::time::Duration {
    env("PRESTO_BENCH_RUN_GAP_SECS")
        .and_then(|v| v.trim().parse::<f64>().ok())
        .filter(|s| s.is_finite() && *s > 0.0)
        .map(std::time::Duration::from_secs_f64)
        .unwrap_or_default()
}

/// A Windows runner's "where each tool ran" with presto's native build as the field's
/// presto and its Linux build (in WSL) as the supplement: what results recorded before it
/// said becomes what a run now says.
pub fn native_windows_placement(old: &str) -> String {
    old.replace("presto and speedrun (which runs on macOS/Linux only) in WSL", "speedrun (which runs on macOS/Linux only) and presto's Linux build (a supplement, not scored) in WSL")
        .replace("presto-windows natively on Windows as a supplement", "presto natively on Windows")
}

impl Host {
    /// This machine: Windows with PRESTO_BENCH_WSL's distribution (default PrestoUbuntu),
    /// else Unix.
    pub fn here() -> Host {
        if cfg!(windows) {
            Host::WindowsWsl { distro: env_or("PRESTO_BENCH_WSL", "PrestoUbuntu") }
        } else {
            Host::Unix
        }
    }
}

/// The Maestro release every field runs (its latest, cli-2.12.1): unpacked into
/// bench/tools/maestro-<version> by the setup scripts.
pub const MAESTRO_VERSION: &str = "2.12.1";

pub fn env_or(k: &str, d: &str) -> String {
    std::env::var(k).unwrap_or_else(|_| d.to_string())
}

pub fn tools(repo: &Path, host: &Host) -> Vec<Tool> {
    // On Windows, speedrun (POSIX only) and presto's Linux build run in WSL, so they compare
    // like for like; on Linux and macOS everything runs natively.
    let (wsl, distro) = match host {
        Host::WindowsWsl { distro } => (Runner::Wsl { distro: distro.clone() }, distro.clone()),
        Host::Unix => (Runner::Native, String::new()),
    };
    let unix = matches!(host, Host::Unix);
    let flows = repo.join("bench").join("flows");
    let flows_s = flows.display().to_string();
    let to_wsl = |p: &Path| {
        if unix {
            return p.display().to_string();
        }
        let s = p.display().to_string().replace('\\', "/");
        match s.split_once(":/") {
            Some((drive, rest)) => format!("/mnt/{}/{rest}", drive.to_lowercase()),
            None => s,
        }
    };
    let unc = |linux: &str| if unix { linux.to_string() } else { format!(r"\\wsl.localhost\{distro}{}", linux.replace('/', r"\")) };
    // The newest build, whichever target dir it went to: a stale one measures old code.
    let presto = env_or(
        "PRESTO_WINDOWS_BIN",
        &newest_build(repo, "presto.exe").unwrap_or_else(|| repo.join("target").join("release").join("presto.exe")).display().to_string(),
    );
    let exe = if unix { "" } else { ".exe" };
    let mr = env_or("MAESTRO_RUNNER_BIN", &repo.join("bench").join("tools").join(format!("maestro-runner{exe}")).display().to_string());
    let mr_home = env_or("MAESTRO_RUNNER_HOME", &repo.parent().unwrap().join("maestro-runner").display().to_string());
    let mr_out = std::env::temp_dir().join("presto-bench-maestro-runner").display().to_string();
    let speedrun = env_or("SPEEDRUN_BIN", "/opt/bench/speedrun/speedrun-v0.2.11-linux-x86_64/speedrun");
    // On a Unix host, the newest build in this checkout, else PRESTO_LINUX_BIN.
    let local = || newest_build(repo, "presto").unwrap_or_else(|| repo.join("target").join("release").join("presto")).display().to_string();
    let presto_linux = env_or("PRESTO_LINUX_BIN", &if unix { local() } else { "/opt/bench/presto".into() });
    let app_flows = app_flows(repo);
    let tam_flows = repo.join("bench").join("tam-flows");
    // The app suites' flows folders by scenario prefix, as a native tool and as a WSL one sees them.
    let suites = |dirs: &[(&str, &Path)], wsl: bool| -> BTreeMap<String, String> {
        dirs.iter().map(|(k, d)| (k.to_string(), if wsl { to_wsl(d) } else { d.display().to_string() })).collect()
    };
    let maestro_suites = [("app", app_flows.as_path()), ("tam", tam_flows.as_path())];
    // Maestro itself, launched as its maestro.bat does, but straight into the JVM so the
    // process measured is the one doing the work.
    let maestro_home = PathBuf::from(env_or("MAESTRO_HOME", &repo.join("bench").join("tools").join(format!("maestro-{MAESTRO_VERSION}")).join("maestro").display().to_string()));
    let java = real_java(unix);
    let maestro = |args: &[&str]| -> Vec<String> {
        let mut v: Vec<String> = vec![java.clone(), "--enable-native-access=ALL-UNNAMED".into(), "-classpath".into()];
        v.push(maestro_home.join("lib").join("*").display().to_string());
        v.push("maestro.cli.AppKt".into());
        v.extend(args.iter().map(|a| a.to_string()));
        v
    };
    let appium_dir = repo.join("bench").join("appium");
    let appium_home = PathBuf::from(env_or("APPIUM_HOME", &dirs_home().join(".appium").display().to_string()));
    let appium_run = appium_dir.join("run.mjs").display().to_string();
    // Raw UiAutomator: Kotlin instrumentation tests (apk/), run through `am instrument` by run.mjs.
    let uia_dir = repo.join("bench").join("uiautomator");
    let uia_run = uia_dir.join("run.mjs").display().to_string();
    let uia_apks = uia_dir.join("apk").join("build").join("outputs").join("apk");
    // Tester Army's e2e and Software Mansion's Argent: tests of their own, one folder per suite.
    let e2e_dir = repo.join("bench").join("e2e");
    let e2e_run = e2e_dir.join("run.mjs").display().to_string();
    let argent_dir = repo.join("bench").join("argent");
    let argent_cli = argent_dir.join("node_modules").join("@swmansion").join("argent").join("dist").join("cli.js").display().to_string();
    let own_suites = |dir: &Path| suites(&[("app", dir.join("app").as_path()), ("tam", dir.join("tam").as_path())], false);
    let mut all = vec![
        Tool {
            name: "presto-windows".into(),
            runner: Runner::Native,
            test_argv: vec![presto.clone(), "test".into(), "--no-ansi".into(), "--device".into(), DEVICE.into()],
            version_argv: vec![presto.clone(), "--version".into()],
            env: vec![],
            flows_dir: flows_s.clone(),
            suite_dirs: suites(&maestro_suites, false),
            flow_ext: "yaml".into(),
            skips: vec![],
            install_files: vec![presto],
            agent_processes: vec!["dev.presto.agent".into(), "presto-agent".into()],
            flow_variant: None,
        },
        Tool {
            name: "maestro-runner".into(),
            runner: Runner::Native,
            test_argv: vec![mr.clone(), "--device".into(), DEVICE.into(), "test".into(), "--output".into(), mr_out],
            version_argv: vec![mr.clone(), "--version".into()],
            env: vec![
                ("MAESTRO_RUNNER_HOME".into(), mr_home.clone()),
                ("MAESTRO_RUNNER_NO_TELEMETRY".into(), "1".into()),
                ("MAESTRO_RUNNER_NO_UPDATE_CHECK".into(), "1".into()),
            ],
            flows_dir: flows_s.clone(),
            suite_dirs: suites(&maestro_suites, false),
            flow_ext: "yaml".into(),
            skips: vec![],
            install_files: vec![mr, Path::new(&mr_home).join("drivers").join("android").display().to_string()],
            agent_processes: vec!["dev.devicelab.driver.android".into()],
            flow_variant: None,
        },
        Tool {
            name: "speedrun".into(),
            runner: wsl.clone(),
            test_argv: vec![speedrun.clone(), "test".into(), "--no-ansi".into(), "--device".into(), DEVICE.into()],
            version_argv: vec![speedrun.clone(), "--version".into()],
            env: vec![("SPEEDRUN_NO_UPDATE_CHECK".into(), "1".into()), ("CI".into(), "1".into())],
            flows_dir: to_wsl(&flows),
            suite_dirs: suites(&maestro_suites, true),
            flow_ext: "yaml".into(),
            skips: vec![],
            install_files: vec![unc(&speedrun)],
            agent_processes: vec!["speedrun-agent".into()],
            flow_variant: None,
        },
        Tool {
            name: "presto".into(),
            runner: wsl,
            test_argv: vec![presto_linux.clone(), "test".into(), "--no-ansi".into(), "--device".into(), DEVICE.into()],
            version_argv: vec![presto_linux.clone(), "--version".into()],
            env: vec![],
            flows_dir: to_wsl(&flows),
            suite_dirs: suites(&maestro_suites, true),
            flow_ext: "yaml".into(),
            skips: vec![],
            install_files: vec![unc(&presto_linux)],
            agent_processes: vec!["dev.presto.agent".into(), "presto-agent".into()],
            flow_variant: None,
        },
        Tool {
            name: "maestro".into(),
            runner: Runner::Native,
            test_argv: maestro(&["test", "--device", DEVICE]),
            version_argv: maestro(&["--version"]),
            env: vec![
                ("MAESTRO_CLI_NO_ANALYTICS".into(), "1".into()),
                ("MAESTRO_CLI_ANALYSIS_NOTIFICATION_DISABLED".into(), "true".into()),
                ("MAESTRO_DISABLE_UPDATE_CHECK".into(), "true".into()),
            ],
            flows_dir: flows_s.clone(),
            suite_dirs: suites(&maestro_suites, false),
            flow_ext: "yaml".into(),
            skips: vec![],
            // Its lib/ folder; the Java 17 runtime it needs is not counted.
            install_files: vec![maestro_home.display().to_string()],
            agent_processes: vec!["dev.mobile.maestro".into()],
            flow_variant: None,
        },
        Tool {
            name: "appium".into(),
            runner: Runner::Native,
            test_argv: vec!["node".into(), appium_run.clone()],
            version_argv: vec!["node".into(), appium_run, "--version".into()],
            env: vec![("APPIUM_HOME".into(), appium_home.display().to_string()), ("PRESTO_BENCH_DEVICE".into(), DEVICE.into())],
            flows_dir: flows_s.clone(),
            // Its tests are code, not flow files: the Speedrun Bench app's flows and Tester Army's
            // mobile benchmark have Appium versions (app/scenarios.mjs and tam/scenarios.mjs, run
            // from their folders); the invalid flow does not.
            suite_dirs: suites(&[("app", appium_dir.join("app").as_path()), ("tam", appium_dir.join("tam").as_path())], false),
            flow_ext: "yaml".into(),
            skips: vec!["invalid".into()],
            // The server and its UiAutomator2 driver; the Node.js runtime is not counted.
            install_files: vec![appium_dir.join("node_modules").display().to_string(), appium_home.display().to_string()],
            agent_processes: vec!["io.appium.uiautomator2.server".into(), "io.appium.settings".into()],
            flow_variant: None,
        },
        Tool {
            name: "uiautomator".into(),
            runner: Runner::Native,
            test_argv: vec!["node".into(), uia_run.clone()],
            version_argv: vec!["node".into(), uia_run, "--version".into()],
            env: vec![("PRESTO_BENCH_DEVICE".into(), DEVICE.into())],
            flows_dir: flows_s.clone(),
            // Its tests are code: a test per scenario of Settings, the Speedrun Bench app (run from
            // app/) and Tester Army's mobile benchmark (from tam/); the invalid flow has none.
            suite_dirs: suites(&[("app", uia_dir.join("app").as_path()), ("tam", uia_dir.join("tam").as_path())], false),
            flow_ext: "yaml".into(),
            skips: vec!["invalid".into()],
            // The app and its test APK (the library is in the second); adb and the Node.js runtime are not counted.
            install_files: vec![uia_apks.join("debug").join("apk-debug.apk").display().to_string(), uia_apks.join("androidTest").join("debug").join("apk-debug-androidTest.apk").display().to_string()],
            agent_processes: vec!["dev.presto.uia".into(), "dev.presto.uia.test".into()],
            flow_variant: None,
        },
        Tool {
            name: "e2e".into(),
            runner: Runner::Native,
            test_argv: vec!["node".into(), e2e_run.clone()],
            version_argv: vec!["node".into(), e2e_run, "--version".into()],
            env: vec![("PRESTO_BENCH_DEVICE".into(), DEVICE.into())],
            flows_dir: e2e_dir.join("settings").display().to_string(),
            suite_dirs: own_suites(&e2e_dir),
            flow_ext: "e2e.ts".into(),
            // A test is code: there is no flow file with an unknown command to reject.
            skips: vec!["invalid".into()],
            // The SDK, runner and mobile engine (agent-device); the Node.js runtime is not counted.
            install_files: vec![e2e_dir.join("node_modules").display().to_string()],
            agent_processes: vec![],
            flow_variant: None,
        },
        Tool {
            name: "argent".into(),
            runner: Runner::Native,
            test_argv: vec!["node".into(), argent_cli.clone(), "e2e".into(), "run".into(), "--device".into(), DEVICE.into(), "--platform".into(), "android".into()],
            version_argv: vec!["node".into(), argent_cli, "--version".into()],
            env: vec![("ARGENT_TELEMETRY".into(), "0".into())],
            flows_dir: argent_dir.join("settings").display().to_string(),
            suite_dirs: own_suites(&argent_dir),
            flow_ext: "yaml".into(),
            skips: vec![],
            // The CLI, tool-server and its bundled binaries; the Node.js runtime is not counted.
            install_files: vec![argent_dir.join("node_modules").display().to_string()],
            // Its devtools app, run as an instrumentation that holds the UiAutomation connection.
            agent_processes: vec!["com.argent.androiddevtools".into()],
            flow_variant: None,
        },
    ];
    // The native Windows build is a Windows host's supplement.
    if unix {
        all.retain(|t| t.name != "presto-windows");
    }
    all
}

/// Speedrun's own benchmark app (github.com/hubastard/speedrun, bench/app): its flows, run from
/// that checkout next to this repository, with its prebuilt APK installed.
pub fn app_flows(repo: &Path) -> PathBuf {
    PathBuf::from(env_or(
        "PRESTO_BENCH_APP_FLOWS",
        &repo.parent().unwrap().join("speedrun").join("bench").join("app").join("flows").display().to_string(),
    ))
}

/// The JVM itself, not the PATH's redirector to it (see orchestrate::java_home).
fn real_java(unix: bool) -> String {
    std::process::Command::new("java")
        .args(["-XshowSettings:properties", "-version"])
        .output()
        .ok()
        .and_then(|o| crate::orchestrate::java_home(&String::from_utf8_lossy(&o.stderr)))
        .map(|h| Path::new(&h).join("bin").join(if unix { "java" } else { "java.exe" }).display().to_string())
        .unwrap_or_else(|| "java".into())
}

fn dirs_home() -> PathBuf {
    PathBuf::from(std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")).unwrap_or_default())
}


/// The platform the tools drive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    Android,
    /// A booted iOS simulator on a Mac.
    Ios,
    /// Web pages in Chrome: a field of its own, with its own tools.
    Web,
}

/// The web field's tools: each drives a headless Chrome of its own, natively on every host (no
/// device, no WSL), on Tester Army's web benchmark (bench/web-flows; the tools whose tests are
/// code, their own ports of those flows). Its scenarios are `web/<flow>`. A phone field emulates
/// the phone PRESTO_BENCH_EMULATE names (bench/web/phones.json).
/// An A/B job adds the base build's presto, PRESTO_WEB_BASE_BIN (`with_ab_base`).
pub fn web_tools(repo: &Path) -> Vec<Tool> {
    let base = std::env::var("PRESTO_WEB_BASE_BIN").ok().filter(|s| !s.is_empty());
    let all = if web_on_android() {
        web_android_tools(repo)
    } else {
        let phone = std::env::var("PRESTO_BENCH_EMULATE").ok().filter(|s| !s.is_empty());
        web_tools_in(repo, phone.as_deref(), Browser::from_env())
    };
    with_ab_base(all, base.as_deref())
}

/// `web_tools_for` in the browser given. In Firefox: presto `--device firefox`, the code tools
/// told so (PRESTO_BENCH_WEB_BROWSER), and no Maestro (its web mode drives Chrome only, through
/// chromedriver and CDP). In Safari (desktop only): presto `--device safari` and Selenium, the
/// two that drive Safari through safaridriver; Playwright's WebKit is not Safari, and the rest
/// have no Safari mode.
pub fn web_tools_in(repo: &Path, phone: Option<&str>, browser: Browser) -> Vec<Tool> {
    let mut all = web_tools_for(repo, phone);
    if browser == Browser::Safari {
        if phone.is_some() {
            return vec![];
        }
        all.retain(|t| t.name == "presto" || t.name == "selenium");
        for t in &mut all {
            match t.name.as_str() {
                "presto" => t.test_argv.splice(3..3, ["--device".to_string(), "safari".to_string()]).for_each(drop),
                _ => t.env.push(("PRESTO_BENCH_WEB_BROWSER".into(), browser.id().into())),
            }
        }
        return all;
    }
    if browser == Browser::Firefox {
        // (WebdriverIO's, Vibium's and chromedp's ports drive Chrome only so far.)
        all.retain(|t| t.name != "maestro" && t.name != "webdriverio" && t.name != "vibium" && t.name != "chromedp");
        for t in &mut all {
            match t.name.as_str() {
                "presto" => t.test_argv.splice(3..3, ["--device".to_string(), "firefox".to_string()]).for_each(drop),
                _ => t.env.push(("PRESTO_BENCH_WEB_BROWSER".into(), browser.id().into())),
            }
        }
    }
    all
}

/// Whether the web field is on Chrome on an Android device (PRESTO_BENCH_WEB_DEVICE=android).
pub fn web_on_android() -> bool {
    std::env::var("PRESTO_BENCH_WEB_DEVICE").is_ok_and(|d| d == "android")
}

/// The web field on Chrome on an Android device (PRESTO_BENCH_WEB_DEVICE=android; the device
/// the run's --device names): presto `--device android:<serial>`, Maestro through Chrome the
/// app (bench/web/maestro-android.mjs: its web mode drives a desktop Chrome only), the code
/// tools told the serial (PRESTO_BENCH_ANDROID), and Appium, whose tests are the Selenium
/// port's (bench/web/appium). Cypress cannot drive a device, nor e2e Chrome there: not in it. The flows' phone copies
/// are the Pixel 7's, whose screen the device's is.
pub fn web_android_tools(repo: &Path) -> Vec<Tool> {
    let web = repo.join("bench").join("web");
    let on_device = ("PRESTO_BENCH_ANDROID".to_string(), DEVICE.to_string());
    let maestro_home = PathBuf::from(env_or("MAESTRO_HOME", &repo.join("bench").join("tools").join(format!("maestro-{MAESTRO_VERSION}")).join("maestro").display().to_string()));
    let maestro_bin = maestro_home.join("bin").join(if cfg!(windows) { "maestro.bat" } else { "maestro" });
    // Cypress drives no device; e2e's web engine needs a fresh browser context per attempt, which
    // Chrome on Android cannot make, and its persistent mode fails there ("the default context
    // identity is unavailable").
    // WebdriverIO's, Vibium's and chromedp's ports drive desktop Chrome only so far.
    let mut all: Vec<Tool> = web_tools_for(repo, None).into_iter().filter(|t| t.name != "cypress" && t.name != "e2e" && t.name != "webdriverio" && t.name != "vibium" && t.name != "chromedp").collect();
    for t in &mut all {
        t.flow_variant = Some("android".into());
        match t.name.as_str() {
            "presto" => {
                t.test_argv.splice(3..3, ["--device".to_string(), format!("android:{DEVICE}")]);
            }
            "maestro" => {
                let run = web.join("maestro-android.mjs").display().to_string();
                t.test_argv = vec!["node".into(), run.clone()];
                t.version_argv = vec!["node".into(), run, "--version".into()];
                t.env.push(("MAESTRO_BIN".into(), maestro_bin.display().to_string()));
                t.env.push(on_device.clone());
            }
            _ => t.env.push(on_device.clone()),
        }
    }
    let appium_run = web.join("appium").join("run.mjs").display().to_string();
    let appium_home = PathBuf::from(env_or("APPIUM_HOME", &dirs_home().join(".appium").display().to_string()));
    let flows = repo.join("bench").join("web-flows");
    all.push(Tool {
        name: "appium".into(),
        runner: Runner::Native,
        test_argv: vec!["node".into(), appium_run.clone()],
        version_argv: vec!["node".into(), appium_run, "--version".into()],
        env: vec![("APPIUM_HOME".into(), appium_home.display().to_string()), on_device],
        flows_dir: flows.display().to_string(),
        suite_dirs: [("web".to_string(), flows.display().to_string())].into_iter().collect(),
        flow_ext: "yaml".into(),
        skips: vec![],
        // The Appium server and its UiAutomator2 driver (the mobile benchmark's install).
        install_files: vec![repo.join("bench").join("appium").join("node_modules").display().to_string(), appium_home.display().to_string()],
        agent_processes: vec![],
        flow_variant: Some("android".into()),
    });
    all
}

/// The field's tools and, given the base build's binary (an A/B job: web-bench's `ab_base`), a
/// second presto run from it (`AB_BASE`), told everything the field tells presto.
pub fn with_ab_base(tools: Vec<Tool>, base: Option<&str>) -> Vec<Tool> {
    with_ab_base_of(tools, base, "presto")
}

/// Which of the field's presto builds an Android A/B's base copies (android-bench's `ab_base`):
/// PRESTO_AB_BASE_OF, else `presto`. The Windows runner's field scores the native build,
/// `presto-windows` (#87).
pub fn ab_base_of(of: Option<String>) -> String {
    of.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| "presto".into())
}

/// `with_ab_base`, the base copying the field's tool named `of`.
pub fn with_ab_base_of(mut tools: Vec<Tool>, base: Option<&str>, of: &str) -> Vec<Tool> {
    let Some(bin) = base else { return tools };
    if let Some(v) = tools.iter().find(|t| t.name == of) {
        let mut b = v.clone();
        b.name = crate::orchestrate::AB_BASE.into();
        b.test_argv[0] = bin.into();
        b.version_argv = vec![bin.into(), "--version".into()];
        b.install_files = vec![bin.into()];
        tools.push(b);
    }
    tools
}

/// Why Maestro cannot be measured on Chrome 158 and later on Android: what its report says.
const MAESTRO_NO_TREE: &str = "maestro, which reads the page through Android's accessibility tree: from Chrome 158 an \
ordinary tab builds that tree only while an accessibility service runs, and Maestro's driver (its UiAutomation) \
suppresses every accessibility service while it is connected, so it sees no page";

/// The Android field's tools that can read the browser whose `dumpsys package` text this is, and
/// why the rest cannot: Maestro from Chrome 158 (Chromium 79d81f252e11). With no version (adb not
/// answering), every tool.
pub fn without_unreadable(all: Vec<Tool>, dumpsys: &str) -> (Vec<Tool>, Option<String>) {
    let major = dumpsys.lines().find_map(|l| l.trim().strip_prefix("versionName=")).and_then(|v| v.split('.').next()?.trim().parse::<u32>().ok());
    if major.is_some_and(|m| m >= 158) {
        (all.into_iter().filter(|t| t.name != "maestro").collect(), Some(MAESTRO_NO_TREE.to_string()))
    } else {
        (all, None)
    }
}

/// A run's tools (tools_for) and why any are left out: in the web field on a device
/// (PRESTO_BENCH_WEB_DEVICE=android), those that cannot read its browser (the package
/// PRESTO_ANDROID_BROWSER names, else Chrome), whose `dumpsys package` text `dumpsys` gives.
pub fn field_tools(repo: &Path, host: &Host, platform: Platform, env: &dyn Fn(&str) -> Option<String>, dumpsys: &dyn Fn(&str) -> String) -> (Vec<Tool>, Option<String>) {
    let all = tools_for(repo, host, platform);
    if platform != Platform::Web || env("PRESTO_BENCH_WEB_DEVICE").as_deref() != Some("android") {
        return (all, None);
    }
    let pkg = env("PRESTO_ANDROID_BROWSER").map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).unwrap_or_else(|| "com.android.chrome".into());
    without_unreadable(all, &dumpsys(&pkg))
}

/// The browser a web field's tools drive, as its report names it: the label CI gives
/// (PRESTO_BENCH_BROWSER), on a device (PRESTO_BENCH_WEB_DEVICE=android) with its browser's
/// version (android_field_browser), else headless Chrome.
pub fn web_browser_label(env: &dyn Fn(&str) -> Option<String>, dumpsys: &dyn Fn(&str) -> String) -> String {
    let label = env("PRESTO_BENCH_BROWSER");
    if env("PRESTO_BENCH_WEB_DEVICE").as_deref() == Some("android") {
        return android_field_browser(label.as_deref(), env("PRESTO_ANDROID_BROWSER").as_deref(), dumpsys);
    }
    label.unwrap_or_else(|| "headless Chrome, 1280 x 800 window".into())
}

/// A field's "Not measured" note: the one it was given (PRESTO_BENCH_NOT_MEASURED) and the one
/// found on the device, either or both.
pub fn not_measured(given: Option<String>, found: Option<String>) -> Option<String> {
    let parts: Vec<String> = [given, found].into_iter().flatten().filter(|s| !s.trim().is_empty()).collect();
    (!parts.is_empty()).then(|| parts.join("; "))
}

/// The Android field's browser label (PRESTO_BENCH_BROWSER) with the browser it ran: the
/// package's version (the first versionName in its `dumpsys package` text) and the package,
/// Chromium for a Chromium build (org.chromium.chrome). The label alone when there is none.
pub fn android_browser_named(label: &str, pkg: &str, dumpsys: &str) -> String {
    let version = dumpsys.lines().find_map(|l| l.trim().strip_prefix("versionName=")).map(str::trim).filter(|v| !v.is_empty());
    match version {
        Some(v) => {
            let name = if pkg.starts_with("org.chromium.") { "Chromium" } else { "Chrome" };
            format!("{label}: {name} {v} ({pkg})")
        }
        None => label.to_string(),
    }
}

/// The Android field's browser as its report names it: the label (PRESTO_BENCH_BROWSER) with
/// the browser package's version, the package PRESTO_ANDROID_BROWSER names (else Chrome's);
/// `dumpsys` is the device's `dumpsys package <pkg>` text.
pub fn android_field_browser(label: Option<&str>, pkg: Option<&str>, dumpsys: impl Fn(&str) -> String) -> String {
    let pkg = pkg.map(str::trim).filter(|s| !s.is_empty()).unwrap_or("com.android.chrome");
    android_browser_named(label.unwrap_or("Chrome on an Android device"), pkg, &dumpsys(pkg))
}

/// `adb -s <serial> shell dumpsys package <pkg>` with the adb at `adb`, for
/// android_field_browser: its output, nothing when adb cannot be run.
pub fn dumpsys_with<'a>(adb: &'a Path, serial: &'a str) -> impl Fn(&str) -> String + 'a {
    move |pkg| std::process::Command::new(adb).args(["-s", serial, "shell", "dumpsys", "package", pkg]).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default()
}

/// The phones a field can emulate, by name: their viewport (bench/web/phones.json has the rest).
fn phone_size(name: &str) -> (u32, u32) {
    match name {
        "pixel-7" => (412, 839),
        _ => (1280, 800),
    }
}

/// `web_tools` for a desktop field (`None`) or the phone named: every tool told it its own way
/// (presto `--emulate`, the code tools PRESTO_BENCH_EMULATE, Maestro the one setting its web
/// mode has, the window size).
pub fn web_tools_for(repo: &Path, phone: Option<&str>) -> Vec<Tool> {
    let flows = repo.join("bench").join("web-flows");
    let web = |dir: &Path| -> BTreeMap<String, String> { [("web".to_string(), dir.display().to_string())].into_iter().collect() };
    let presto = env_or(
        "PRESTO_WEB_BIN",
        &newest_build(repo, if cfg!(windows) { "presto.exe" } else { "presto" })
            .unwrap_or_else(|| repo.join("target").join("release").join(if cfg!(windows) { "presto.exe" } else { "presto" }))
            .display()
            .to_string(),
    );
    let maestro_home = PathBuf::from(env_or("MAESTRO_HOME", &repo.join("bench").join("tools").join(format!("maestro-{MAESTRO_VERSION}")).join("maestro").display().to_string()));
    let java = real_java(!cfg!(windows));
    let maestro = |args: &[&str]| -> Vec<String> {
        let mut v: Vec<String> = vec![java.clone(), "--enable-native-access=ALL-UNNAMED".into(), "-classpath".into()];
        v.push(maestro_home.join("lib").join("*").display().to_string());
        v.push("maestro.cli.AppKt".into());
        v.extend(args.iter().map(|a| a.to_string()));
        v
    };
    let screen = phone.map(phone_size).unwrap_or((1280, 800));
    let mut all = vec![
        Tool {
            name: "presto".into(),
            runner: Runner::Native,
            test_argv: vec![presto.clone(), "--platform".into(), "web".into(), "test".into(), "--no-ansi".into()],
            version_argv: vec![presto.clone(), "--version".into()],
            env: phone.map(|p| vec![("PRESTO_EMULATE".to_string(), p.to_string())]).unwrap_or_default(),
            flows_dir: flows.display().to_string(),
            suite_dirs: web(&flows),
            flow_ext: "yaml".into(),
            skips: vec![],
            install_files: vec![presto],
            agent_processes: vec![],
            flow_variant: phone.map(String::from),
        },
        Tool {
            name: "maestro".into(),
            runner: Runner::Native,
            // Its web mode: a flow's url: is its app; headless, as every tool here runs.
            // Its window the size every tool has (its own default is 1024 x 768): the desktop
            // field's 1280 x 800, or the phone's viewport (no touch or user agent in its web mode).
            test_argv: maestro(&["test", "--headless", "--screen-size", &format!("{}x{}", screen.0, screen.1)]),
            version_argv: maestro(&["--version"]),
            env: vec![
                ("MAESTRO_CLI_NO_ANALYTICS".into(), "1".into()),
                ("MAESTRO_CLI_ANALYSIS_NOTIFICATION_DISABLED".into(), "true".into()),
                ("MAESTRO_DISABLE_UPDATE_CHECK".into(), "true".into()),
            ],
            flows_dir: flows.display().to_string(),
            suite_dirs: web(&flows),
            flow_ext: "yaml".into(),
            skips: vec![],
            install_files: vec![maestro_home.display().to_string()],
            agent_processes: vec![],
            flow_variant: phone.map(String::from),
        },
    ];
    // The tools whose tests are code: each its own port of every flow in bench/web/<tool>, run by
    // its run.mjs given the flow's file name, from bench/web-flows like the rest.
    for name in ["playwright", "puppeteer", "selenium", "webdriverio", "vibium", "cypress", "e2e"] {
        let dir = repo.join("bench").join("web").join(name);
        let run = dir.join("run.mjs").display().to_string();
        all.push(Tool {
            name: name.into(),
            runner: Runner::Native,
            test_argv: vec!["node".into(), run.clone()],
            version_argv: vec!["node".into(), run, "--version".into()],
            env: phone.map(|p| vec![("PRESTO_BENCH_EMULATE".to_string(), p.to_string())]).unwrap_or_default(),
            flows_dir: flows.display().to_string(),
            suite_dirs: web(&flows),
            flow_ext: "yaml".into(),
            skips: vec![],
            // The library (Cypress's app binary is in its own cache, outside, and not counted);
            // the Node.js runtime and Chrome are not counted.
            install_files: vec![dir.join("node_modules").display().to_string()],
            agent_processes: vec![],
            flow_variant: phone.map(String::from),
        });
    }
    // chromedp: its tests are Go, one binary (bench/web/chromedp, built by setup-web.sh) run with the
    // flow's file name as run.mjs is; its install is that binary (Go and Chrome are not counted).
    let chromedp = repo.join("bench").join("web").join("chromedp").join(if cfg!(windows) { "chromedp-bench.exe" } else { "chromedp-bench" }).display().to_string();
    all.push(Tool {
        name: "chromedp".into(),
        runner: Runner::Native,
        test_argv: vec![chromedp.clone()],
        version_argv: vec![chromedp.clone(), "--version".into()],
        env: phone.map(|p| vec![("PRESTO_BENCH_EMULATE".to_string(), p.to_string())]).unwrap_or_default(),
        flows_dir: flows.display().to_string(),
        suite_dirs: web(&flows),
        flow_ext: "yaml".into(),
        skips: vec![],
        install_files: vec![chromedp],
        agent_processes: vec![],
        flow_variant: phone.map(String::from),
    });
    all
}

/// Whether an iOS field drives Safari: PRESTO_BENCH_IOS_BROWSER is `safari`, in any case.
pub fn ios_browser_is_safari(env: &dyn Fn(&str) -> Option<String>) -> bool {
    env("PRESTO_BENCH_IOS_BROWSER").is_some_and(|b| b.eq_ignore_ascii_case("safari"))
}

/// An iOS field's device line: the simulator, and in the Safari field (`safari`) what the tools drove
/// in it.
pub fn ios_device_label(simulator: String, safari: bool) -> String {
    if safari {
        format!("Safari on {simulator}")
    } else {
        simulator
    }
}

/// Whether PRESTO_BENCH_KEEP_ANIMATIONS (android-bench-windows's `animations` input) asks for the
/// device's animations to stay on: "true" or "1".
pub fn keeps_animations(v: Option<&str>) -> bool {
    matches!(v, Some("true" | "1"))
}

/// With `keep`, presto's tests leave the device's animation scales at 1.0 (`--keep-animations`;
/// presto turns them off for a run by default). Every presto build in the field, the A/B base
/// included, is told alike; nothing changes without it.
pub fn keep_animations(tools: &mut [Tool], keep: bool) {
    if !keep {
        return;
    }
    for t in tools.iter_mut().filter(|t| t.name.starts_with("presto")) {
        if let Some(at) = t.test_argv.iter().position(|a| a == "test") {
            t.test_argv.insert(at + 1, "--keep-animations".to_string());
        }
    }
}

/// The tools for a platform: on iOS, each told so its own way (a flag, or for the tools whose
/// tests are code, PRESTO_BENCH_PLATFORM). Agent memory is sampled through adb, so on iOS no
/// tool has device processes to sample; the native Windows build has no part (iOS is a Mac's).
pub fn tools_for(repo: &Path, host: &Host, platform: Platform) -> Vec<Tool> {
    // The iOS field of Safari (PRESTO_BENCH_IOS_BROWSER=safari): see `tools_for_in`.
    let safari = ios_browser_is_safari(&|k| std::env::var(k).ok());
    tools_for_in(repo, host, platform, safari)
}

/// `tools_for`, with the iOS field of Safari given (`safari`): the tools that can drive the
/// simulator's Safari, presto and Maestro, each on the web flows translated for it (the same
/// files for both: bench/web-flows/safari-ios), the field an iOS one otherwise (one simulator, a
/// tool at a time).
pub fn tools_for_in(repo: &Path, host: &Host, platform: Platform, safari: bool) -> Vec<Tool> {
    if platform == Platform::Web {
        return web_tools(repo);
    }
    let mut all = tools(repo, host);
    if platform == Platform::Android {
        // An A/B job (android-bench's ab_base): the base ref's build of the field's presto.
        let base = std::env::var("PRESTO_AB_BASE_BIN").ok().filter(|s| !s.is_empty());
        keep_animations(&mut all, keeps_animations(std::env::var("PRESTO_BENCH_KEEP_ANIMATIONS").ok().as_deref()));
        return with_ab_base_of(all, base.as_deref(), &ab_base_of(std::env::var("PRESTO_AB_BASE_OF").ok()));
    }
    if platform == Platform::Ios {
        all.retain(|t| t.name != "presto-windows" && t.name != "uiautomator");
        for t in &mut all {
            t.agent_processes.clear();
            // The Settings scenarios as iOS's Settings app has them (bench/flows-ios; e2e's and
            // Argent's own tests of it in their settings-ios).
            if t.flows_dir.ends_with("flows") || (t.name == "e2e" || t.name == "argent") && t.flows_dir.ends_with("settings") {
                t.flows_dir.push_str("-ios");
            }
            let ios = || ["--platform".to_string(), "ios".to_string()];
            match t.name.as_str() {
                // Global flags, before the command.
                "presto" | "maestro-runner" => t.test_argv.splice(1..1, ios()).for_each(drop),
                "speedrun" => {
                    let at = t.test_argv.iter().position(|a| a == "test").map_or(1, |i| i + 1);
                    t.test_argv.splice(at..at, ["-p".to_string(), "ios".to_string()]).for_each(drop);
                }
                "maestro" => {
                    let at = t.test_argv.iter().position(|a| a == "test").unwrap_or(t.test_argv.len());
                    t.test_argv.splice(at..at, ios()).for_each(drop);
                }
                "argent" => {
                    if let Some(i) = t.test_argv.iter().position(|a| a == "android") {
                        t.test_argv[i] = "ios".into();
                    }
                }
                _ => t.env.push(("PRESTO_BENCH_PLATFORM".into(), "ios".into())),
            }
            // Every tool has its own tests of iOS's Settings app (Appium's in run.mjs).
            // Argent's tests of five Speedrun app flows run adb scripts (dark mode, rotation, launch
            // arguments): Android's too.
            if t.name == "argent" {
                for s in ["app/appearance", "app/device", "app/inputs", "app/remember_me", "app/scripting"] {
                    t.skips.push(s.to_string());
                }
            }
        }
        if safari {
            // Safari: presto and Maestro, on the same translated flows (their `web/<flow>` scenarios).
            let flows = repo.join("bench").join("web-flows").join("safari-ios").display().to_string();
            all.retain(|t| t.name == "presto" || t.name == "maestro");
            for t in &mut all {
                t.flows_dir = flows.clone();
                t.suite_dirs = [("web".to_string(), flows.clone())].into_iter().collect();
            }
        }
    }
    all
}
