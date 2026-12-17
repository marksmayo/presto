//! The DLLs a Windows executable names in its import tables, read from the file (no tools):
//! the ones the loader maps before `main` runs, and the delay-loaded ones it maps at first call.

/// What an executable imports: the DLL names, lower case.
pub struct Imports {
    /// Mapped at process start, before any of presto's code runs.
    pub at_start: Vec<String>,
    /// Mapped when the first function of the DLL is called.
    pub delayed: Vec<String>,
}

fn u16_at(d: &[u8], o: usize) -> usize {
    u16::from_le_bytes([d[o], d[o + 1]]) as usize
}

fn u32_at(d: &[u8], o: usize) -> usize {
    u32::from_le_bytes([d[o], d[o + 1], d[o + 2], d[o + 3]]) as usize
}

/// The imports of the PE file `path`.
pub fn imports(path: &str) -> Imports {
    let d = std::fs::read(path).unwrap();
    let pe = u32_at(&d, 0x3c);
    assert_eq!(&d[pe..pe + 4], b"PE\0\0", "{path} is not a PE file");
    let sections = u16_at(&d, pe + 6);
    let optional = pe + 24;
    let directories = optional + if u16_at(&d, optional) == 0x20b { 112 } else { 96 };
    let table = optional + u16_at(&d, pe + 20);
    // (virtual address, virtual size, file offset, file size) of each section.
    let spans: Vec<[usize; 4]> = (0..sections)
        .map(|i| {
            let s = table + i * 40;
            [u32_at(&d, s + 12), u32_at(&d, s + 8), u32_at(&d, s + 20), u32_at(&d, s + 16)]
        })
        .collect();
    let offset = |rva: usize| {
        let [va, vs, raw, size] = *spans.iter().find(|s| s[0] <= rva && rva < s[0] + s[1].max(s[3])).unwrap();
        let _ = (vs, size);
        rva - va + raw
    };
    let names = |directory: usize, entry: usize, name_at: usize| {
        let rva = u32_at(&d, directories + directory * 8);
        let mut found = Vec::new();
        if rva == 0 {
            return found;
        }
        let mut at = offset(rva);
        while u32_at(&d, at + name_at) != 0 {
            let name = offset(u32_at(&d, at + name_at));
            let end = d[name..].iter().position(|&b| b == 0).unwrap();
            found.push(String::from_utf8_lossy(&d[name..name + end]).to_lowercase());
            at += entry;
        }
        found
    };
    Imports { at_start: names(1, 20, 12), delayed: names(13, 32, 4) }
}
