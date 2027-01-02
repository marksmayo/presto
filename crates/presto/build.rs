//! Builds the Android agent (agent/android) into a dex jar that the binary embeds.
//!
//! Windows builds, and any build with the `instrument` feature, embed a signed APK instead (the
//! agent as the instrumentation of an installed app: agent/android/instr holds the sources that
//! differ, and replaces those of the same name in agent/android/src). Every other build embeds
//! the jar, built from agent/android/src alone, as before. The cfg `instrument` says which.
//! PRESTO_AGENT_APK=<path> is the APK built elsewhere, as PRESTO_AGENT_JAR is the jar;
//! PRESTO_BUILD_APK=1 also builds the APK in a jar build (written to OUT_DIR, not embedded:
//! the Linux job's Windows build takes it from there).
//!
//! Needs a JDK (`javac`/`java` on PATH or in JAVA_HOME) and an Android SDK (ANDROID_HOME or
//! ANDROID_SDK_ROOT) with a platform and build-tools. PRESTO_AGENT_JAR=<path> uses a jar built
//! elsewhere instead (cross builds). Without either, the binary embeds an empty agent and
//! refuses Android devices at run time.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    compact_web_scripts();
    let instrument = env::var_os("CARGO_FEATURE_INSTRUMENT").is_some() || env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows");
    println!("cargo:rustc-check-cfg=cfg(instrument)");
    if instrument {
        println!("cargo:rustc-cfg=instrument");
    }
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    // The embedded agent is always presto-agent.jar: a jar, or (instrument) the APK.
    let out = out_dir.join("presto-agent.jar");
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let src = manifest.join("../../agent/android/src");
    let instr_src = manifest.join("../../agent/android/instr");
    println!("cargo:rerun-if-changed={}", src.display());
    println!("cargo:rerun-if-changed={}", instr_src.display());
    println!("cargo:rerun-if-env-changed=ANDROID_HOME");
    println!("cargo:rerun-if-env-changed=ANDROID_SDK_ROOT");
    println!("cargo:rerun-if-env-changed=PRESTO_AGENT_JAR");
    println!("cargo:rerun-if-env-changed=PRESTO_AGENT_APK");
    println!("cargo:rerun-if-env-changed=PRESTO_BUILD_APK");
    println!("cargo:rerun-if-env-changed=PRESTO_AGENT_GESTURE_LOG");
    println!("cargo:rerun-if-changed={}", manifest.join("../../agent/android/gesturelog").display());

    let prebuilt = env::var(if instrument { "PRESTO_AGENT_APK" } else { "PRESTO_AGENT_JAR" });
    if let Ok(prebuilt) = prebuilt {
        fs::copy(&prebuilt, &out).unwrap_or_else(|e| panic!("the prebuilt agent {prebuilt}: {e}"));
    } else if let Err(e) = build(&src, &instr_src, &out, instrument) {
        println!("cargo:warning=Android agent not built ({e}); Android devices will be refused");
        fs::write(&out, b"").unwrap();
    }
    if !instrument && env::var_os("PRESTO_BUILD_APK").is_some() {
        let apk = out_dir.join("presto-agent.apk");
        if let Err(e) = build(&src, &instr_src, &apk, true) {
            println!("cargo:warning=Android agent APK not built ({e})");
        }
    }
    embed_ios_agent();
    // macOS: the linker leaves out a dylib nothing calls into (std names libiconv), one load less
    // for dyld at every start. It keeps every dylib a symbol resolves to.
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rustc-link-arg-bins=-Wl,-dead_strip_dylibs");
    }
    // Windows: std imports ws2_32 (sockets) and bcrypt/bcryptprimitives (hash seeds) and the loader
    // maps all three before `main`, for a `--version` that uses none. Delay-loaded, each is mapped
    // at its first call, if a run makes one. They are system DLLs: always there.
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") && env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins=delayimp.lib");
        for dll in ["ws2_32.dll", "bcrypt.dll", "bcryptprimitives.dll"] {
            println!("cargo:rustc-link-arg-bins=/DELAYLOAD:{dll}");
        }
    }
    // `--version` names the agent: two builds with different agents push over each other's.
    let jar = fs::read(&out).unwrap();
    let hash = if instrument { content_id(&jar) } else { fnv1a(&jar) };
    println!("cargo:rustc-env=PRESTO_AGENT_HASH={hash:016x}");
    println!("cargo:rustc-env=PRESTO_AGENT_VERSION_CODE={}", version_code(&jar));
}

/// FNV-1a, as the agent's file name on the device uses (`android::fnv1a`).
/// The scripts the web device runs in a page, and the JS prelude, into OUT_DIR without their comment lines and
/// indentation (the binary carries them; the sources keep their comments). Lines stay lines, so
/// no statement relies on a semicolon a join would need.
fn compact_web_scripts() {
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    for name in ["web_screen.js", "web_tracker.js", "prelude.js", "mcp_tools.json", "web_console.js"] {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join(name);
        println!("cargo:rerun-if-changed={}", src.display());
        let text = fs::read_to_string(&src).unwrap_or_else(|e| panic!("{}: {e}", src.display()));
        let compact: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with("//")).collect();
        pack(&out, &format!("{name}.z"), compact.join("\n").as_bytes());
    }
    // The other texts the binary carries, as the sources hold them (line ends as LF).
    for (src, packed) in [("datafaker/data.txt", "faker_data.txt.z"), ("skill.md", "skill.md.z")] {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join(src);
        println!("cargo:rerun-if-changed={}", path.display());
        let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display())).replace("\r\n", "\n");
        pack(&out, packed, text.as_bytes());
    }
}

/// zopfli's search made longer than its default of 15 passes: a few bytes under it on each file,
/// and only the build waits.
fn zopfli_options() -> zopfli::Options {
    zopfli::Options { iteration_count: std::num::NonZeroU64::new(150).unwrap(), ..Default::default() }
}

/// `text` as zlib by zopfli, behind its length as four little-endian bytes (src/embedded.rs).
fn pack(out: &Path, name: &str, text: &[u8]) {
    let mut packed = (text.len() as u32).to_le_bytes().to_vec();
    zopfli::compress(zopfli_options(), zopfli::Format::Zlib, text, &mut packed).unwrap_or_else(|e| panic!("{name}: {e}"));
    fs::write(out.join(name), packed).unwrap();
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// The agent built to `out`: the jar, or (`apk`) the signed APK, whose sources are `src` with the
/// files of `instr` in place of those of the same name.
fn build(src: &Path, instr: &Path, out: &Path, apk: bool) -> Result<(), String> {
    let sdk = env::var("ANDROID_HOME")
        .or_else(|_| env::var("ANDROID_SDK_ROOT"))
        .map_err(|_| "ANDROID_HOME is not set".to_string())?;
    let sdk = PathBuf::from(sdk);
    let android_jar = newest(&sdk.join("platforms"), |p| p.join("android.jar").exists())?.join("android.jar");
    let d8 = newest(&sdk.join("build-tools"), |p| p.join("lib/d8.jar").exists())?.join("lib/d8.jar");

    let mut sources = Vec::new();
    collect(src, &mut sources);
    if apk {
        let mut over = Vec::new();
        collect(instr, &mut over);
        sources.retain(|s| !over.iter().any(|o| o.strip_prefix(instr) == s.strip_prefix(src)));
        sources.extend(over);
    }
    // PRESTO_AGENT_GESTURE_LOG=1 (the benchmark's debug build): the gesture log's Gesture in place of
    // the shipped no-op one (agent/android/gesturelog). Never set for a release.
    if env::var_os("PRESTO_AGENT_GESTURE_LOG").is_some_and(|v| !v.is_empty() && v != "0") {
        let log_dir = src.join("../gesturelog");
        let mut over = Vec::new();
        collect(&log_dir, &mut over);
        sources.retain(|s| !over.iter().any(|o| o.strip_prefix(&log_dir) == s.strip_prefix(src)));
        sources.extend(over);
    }
    sources.sort();
    for s in &sources {
        println!("cargo:rerun-if-changed={}", s.display());
    }
    // Main: app_process starts it by name. Instr: the system starts it by the manifest's name.
    let rules = if apk {
        "-keep class dev.presto.agent.Main { public static void main(java.lang.String[]); }\n-keep class dev.presto.agent.Instr { <init>(); void onCreate(android.os.Bundle); void onStart(); }\n-dontwarn **\n"
    } else {
        "-keep class dev.presto.agent.Main { public static void main(java.lang.String[]); }\n-dontwarn **\n"
    };
    let keystore = src.join("../presto-agent.pk8");
    let cert = keystore.with_extension("cert.der");
    if apk {
        for key_file in [&keystore, &cert] {
            println!("cargo:rerun-if-changed={}", key_file.display());
        }
    }

    // Built once per set of inputs, under target/: debug, release and test builds (each its own
    // OUT_DIR) and a rerun of this script for an iOS change copy it rather than run javac and R8
    // (two JVMs, seconds each). The key covers the sources, this script (the tool flags and the
    // zip writer are in it), the tools and the SDK files.
    let key_files: Vec<&Path> = if apk { vec![&android_jar, &d8, &keystore, &cert] } else { vec![&android_jar, &d8] };
    let ext = if apk { "apk" } else { "jar" };
    let kept = keep_dir(out).map(|d| d.join(format!("{:016x}.{ext}", inputs_key(&[src, instr, &src.join("../gesturelog")], &sources, &key_files, rules))));
    if let Some(jar) = kept.as_ref().and_then(|k| fs::read(k).ok()).filter(|j| !j.is_empty()) {
        return fs::write(out, jar).map_err(|e| e.to_string());
    }

    let work = out.with_extension("classes");
    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(&work).map_err(|e| e.to_string())?;

    // -g:none: R8 keeps the line tables javac writes (~900 bytes of dex), and nothing reads
    // them: errors reach the host as messages, never as stack traces.
    // Both JVMs run briefly over a dozen small classes: C2 compiling costs more than it saves
    // (javac+R8 ~11 s -> ~5 s here), and the output is the same bytes.
    let status = Command::new(tool("javac"))
        .args(["-J-XX:TieredStopAtLevel=1", "-J-Xshare:auto"])
        .args(["--release", "11", "-g:none", "-nowarn", "-encoding", "UTF-8", "-cp"])
        .arg(&android_jar)
        .arg("-d")
        .arg(&work)
        .args(&sources)
        .status()
        .map_err(|e| format!("javac: {e}"))?;
    if !status.success() {
        return Err("javac failed".into());
    }
    let mut classes = Vec::new();
    collect(&work, &mut classes);
    // R8 (shipped in d8.jar) removes unused code and shortens names; only the entry point
    // app_process starts is kept by name. The agent reflects on framework classes only.
    let rules_file = out.with_extension("pro");
    fs::write(&rules_file, rules).map_err(|e| e.to_string())?;
    let dex_dir = out.with_extension("dex");
    let _ = fs::remove_dir_all(&dex_dir);
    fs::create_dir_all(&dex_dir).map_err(|e| e.to_string())?;
    let status = Command::new(tool("java"))
        .args(["-XX:TieredStopAtLevel=1", "-Xshare:auto", "-XX:+UseSerialGC"])
        .arg("-cp")
        .arg(&d8)
        .arg("com.android.tools.r8.R8")
        .args(["--release", "--min-api", "26", "--pg-conf"])
        .arg(&rules_file)
        .arg("--lib")
        .arg(&android_jar)
        .arg("--output")
        .arg(&dex_dir)
        .args(&classes)
        .status()
        .map_err(|e| format!("r8: {e}"))?;
    if !status.success() {
        return Err("r8 failed".into());
    }
    let dex = fs::read(dex_dir.join("classes.dex")).map_err(|e| format!("r8 output: {e}"))?;
    let jar = if apk { self::apk(&dex, out, &sdk, &android_jar, &keystore)? } else { jar(&dex)? };
    if let Some(kept) = kept {
        // Written aside and renamed: another build may be reading or writing the same one.
        let tmp = kept.with_extension(format!("{}.tmp", std::process::id()));
        if fs::create_dir_all(kept.parent().unwrap()).and_then(|_| fs::write(&tmp, &jar)).and_then(|_| fs::rename(&tmp, &kept)).is_err() {
            let _ = fs::remove_file(&tmp);
        }
    }
    fs::write(out, jar).map_err(|e| e.to_string())
}

/// target/presto-agent (target/<triple>/presto-agent in a cross build): OUT_DIR is
/// target/<profile>/build/presto-<hash>/out.
fn keep_dir(out_jar: &Path) -> Option<PathBuf> {
    out_jar.ancestors().nth(5).map(|target| target.join("presto-agent"))
}

/// What the agent jar is made from: each source's path and bytes, this script, the javac and
/// java it finds, each SDK file's path and size, and the R8 rules.
fn inputs_key(roots: &[&Path], sources: &[PathBuf], files: &[&Path], rules: &str) -> u64 {
    let mut bytes = Vec::new();
    for s in sources {
        let rel = roots.iter().find_map(|r| s.strip_prefix(r).ok()).unwrap_or(s);
        bytes.extend_from_slice(rel.to_string_lossy().as_bytes());
        bytes.push(0);
        bytes.extend_from_slice(&fs::read(s).unwrap_or_default());
        bytes.push(0);
    }
    bytes.extend_from_slice(include_bytes!("build.rs"));
    for t in [tool("javac"), tool("java")] {
        bytes.extend_from_slice(t.to_string_lossy().as_bytes());
        bytes.push(0);
    }
    for f in files {
        let len = fs::metadata(f).map(|m| m.len()).unwrap_or(0);
        bytes.extend_from_slice(format!("{}\0{len}\0", f.display()).as_bytes());
    }
    bytes.extend_from_slice(rules.as_bytes());
    fnv1a(&bytes)
}

/// classes.dex alone in the smallest zip ART reads: deflated by zopfli (~8% under R8's own
/// jar), no extra fields, data descriptor or comment. The binary embeds it byte for byte.
fn jar(dex: &[u8]) -> Result<Vec<u8>, String> {
    let mut packed = Vec::new();
    zopfli::compress(zopfli_options(), zopfli::Format::Deflate, dex, &mut packed).map_err(|e| e.to_string())?;
    let name = b"classes.dex";
    let (crc, packed_len, len) = (crc32(dex), packed.len() as u32, dex.len() as u32);
    // version 2.0, no flags, deflated, 1980-01-01 00:00
    let entry = |z: &mut Vec<u8>| {
        for v in [20u16, 0, 8, 0, 0x21] {
            z.extend_from_slice(&v.to_le_bytes());
        }
        for v in [crc, packed_len, len] {
            z.extend_from_slice(&v.to_le_bytes());
        }
        z.extend_from_slice(&(name.len() as u16).to_le_bytes());
        z.extend_from_slice(&0u16.to_le_bytes());
    };
    let mut z = Vec::with_capacity(packed.len() + 128);
    z.extend_from_slice(&0x04034b50u32.to_le_bytes());
    entry(&mut z);
    z.extend_from_slice(name);
    z.extend_from_slice(&packed);
    let central = z.len() as u32;
    z.extend_from_slice(&0x02014b50u32.to_le_bytes());
    z.extend_from_slice(&20u16.to_le_bytes());
    entry(&mut z);
    // comment length, disk, internal and external attributes, the local header's offset
    z.extend_from_slice(&[0; 14]);
    z.extend_from_slice(name);
    let central_len = z.len() as u32 - central;
    z.extend_from_slice(&0x06054b50u32.to_le_bytes());
    for v in [0u16, 0, 1, 1] {
        z.extend_from_slice(&v.to_le_bytes());
    }
    z.extend_from_slice(&central_len.to_le_bytes());
    z.extend_from_slice(&central.to_le_bytes());
    z.extend_from_slice(&0u16.to_le_bytes());
    Ok(z)
}

/// The agent as an APK: AndroidManifest.xml and classes.dex in the smallest zip both ART and the
/// package installer read (deflated by zopfli, no extra fields, data descriptors or comment),
/// signed with the v2 scheme alone by the key kept beside the sources (a throwaway key: it only
/// has to stay the same, for `pm install -r` over an older build). The binary embeds it byte for byte.
fn apk(dex: &[u8], out: &Path, sdk: &Path, android_jar: &Path, keystore: &Path) -> Result<Vec<u8>, String> {
    let work = out.with_extension("apk-work");
    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    let version = version_of(crc32(dex));
    let manifest = format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\" package=\"dev.presto.agent\" android:versionCode=\"{version}\">\n<uses-sdk android:minSdkVersion=\"26\" android:targetSdkVersion=\"35\"/>\n<uses-permission android:name=\"android.permission.INTERNET\"/>\n<application android:hasCode=\"true\"/>\n<instrumentation android:name=\"dev.presto.agent.Instr\" android:targetPackage=\"dev.presto.agent\"/>\n</manifest>\n"
    );
    fs::write(work.join("AndroidManifest.xml"), manifest).map_err(|e| e.to_string())?;
    fs::create_dir_all(work.join("linked")).map_err(|e| e.to_string())?;
    let aapt2_name = if cfg!(windows) { "aapt2.exe" } else { "aapt2" };
    let bt = newest(&sdk.join("build-tools"), |p| p.join(aapt2_name).exists())?;
    let aapt2 = bt.join(aapt2_name);
    let status = Command::new(&aapt2)
        .arg("link")
        .arg("--output-to-dir")
        .arg("-o")
        .arg(work.join("linked"))
        .arg("-I")
        .arg(android_jar)
        .arg("--manifest")
        .arg(work.join("AndroidManifest.xml"))
        .status()
        .map_err(|e| format!("aapt2: {e}"))?;
    if !status.success() {
        return Err("aapt2 failed".into());
    }
    let compiled = fs::read(work.join("linked/AndroidManifest.xml")).map_err(|e| format!("aapt2 output: {e}"))?;
    let unsigned = zip(&[("AndroidManifest.xml", &compiled), ("classes.dex", dex)])?;
    let _ = fs::remove_dir_all(&work);
    sign_v2(&unsigned, keystore)
}

/// The entries in the smallest zip: each deflated by zopfli, in this order.
fn zip(entries: &[(&str, &[u8])]) -> Result<Vec<u8>, String> {
    let mut z = Vec::new();
    let mut central = Vec::new();
    for (name, data) in entries {
        let mut packed = Vec::new();
        zopfli::compress(zopfli::Options::default(), zopfli::Format::Deflate, *data, &mut packed).map_err(|e| e.to_string())?;
        let (crc, packed_len, len) = (crc32(data), packed.len() as u32, data.len() as u32);
        let offset = z.len() as u32;
        // version 2.0, no flags, deflated, 1980-01-01 00:00
        let entry = |z: &mut Vec<u8>| {
            for v in [20u16, 0, 8, 0, 0x21] {
                z.extend_from_slice(&v.to_le_bytes());
            }
            for v in [crc, packed_len, len] {
                z.extend_from_slice(&v.to_le_bytes());
            }
            z.extend_from_slice(&(name.len() as u16).to_le_bytes());
            z.extend_from_slice(&0u16.to_le_bytes());
        };
        z.extend_from_slice(&0x04034b50u32.to_le_bytes());
        entry(&mut z);
        z.extend_from_slice(name.as_bytes());
        z.extend_from_slice(&packed);
        central.extend_from_slice(&0x02014b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        entry(&mut central);
        // comment length, disk, internal and external attributes
        central.extend_from_slice(&[0; 10]);
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name.as_bytes());
    }
    let central_at = z.len() as u32;
    z.extend_from_slice(&central);
    z.extend_from_slice(&0x06054b50u32.to_le_bytes());
    for v in [0u16, 0, entries.len() as u16, entries.len() as u16] {
        z.extend_from_slice(&v.to_le_bytes());
    }
    z.extend_from_slice(&(central.len() as u32).to_le_bytes());
    z.extend_from_slice(&central_at.to_le_bytes());
    z.extend_from_slice(&0u16.to_le_bytes());
    Ok(z)
}

const SIGNING_MAGIC: &[u8; 16] = b"APK Sig Block 42";
/// Where an APK's signing block starts and ends (the central directory starts at the end), if it has one.
fn signing_block(apk: &[u8]) -> Option<(usize, usize)> {
    let eocd = apk.len().checked_sub(22)?;
    if apk[eocd..eocd + 4] != 0x06054b50u32.to_le_bytes() {
        return None;
    }
    let central = u32::from_le_bytes(apk[eocd + 16..eocd + 20].try_into().unwrap()) as usize;
    if central < 24 || &apk[central - 16..central] != SIGNING_MAGIC {
        return None;
    }
    let size = u64::from_le_bytes(apk[central - 24..central - 16].try_into().unwrap()) as usize;
    Some((central.checked_sub(size + 8)?, central))
}

/// The APK signed with APK Signature Scheme v2 alone (ECDSA P-256, SHA-256): the signing block
/// goes between the last entry and the central directory with nothing round it (apksigner pads
/// the block's start to 4 KB). The key is `keys` (presto-agent.pk8, PKCS #8) and its certificate
/// presto-agent.cert.der, kept beside it: a throwaway pair, which only has to stay the same
/// for `pm install -r` over an older build.
fn sign_v2(unsigned: &[u8], keys: &Path) -> Result<Vec<u8>, String> {
    use p256::ecdsa::{signature::Signer, DerSignature, SigningKey};
    use p256::pkcs8::{DecodePrivateKey, EncodePublicKey};
    let eocd = unsigned.len().checked_sub(22).filter(|e| unsigned[*e..*e + 4] == 0x06054b50u32.to_le_bytes()).ok_or("no end record")?;
    let central = u32::from_le_bytes(unsigned[eocd + 16..eocd + 20].try_into().unwrap()) as usize;
    let key = SigningKey::from_pkcs8_der(&fs::read(keys).map_err(|e| format!("key: {e}"))?).map_err(|e| format!("key: {e}"))?;
    let cert = fs::read(keys.with_extension("cert.der")).map_err(|e| format!("certificate: {e}"))?;
    let public = p256::PublicKey::from(key.verifying_key()).to_public_key_der().map_err(|e| e.to_string())?;
    // What the digest covers: the entries, the central directory, and the end record with the
    // directory's offset as the signing block's start (which is where the directory is now).
    let digest = {
        use sha2::{Digest, Sha256};
        let chunk = |data: &[u8]| {
            // Chunks of 1 MB at most: this file is far smaller, so one a section.
            let mut h = Sha256::new();
            h.update([0xa5]);
            h.update((data.len() as u32).to_le_bytes());
            h.update(data);
            h.finalize()
        };
        let mut top = Sha256::new();
        top.update([0x5a]);
        top.update(3u32.to_le_bytes());
        for section in [&unsigned[..central], &unsigned[central..eocd], &unsigned[eocd..]] {
            top.update(chunk(section));
        }
        top.finalize()
    };
    fn lp(b: &[u8]) -> Vec<u8> {
        let mut v = (b.len() as u32).to_le_bytes().to_vec();
        v.extend_from_slice(b);
        v
    }
    const ECDSA_SHA256: u32 = 0x0201;
    // signed data: digests, certificates, additional attributes (none)
    let mut one_digest = ECDSA_SHA256.to_le_bytes().to_vec();
    one_digest.extend(lp(&digest));
    let mut signed_data = lp(&lp(&one_digest));
    signed_data.extend(lp(&lp(&cert)));
    signed_data.extend(lp(&[]));
    let signature: DerSignature = key.sign(&signed_data);
    let mut one_signature = ECDSA_SHA256.to_le_bytes().to_vec();
    one_signature.extend(lp(signature.as_bytes()));
    let mut signer = lp(&signed_data);
    signer.extend(lp(&lp(&one_signature)));
    signer.extend(lp(public.as_bytes()));
    let value = lp(&lp(&signer));
    // The block: its size, the pairs (length, id, value), its size again, the magic.
    let pair_len = (value.len() + 4) as u64;
    let size = pair_len + 8 + 8 + 16;
    let mut out = unsigned[..central].to_vec();
    out.extend(size.to_le_bytes());
    out.extend(pair_len.to_le_bytes());
    out.extend(0x7109871au32.to_le_bytes());
    out.extend(value);
    out.extend(size.to_le_bytes());
    out.extend(SIGNING_MAGIC);
    let new_central = out.len();
    out.extend_from_slice(&unsigned[central..]);
    // The end record's directory offset now follows the block.
    let eocd_at = out.len() - 22;
    out[eocd_at + 16..eocd_at + 20].copy_from_slice(&(new_central as u32).to_le_bytes());
    Ok(out)
}

/// The versionCode of an agent whose dex has this CRC-32: a changed agent is a different version.
fn version_of(dex_crc: u32) -> u32 {
    (dex_crc & 0x7fff_ffff) | 1
}

/// The versionCode of the agent APK (an empty file, an agent not built: 0), from the CRC-32 of its
/// classes.dex in the zip's central directory.
fn version_code(apk: &[u8]) -> u32 {
    let u16_at = |o: usize| u16::from_le_bytes(apk[o..o + 2].try_into().unwrap()) as usize;
    let u32_at = |o: usize| u32::from_le_bytes(apk[o..o + 4].try_into().unwrap());
    let Some(eocd) = apk.len().checked_sub(22).filter(|e| u32_at(*e) == 0x06054b50) else { return 0 };
    let (count, mut at) = (u16_at(eocd + 10), u32_at(eocd + 16) as usize);
    for _ in 0..count {
        let (name_len, extra_len, comment_len) = (u16_at(at + 28), u16_at(at + 30), u16_at(at + 32));
        if &apk[at + 46..at + 46 + name_len] == b"classes.dex" {
            return version_of(u32_at(at + 16));
        }
        at += 46 + name_len + extra_len + comment_len;
    }
    0
}

/// What names an agent build: a hash of the APK without its signature (a signature differs from
/// one build of the same agent to the next; the file name and the version on a device go by this).
fn content_id(apk: &[u8]) -> u64 {
    let end = signing_block(apk).map_or(apk.len(), |(start, _)| start);
    fnv1a(&apk[..end])
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for b in bytes {
        crc ^= *b as u32;
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb88320 & (crc & 1).wrapping_neg());
        }
    }
    !crc
}

/// The highest-versioned child directory (android-36 over android-35, 37.0.0 over 36.1.0) that
/// `ok` accepts. Previews (names with letters after the number) lose to releases.
fn newest(dir: &Path, ok: impl Fn(&Path) -> bool) -> Result<PathBuf, String> {
    let mut best: Option<(Vec<u32>, PathBuf)> = None;
    for e in fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let p = e.map_err(|e| e.to_string())?.path();
        let name = p.file_name().unwrap().to_string_lossy().to_string();
        let tail = name.trim_start_matches("android-");
        if tail.chars().any(|c| c.is_ascii_alphabetic()) || !ok(&p) {
            continue;
        }
        let key: Vec<u32> = tail.split('.').filter_map(|s| s.parse().ok()).collect();
        if best.as_ref().is_none_or(|(k, _)| key > *k) {
            best = Some((key, p));
        }
    }
    best.map(|(_, p)| p).ok_or_else(|| format!("nothing usable in {}", dir.display()))
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    if let Ok(rd) = fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                collect(&p, out);
            } else if matches!(p.extension().and_then(|x| x.to_str()), Some("java" | "class")) {
                out.push(p);
            }
        }
    }
}

fn tool(name: &str) -> PathBuf {
    if let Ok(home) = env::var("JAVA_HOME") {
        let p = Path::new(&home).join("bin").join(name);
        if p.exists() || p.with_extension("exe").exists() {
            return p;
        }
    }
    PathBuf::from(name)
}

/// The iOS agent's sources (agent/ios, less the tests' fixture app and any build output), as
/// `IOS_AGENT` in OUT_DIR/ios_agent.rs: a Mac builds the agent from them on first use.
fn embed_ios_agent() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../agent/ios");
    let mut files = Vec::new();
    ios_files(&root, &root, &mut files);
    files.sort();
    // Each file, and the folders they are in (a file added there is noticed): not agent/ios
    // whole, which Cargo would scan through the fixture app and its DerivedData under build/,
    // so that every fixture build would run this script again and rebuild presto.
    let mut dirs: Vec<&str> = files.iter().filter_map(|rel| rel.rsplit_once('/').map(|(dir, _)| dir)).collect();
    dirs.dedup();
    // What is watched also goes to OUT_DIR/ios_watched.txt, for a test to check.
    let mut watched = String::new();
    for dir in dirs {
        watched.push_str(&format!("{}\n", root.join(dir).display()));
    }
    let mut code = String::from("pub static IOS_AGENT: &[(&str, &[u8])] = &[
");
    for rel in &files {
        let abs = root.join(rel).canonicalize().unwrap();
        watched.push_str(&format!("{}\n", abs.display()));
        code.push_str(&format!("    ({rel:?}, include_bytes!({:?})),
", abs.display().to_string()));
    }
    code.push_str("];
");
    // Their hash, as ios.rs names the agent's build by it: worked out here, once.
    let mut hash: u64 = 0xcbf29ce484222325;
    for rel in &files {
        let bytes = fs::read(root.join(rel)).unwrap();
        for b in rel.as_bytes().iter().chain(bytes.iter()) {
            hash ^= *b as u64;
            hash = hash.wrapping_mul(0x100000001b3);
        }
    }
    code.push_str(&format!("pub static IOS_AGENT_HASH: u64 = {hash};
"));
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    fs::write(out.join("ios_agent.rs"), code).unwrap();
    for path in watched.lines() {
        println!("cargo:rerun-if-changed={path}");
    }
    fs::write(out.join("ios_watched.txt"), watched).unwrap();
}

fn ios_files(root: &Path, dir: &Path, out: &mut Vec<String>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let rel = p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || rel == "Fixture" || rel == "build" || name == "xcuserdata" {
            continue;
        }
        if p.is_dir() {
            ios_files(root, &p, out);
        } else {
            out.push(rel);
        }
    }
}
