//! The Android agent starts as an installed app's instrumentation in Windows builds (and in any
//! build with the `instrument` feature, which is how Linux's coverage run reaches that code); the
//! Linux and macOS builds are the app_process agent alone, so the release binary the install-size
//! medal measures carries none of it.

#[test]
fn only_windows_builds_and_the_instrument_feature_start_the_agent_as_an_instrumentation() {
    assert_eq!(cfg!(instrument), cfg!(windows) || cfg!(feature = "instrument"));
}

#[test]
fn the_embedded_agent_is_an_apk_exactly_when_it_starts_as_an_instrumentation() {
    let agent = presto::android::AGENT_JAR;
    if agent.is_empty() {
        return;
    }
    // A zip of one entry (the jar) or of two (the APK: its manifest too).
    let entries = u16::from_le_bytes(agent[agent.len() - 12..agent.len() - 10].try_into().unwrap());
    assert_eq!(entries, if cfg!(instrument) { 2 } else { 1 });
}

#[test]
fn every_source_the_instrumentation_build_replaces_is_one_of_the_jar_builds() {
    // agent/android/instr holds the Java files that differ in the APK, in place of those of the
    // same name in agent/android/src (and Instr, which only the APK has): a file renamed or
    // removed there must not leave a copy behind.
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../agent/android");
    let dir = |d: &str| -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(root.join(d).join("dev/presto/agent")).unwrap().flatten().map(|e| e.file_name().into_string().unwrap()).collect();
        names.sort();
        names
    };
    let (src, instr) = (dir("src"), dir("instr"));
    let strays: Vec<&String> = instr.iter().filter(|n| *n != "Instr.java" && !src.contains(n)).collect();
    assert!(strays.is_empty(), "no counterpart in agent/android/src: {strays:?}");
    assert!(instr.contains(&"Instr.java".to_string()));
}
