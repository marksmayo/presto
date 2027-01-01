//! TEMPORARY: what a swipe does in Chrome on an Android device (removed again).
use presto::device::{Device, LaunchOptions, Lift};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::time::{Duration, Instant};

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

fn block(url: &str, name: &str, ys: &mut BTreeMap<i32, u32>) -> anyhow::Result<()> {
    let mut d = presto::web::connect_as(&std::env::var("PROBE_DEVICE")?, true, None)?;
    for _ in 0..8 {
        d.launch_app(url, &LaunchOptions { stop_app: true, ..Default::default() })?;
        d.evaluate(LOG)?;
        d.swipe((200, 560), (200, 160), 300, Lift::Still)?;
        std::thread::sleep(Duration::from_millis(900));
        let y = d.evaluate("Math.round(scrollY)")?.as_f64().unwrap_or(-1.0) as i32;
        println!("SWIPE {name} {y}: {}", d.evaluate("log")?);
        *ys.entry(y).or_default() += 1;
    }
    Ok(())
}

#[test]
fn probe() {
    let Ok(secs) = std::env::var("PROBE_SECS") else { return };
    let rows: String = (1..=300).map(|i| format!("<div style='height:40px'>Row {i}</div>")).collect();
    let url = serve(format!("<!doctype html><meta name=viewport content='width=device-width'><title>List</title><body style='margin:0'>{rows}"));
    let until = Instant::now() + Duration::from_secs(secs.parse().unwrap());
    let mut ys = [BTreeMap::new(), BTreeMap::new()];
    let mut errors = 0;
    while Instant::now() < until && errors < 10 {
        for (i, (name, flags)) in [("on", ""), ("off", " --disable-features=ResamplingScrollEvents")].into_iter().enumerate() {
            std::env::set_var("PROBE_FLAGS", flags);
            if let Err(e) = block(&url, name, &mut ys[i]) { errors += 1; println!("ERR {name} {e:#}"); }
        }
        println!("YS on {:?} off {:?}", ys[0], ys[1]);
    }
}
