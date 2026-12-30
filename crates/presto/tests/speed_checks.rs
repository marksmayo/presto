//! The device tests' speed checks (common/speed.rs): required on one Android version, said on
//! the others, and tried again once before they count.

#[path = "common/speed.rs"]
mod speed;
use speed::{check, SPEED_SDK};
use std::cell::Cell;
use std::panic::catch_unwind;

/// Runs a check that misses `misses` times first: how often it ran.
fn runs(sdk: u32, misses: u32) -> u32 {
    let n = Cell::new(0);
    check(sdk, || {
        n.set(n.get() + 1);
        if n.get() <= misses { Err("too slow".into()) } else { Ok(()) }
    });
    n.get()
}

#[test]
fn a_speed_check_that_holds_runs_once() {
    assert_eq!(runs(SPEED_SDK, 0), 1);
    assert_eq!(runs(SPEED_SDK - 2, 0), 1);
}

#[test]
fn a_missed_speed_check_is_tried_once_more_and_then_counts_on_one_version() {
    assert_eq!(runs(SPEED_SDK, 1), 2);
    let e = catch_unwind(|| runs(SPEED_SDK, 2)).unwrap_err();
    let e = e.downcast_ref::<String>().unwrap();
    assert!(e.contains("too slow"), "{e}");
}

#[test]
fn a_missed_speed_check_does_not_fail_another_version() {
    assert_eq!(runs(SPEED_SDK - 2, 2), 1, "nothing to try again for");
    assert_eq!(runs(SPEED_SDK + 1, 2), 1);
}

#[test]
fn an_action_that_fails_in_a_speed_check_fails_on_every_version() {
    for sdk in [SPEED_SDK, SPEED_SDK - 2] {
        assert!(catch_unwind(|| check(sdk, || panic!("the element is not there"))).is_err(), "{sdk}");
    }
}
