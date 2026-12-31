//! TEMPORARY: what a swipe does on a slow Mac (removed before the pull request).
use presto::device::{Device, LaunchOptions, Lift};
use std::time::{Duration, Instant};

const LOG: &str = "window.log=[];addEventListener('touchmove',e=>log.push(['m',Math.round(e.timeStamp),Math.round(performance.now()),Math.round(e.touches[0].clientY)]),{passive:true});for(const k of ['touchstart','touchend','touchcancel','scrollend'])addEventListener(k,e=>log.push([k,Math.round(e.timeStamp),Math.round(performance.now()),Math.round(scrollY)]),{passive:true});(function f(){const y=Math.round(scrollY*10)/10;if(y!==window.ly){window.ly=y;log.push(['y',Math.round(performance.now()),y])}requestAnimationFrame(f)})();0";

#[test]
fn probe() {
    let Ok(secs) = std::env::var("PROBE_SECS") else { return };
    let fresh = std::env::var("PROBE_FRESH").is_ok();
    let path = presto::chrome::find_chrome().unwrap();
    let f = format!("file://{}/tests/fixtures/web/list.html", env!("CARGO_MANIFEST_DIR"));
    let until = Instant::now() + Duration::from_secs(secs.parse().unwrap());
    let mut ys: std::collections::BTreeMap<i32, u32> = Default::default();
    let mut d = None;
    while Instant::now() < until {
        if fresh { d = None; }
        let d = d.get_or_insert_with(|| presto::web::WebDevice::launch(&path, true).unwrap());
        d.launch_app(&f, &LaunchOptions { stop_app: true, ..Default::default() }).unwrap();
        d.evaluate(LOG).unwrap();
        d.swipe((300, 600), (300, 200), 300, Lift::Still).unwrap();
        std::thread::sleep(Duration::from_millis(500));
        let y = d.evaluate("scrollY").unwrap().as_f64().unwrap();
        if !(384.0..=386.0).contains(&y) { println!("OFF {y}: {}", d.evaluate("log").unwrap()); }
        *ys.entry(y as i32).or_default() += 1;
    }
    println!("YS {ys:?}");
}
