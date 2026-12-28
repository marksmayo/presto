/// The device's API level.
pub fn sdk(adb: &presto::android::Adb) -> u32 {
    adb.shell("getprop ro.build.version.sdk").unwrap().trim().parse().unwrap()
}

/// What Settings calls the first row under "Network & internet": Android 11 has Wi‑Fi there (with a
/// hyphen that doesn't break), later ones Internet.
pub fn internet_row(adb: &presto::android::Adb) -> &'static str {
    if sdk(adb) <= 30 { "Wi\u{2011}Fi" } else { "Internet" }
}
