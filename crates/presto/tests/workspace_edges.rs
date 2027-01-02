//! The folder config's other forms, a linked folder of flows, and what `--continuous` watches.

use presto::workspace::{collect, snapshot};
use std::fs;

fn flow(dir: &std::path::Path, name: &str) {
    if let Some(p) = std::path::Path::new(name).parent() {
        fs::create_dir_all(dir.join(p)).unwrap();
    }
    fs::write(dir.join(name), "appId: a\n---\n- back\n").unwrap();
}

#[test]
fn a_config_may_give_one_glob_as_text_and_name_the_folder_for_its_output() {
    let d = tempfile::tempdir().unwrap();
    flow(d.path(), "a.yaml");
    flow(d.path(), "b.yaml");
    fs::write(d.path().join("config.yaml"), "flows: \"a.yaml\"\ntestOutputDir: out\n").unwrap();
    let sel = collect(&[d.path().to_path_buf()], &[], &[], None).unwrap();
    assert_eq!(sel.flows.len(), 1);
    assert_eq!(sel.flows[0].path.as_ref().unwrap().file_name().unwrap(), "a.yaml");
    assert_eq!(sel.test_output_dir, Some(d.path().join("out")));
}

#[cfg(unix)]
#[test]
fn a_linked_folder_is_followed_as_the_folder_it_links_to() {
    let d = tempfile::tempdir().unwrap();
    let real = tempfile::tempdir().unwrap();
    flow(real.path(), "inner.yaml");
    std::os::unix::fs::symlink(real.path(), d.path().join("linked")).unwrap();
    fs::write(d.path().join("config.yaml"), "flows:\n  - \"**\"\n").unwrap();
    let sel = collect(&[d.path().to_path_buf()], &[], &[], None).unwrap();
    let names: Vec<_> = sel.flows.iter().map(|f| f.path.as_ref().unwrap().file_name().unwrap().to_string_lossy().to_string()).collect();
    assert_eq!(names, ["inner.yaml"]);
}

#[test]
fn a_snapshot_has_every_flow_script_and_data_file_and_changes_when_one_does() {
    let d = tempfile::tempdir().unwrap();
    flow(d.path(), "a.yaml");
    flow(d.path(), "sub/b.yml");
    fs::write(d.path().join("sub").join("s.js"), "1").unwrap();
    fs::write(d.path().join("data.json"), "{}").unwrap();
    fs::write(d.path().join("notes.txt"), "x").unwrap();
    let before = snapshot(&[d.path().to_path_buf()]);
    let keys: Vec<_> = before.keys().map(|p| p.strip_prefix(d.path()).unwrap().to_string_lossy().replace('\\', "/")).collect();
    assert_eq!(keys, ["a.yaml", "data.json", "sub/b.yml", "sub/s.js"]);
    assert_eq!(snapshot(&[d.path().to_path_buf()]), before);
    fs::write(d.path().join("data.json"), "{\"more\": 1}").unwrap();
    assert_ne!(snapshot(&[d.path().to_path_buf()]), before);
}

#[test]
fn the_runs_own_report_is_not_a_change_to_the_watched_folder() {
    use presto::workspace::snapshot_but;
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("a.yaml"), "x").unwrap();
    let paths = [d.path().to_path_buf()];
    let (report, allure) = (d.path().join("report.json"), d.path().join("allure-results"));
    let before = snapshot_but(&paths, Some(&report));
    std::fs::write(&report, "{}").unwrap();
    assert_eq!(snapshot_but(&paths, Some(&report)), before, "a report file");
    std::fs::remove_file(&report).unwrap();
    std::fs::create_dir(&allure).unwrap();
    std::fs::write(allure.join("1-result.json"), "{}").unwrap();
    assert_eq!(snapshot_but(&paths, Some(&allure)), before, "a report folder");
    assert_ne!(snapshot_but(&paths, None), before, "with no report every file counts");
}
