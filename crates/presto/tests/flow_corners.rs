//! More corners of reading a flow file: what each mistake says, and the values that are read as
//! text.

use presto::flow::{parse_flow, Cmd};

fn cmds(yaml: &str) -> Vec<Cmd> {
    parse_flow(yaml, None).unwrap().commands.into_iter().map(|c| c.cmd).collect()
}

fn error(yaml: &str) -> String {
    match parse_flow(yaml, None) {
        Ok(f) => panic!("should not parse: {:?}", f.commands.into_iter().map(|c| c.cmd).collect::<Vec<_>>()),
        Err(e) => e.to_string(),
    }
}

#[test]
fn a_file_with_no_flow_in_it_is_not_one() {
    assert!(parse_flow("", None).is_err());
    assert!(parse_flow("# nothing but a comment\n", None).is_err());
}

#[test]
fn set_permissions_reads_the_permission_map() {
    let c = cmds("appId: a\n---\n- setPermissions:\n    appId: com.app\n    permissions:\n      location: allow\n      camera: deny\n");
    let Cmd::SetPermissions { app_id, permissions } = &c[0] else { panic!("{:?}", c[0]) };
    assert_eq!(app_id.as_deref(), Some("com.app"));
    assert_eq!(permissions, &[("location".to_string(), "allow".to_string()), ("camera".to_string(), "deny".to_string())]);
    let e = error("appId: a\n---\n- setPermissions:\n    permissions: all\n");
    assert!(e.contains("`permissions` must be a map"), "{e}");
}

#[test]
fn airplane_mode_is_on_or_off_and_nothing_else() {
    let e = error("appId: a\n---\n- setAirplaneMode: sideways\n");
    assert!(e.contains("`sideways` is not enabled or disabled"), "{e}");
}

#[test]
fn a_drag_from_a_point_to_a_point_reads_both() {
    let c = cmds("appId: a\n---\n- dragAndDrop:\n    from:\n      point: \"10,10\"\n    to:\n      point: \"90%,50%\"\n");
    let Cmd::DragAndDrop { from, to, .. } = &c[0] else { panic!("{:?}", c[0]) };
    assert_eq!(from.point.as_deref(), Some("10,10"));
    assert_eq!(to.point.as_deref(), Some("90%,50%"));
    assert!(from.selector.is_none());
    let e = error("appId: a\n---\n- dragAndDrop:\n    from:\n      point: [1, 2]\n    to: Bottom\n");
    assert!(e.contains("`point` must be x,y"), "{e}");
}

#[test]
fn a_flag_may_be_the_text_true_or_false_and_nothing_else_text() {
    let c = cmds("appId: a\n---\n- launchApp:\n    appId: com.app\n    clearState: \"true\"\n");
    let Cmd::LaunchApp(l) = &c[0] else { panic!("{:?}", c[0]) };
    assert!(l.clear_state);
    let e = error("appId: a\n---\n- launchApp:\n    appId: com.app\n    clearState: maybe\n");
    assert!(e.contains("`clearState` must be true or false, not maybe"), "{e}");
}

#[test]
fn a_number_must_be_a_whole_one_and_a_list_may_be_one_value() {
    let e = error("appId: a\n---\n- scrollUntilVisible:\n    element: Bottom\n    speed: fast\n");
    assert!(e.contains("`speed` must be a whole number, not fast"), "{e}");
    let c = cmds("appId: a\n---\n- travel:\n    points: \"1,2\"\n    speed: 5\n");
    let Cmd::Travel { points, .. } = &c[0] else { panic!("{:?}", c[0]) };
    assert_eq!(points, &["1,2".to_string()]);
}

#[test]
fn a_value_in_an_error_is_shown_as_the_flow_would_write_it() {
    let e = error("appId: a\n---\n- travel:\n    points: \"1,2\"\n    speed: [null, true, 3]\n");
    assert!(e.contains("[null, true, 3]"), "{e}");
    let e = error("appId: a\n---\n- travel:\n    points: \"1,2\"\n    speed: !custom 5\n");
    assert!(e.contains("!custom 5"), "{e}");
}
