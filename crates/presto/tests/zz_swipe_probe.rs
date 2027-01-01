//! TEMPORARY: what a swipe does in Chrome on an Android device (removed again).
use presto::device::{Device, LaunchOptions, Lift};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::time::Duration;

const LOG: &str = "window.log=[];addEventListener('touchmove',e=>log.push(['m',Math.round(e.timeStamp),Math.round(performance.now()),Math.round(e.touches[0].clientY)]),{passive:true});for(const k of ['touchstart','touchend','scrollend'])addEventListener(k,e=>log.push([k,Math.round(e.timeStamp),Math.round(performance.now()),Math.round(scrollY)]),{passive:true});(function f(){const y=Math.round(scrollY*10)/10;if(y!==window.ly){window.ly=y;log.push(['y',Math.round(performance.now()),y])}requestAnimationFrame(f)})();0";

fn serve(page: String) -> String {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let Ok(mut s) = s else { continue };
            let page = page.clone();
            std::thread::spawn(move || {
                let mut r = BufReader::new(s.try_clone().unwrap());
                loop {
                    let mut line = String::new();
                    if r.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" { break; }
                }
                let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}", page.len());
            });
        }
    });
    format!("http://127.0.0.1:{port}/")
}

fn sh(c: &str) -> String {
    String::from_utf8_lossy(&std::process::Command::new("sh").arg("-c").arg(c).output().unwrap().stdout).trim().to_string()
}

fn block(url: &str, name: &str, ys: &mut BTreeMap<i32, u32>) -> anyhow::Result<()> {
    if name.contains("noclock") { std::env::set_var("PROBE_NOCLOCK", "1") } else { std::env::remove_var("PROBE_NOCLOCK") }
    let mut d = presto::web::connect_as(&std::env::var("PROBE_DEVICE")?, true, None)?;
    let tops = "JSON.stringify({ih: innerHeight, vv: visualViewport.height, y: Math.round(scrollY)})";
    for _ in 0..6 {
        d.launch_app(url, &LaunchOptions { stop_app: true, ..Default::default() })?;
        d.evaluate(LOG)?;
        if name.starts_with("old") { std::thread::sleep(Duration::from_millis(5500)); }
        let before = d.evaluate(tops)?;
        let stall = name.starts_with("stall").then(|| std::thread::spawn(|| {
            let adb = sh("pgrep -f 'adb.*fork-server'");
            std::thread::sleep(Duration::from_millis(60));
            sh(&format!("kill -STOP {adb}"));
            std::thread::sleep(Duration::from_millis(600));
            sh(&format!("kill -CONT {adb}"));
        }));
        let r = d.swipe((200, 560), (200, 160), 300, Lift::Still);
        if let Some(s) = stall { s.join().unwrap(); }
        r?;
        std::thread::sleep(Duration::from_millis(1500));
        let y = d.evaluate("Math.round(scrollY)")?.as_f64().unwrap_or(-1.0) as i32;
        println!("SWIPE {name} {y}: {before} {} {}", d.evaluate(tops)?, d.evaluate("log.slice(0,12)")?);
        *ys.entry(y).or_default() += 1;
    }
    Ok(())
}

#[test]
fn probe() {
    let Ok(_) = std::env::var("PROBE_SECS") else { return };
    let rows: String = (1..=300).map(|i| format!("<div style='height:40px'>Row {i}</div>")).collect();
    let url = serve(format!("<!doctype html><meta name=viewport content='width=device-width'><title>List</title><body style='margin:0'>{rows}"));
    for (skew, names) in [(0i64, vec!["plain", "old", "stall-noclock", "stall", "plain", "old", "stall-noclock", "stall"]), (90, vec!["plain+90", "stall+90"]), (-90, vec!["plain-90", "stall-90"])] {
        if skew != 0 {
            sh("adb root; sleep 3; adb wait-for-device");
            println!("DATE {}", sh(&format!("adb shell settings put global auto_time 0; adb shell date @$(($(date +%s)+({skew})))")));
        }
        for name in names {
            let mut ys = BTreeMap::new();
            let e = block(&url, name, &mut ys);
            println!("YS {name} {ys:?} {e:?}");
        }
    }
}
