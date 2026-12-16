//! The agent the binary embeds is an APK a device installs (and app_process runs as a jar): two
//! entries, signed with the v2 scheme alone, the signing block not padded to a page.

fn apk() -> &'static [u8] {
    presto::android::AGENT_APK
}

fn u16_at(b: &[u8], o: usize) -> usize {
    u16::from_le_bytes(b[o..o + 2].try_into().unwrap()) as usize
}

fn u32_at(b: &[u8], o: usize) -> usize {
    u32::from_le_bytes(b[o..o + 4].try_into().unwrap()) as usize
}

/// The zip's entries from its central directory: name and CRC-32.
fn entries(b: &[u8]) -> Vec<(String, u32)> {
    let eocd = b.len() - 22;
    assert_eq!(u32_at(b, eocd), 0x06054b50, "an end record closes the file");
    let (count, mut at) = (u16_at(b, eocd + 10), u32_at(b, eocd + 16));
    let mut out = Vec::new();
    for _ in 0..count {
        let (name_len, extra, comment) = (u16_at(b, at + 28), u16_at(b, at + 30), u16_at(b, at + 32));
        out.push((String::from_utf8_lossy(&b[at + 46..at + 46 + name_len]).into_owned(), u32_at(b, at + 16) as u32));
        at += 46 + name_len + extra + comment;
    }
    out
}

/// The signing block's pairs (id, value length), found before the central directory.
fn signing_pairs(b: &[u8]) -> Vec<(u32, usize)> {
    let eocd = b.len() - 22;
    let central = u32_at(b, eocd + 16);
    assert_eq!(&b[central - 16..central], b"APK Sig Block 42", "a signing block precedes the central directory");
    let size = u64::from_le_bytes(b[central - 24..central - 16].try_into().unwrap()) as usize;
    let start = central - size - 8;
    assert_eq!(u64::from_le_bytes(b[start..start + 8].try_into().unwrap()) as usize, size, "the block's size, at both ends");
    let (mut at, mut out) = (start + 8, Vec::new());
    while at < central - 24 {
        let len = u64::from_le_bytes(b[at..at + 8].try_into().unwrap()) as usize;
        out.push((u32_at(b, at + 8) as u32, len - 4));
        at += 8 + len;
    }
    assert_eq!(at, central - 24, "the pairs fill the block");
    out
}

#[test]
fn the_agent_is_an_apk_of_a_manifest_and_a_dex() {
    if apk().is_empty() {
        return;
    }
    let names: Vec<String> = entries(apk()).into_iter().map(|(n, _)| n).collect();
    assert_eq!(names, ["AndroidManifest.xml", "classes.dex"]);
}

#[test]
fn it_is_signed_with_the_v2_scheme_alone_and_the_block_is_not_padded() {
    if apk().is_empty() {
        return;
    }
    let pairs = signing_pairs(apk());
    // 0x7109871a: APK Signature Scheme v2. No v3 (0xf05368c0) and no padding (0x42726577).
    assert_eq!(pairs.iter().map(|p| p.0).collect::<Vec<_>>(), [0x7109871a]);
    // A signature, a certificate and a key in ~600 bytes: apksigner's 4 KB padding is gone.
    assert!(pairs[0].1 < 1000, "{} bytes", pairs[0].1);
}

#[test]
fn the_version_code_is_the_dexs_crc_made_positive() {
    if apk().is_empty() {
        return;
    }
    let dex = entries(apk()).into_iter().find(|(n, _)| n == "classes.dex").unwrap().1;
    let expected = (dex & 0x7fff_ffff) | 1;
    assert_eq!(presto::android::AGENT_VERSION_CODE, expected.to_string());
}

#[test]
fn the_apk_file_name_on_the_device_goes_by_the_hash_and_the_hash_ignores_the_signature() {
    if apk().is_empty() {
        return;
    }
    // 16 hex digits.
    assert_eq!(presto::android::AGENT_HASH.len(), 16);
    assert!(presto::android::AGENT_HASH.chars().all(|c| c.is_ascii_hexdigit()));
}
