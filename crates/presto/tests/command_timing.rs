//! PRESTO_TIMINGS: each WebDriver command's own time, one line a command, on stderr.

use presto::safari::command_timing_line;

#[test]
fn a_command_says_its_time_its_method_and_its_path() {
    assert_eq!(command_timing_line("GET", "/status", 5), "timing: wd 5 ms GET /status");
}

#[test]
fn the_session_and_the_element_ids_are_left_out_so_the_same_command_reads_the_same() {
    assert_eq!(command_timing_line("POST", "/session/0A1B2C3D-4E5F/element/F00D-BEEF/value", 47), "timing: wd 47 ms POST /session/S/element/E/value");
    assert_eq!(command_timing_line("POST", "/session/0A1B2C3D-4E5F/execute/async", 120), "timing: wd 120 ms POST /session/S/execute/async");
    assert_eq!(command_timing_line("DELETE", "/session/0A1B2C3D-4E5F", 61), "timing: wd 61 ms DELETE /session/S");
}

#[test]
fn a_query_string_is_left_out_too() {
    assert_eq!(command_timing_line("GET", "/session/X/title?a=1", 9), "timing: wd 9 ms GET /session/S/title");
}
