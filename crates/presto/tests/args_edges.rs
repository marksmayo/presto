//! The corners of the command line: aliases, attached values, `--`, and what each mistake says.

use presto::args::{parse, Command, Parsed, SessionCmd};

fn run(args: &[&str]) -> Parsed {
    let mut all = vec!["presto".to_string()];
    all.extend(args.iter().map(|s| s.to_string()));
    parse(all)
}

fn cli(args: &[&str]) -> presto::args::Cli {
    match run(args) {
        Parsed::Run(c) => c,
        other => panic!("{args:?}: {other:?}"),
    }
}

fn error(args: &[&str]) -> String {
    match run(args) {
        Parsed::Error(e) => e,
        other => panic!("{args:?} should fail: {other:?}"),
    }
}

fn test_args(args: &[&str]) -> presto::args::TestArgs {
    match cli(args).command {
        Command::Test(t) => *t,
        _ => panic!("not test"),
    }
}

#[test]
fn an_option_goes_by_its_aliases_too() {
    assert_eq!(cli(&["--udid", "emulator-5554", "devices"]).device.as_deref(), Some("emulator-5554"));
    let t = test_args(&["test", "--shards", "3", "--record", "--plain", "--test-output-dir", "out", "f.yaml"]);
    assert_eq!(t.shard_split, Some(3));
    assert!(t.video && t.no_ansi);
    assert_eq!(t.debug_output.as_deref(), Some(std::path::Path::new("out")));
}

#[test]
fn a_short_option_takes_its_value_attached_or_next_and_repeats() {
    let t = test_args(&["test", "-eA=1", "-e", "B=2", "-p", "web", "f.yaml"]);
    assert_eq!(t.env, ["A=1", "B=2"]);
    assert_eq!(cli(&["-pios", "devices"]).platform, "ios");
    assert!(test_args(&["test", "-c", "f.yaml"]).continuous);
}

#[test]
fn tags_are_split_on_commas_and_empty_ones_dropped() {
    let t = test_args(&["test", "--include-tags", "a,,b", "--exclude-tags=c", "--include-tags", "d", "f.yaml"]);
    assert_eq!(t.include_tags, ["a", "b", "d"]);
    assert_eq!(t.exclude_tags, ["c"]);
}

#[test]
fn after_two_dashes_everything_is_a_path_even_a_dash_word() {
    let t = test_args(&["test", "--", "--odd.yaml", "-", "help"]);
    let paths: Vec<_> = t.paths.iter().map(|p| p.to_string_lossy().into_owned()).collect();
    assert_eq!(paths, ["--odd.yaml", "-", "help"]);
}

#[test]
fn a_lone_dash_is_a_path_not_an_option() {
    let t = test_args(&["test", "-"]);
    assert_eq!(t.paths.len(), 1);
}

#[test]
fn an_unknown_short_option_is_named_with_its_dash() {
    let e = error(&["test", "-z"]);
    assert!(e.starts_with("error: unexpected argument '-z' found"), "{e}");
    assert!(e.contains("Usage: presto test [OPTIONS] [PATHS]..."), "{e}");
}

#[test]
fn a_flag_given_a_value_and_an_option_without_one_say_which() {
    assert!(error(&["test", "--video=yes"]).contains("unexpected value for '--video': it takes none"));
    let e = error(&["test", "--format"]);
    assert!(e.contains("a value is required for '--format <FORMAT>' but none was supplied"), "{e}");
    let e = error(&["test", "-e"]);
    assert!(e.contains("'--env <KEY=VALUE>'"), "{e}");
}

#[test]
fn a_number_that_is_not_one_is_refused_with_the_option_named() {
    let e = error(&["latency", "--count", "lots"]);
    assert!(e.contains("invalid value 'lots' for '--count': a whole number is needed"), "{e}");
}

#[test]
fn a_session_needs_a_command_and_the_command_must_exist() {
    let e = error(&["session"]);
    assert!(e.contains("a session command is required (start, log, save, clear, stop)"), "{e}");
    assert!(e.contains("Usage: presto session"), "{e}");
    assert!(error(&["session", "bogus"]).contains("unrecognized subcommand 'bogus'"));
}

#[test]
fn a_command_that_takes_one_path_refuses_two() {
    let e = error(&["screenshot", "a.png", "b.png"]);
    assert!(e.contains("unexpected argument 'b.png' found"), "{e}");
}

#[test]
fn a_session_save_keeps_its_path_and_serve_needs_its_app() {
    match cli(&["session", "save", "out.yaml"]).command {
        Command::Session(SessionCmd::Save { path }) => assert_eq!(path.to_string_lossy(), "out.yaml"),
        _ => panic!(),
    }
    assert!(error(&["session", "serve"]).contains("the option '--app <APP>' is required"));
}

#[test]
fn help_for_a_session_command_shows_its_own_usage() {
    match run(&["session", "start", "--help"]) {
        Parsed::Help(h) => {
            assert!(h.contains("Usage: presto session start [OPTIONS]"), "{h}");
            assert!(h.contains("--app <APP>"), "{h}");
            assert!(!h.contains("serve"), "the hidden command stays hidden");
        }
        other => panic!("{other:?}"),
    }
    match run(&["help", "session"]) {
        Parsed::Help(h) => {
            assert!(h.contains("Usage: presto session <COMMAND>"), "{h}");
            assert!(h.contains("Print help for a command"), "{h}");
            assert!(!h.contains("serve"), "{h}");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_web_options_are_global_and_kept() {
    let c = cli(&["--headed", "--emulate", "pixel-7", "--auto-start-emulator", "--start-emulator=Pixel", "devices"]);
    assert!(c.headed && c.auto_start_emulator);
    assert_eq!(c.emulate.as_deref(), Some("pixel-7"));
    assert_eq!(c.start_emulator.as_deref(), Some("Pixel"));
}

#[test]
fn a_run_on_no_devices_or_split_both_ways_is_refused() {
    for o in ["--shard-split", "--shard-all"] {
        let e = error(&["test", o, "0", "a.yaml"]);
        assert!(e.contains(&format!("'0' for '{o}'")) && e.contains("1 or more"), "{e}");
    }
    let e = error(&["test", "--shard-split", "2", "--shard-all", "2", "a.yaml"]);
    assert!(e.contains("--shard-split") && e.contains("--shard-all") && e.contains("together"), "{e}");
    assert_eq!(test_args(&["test", "--shard-all", "1", "a.yaml"]).shard_all, Some(1));
}
