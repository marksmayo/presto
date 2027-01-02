//! `--env-file`: KEY=VALUE lines as dotenv files are written. `#` starts a comment outside
//! quotes, `export ` in front of a name is allowed, and quotes around a value are removed (a
//! `\"` between double quotes is a quote).

pub fn parse_env_file(text: &str) -> Result<Vec<(String, String)>, String> {
    let mut out = Vec::new();
    for (n, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let line = line.strip_prefix("export ").unwrap_or(line);
        let (k, v) = line.split_once('=').ok_or_else(|| format!("line {}: expected KEY=VALUE, found '{raw}'", n + 1))?;
        let quoted = v.trim_start();
        let value = match quoted.chars().next() {
            Some('"') => double_quoted(&quoted[1..]),
            Some('\'') => quoted[1..].split('\'').next().unwrap_or("").to_string(),
            _ => v.split(" #").next().unwrap_or("").trim().to_string(),
        };
        out.push((k.trim().to_string(), value));
    }
    Ok(out)
}

/// What is between double quotes, given the text after the first. Where no other quote is left
/// to close it, a `\"` is a backslash and the closing quote (`"C:\dir\"`).
fn double_quoted(v: &str) -> String {
    let mut from = 0;
    while let Some(at) = v[from..].find('"').map(|i| from + i) {
        if !v[..at].ends_with('\\') {
            // Most values have no `\"`, and are not searched for one again.
            return if from == 0 { v[..at].to_string() } else { v[..at].replace("\\\"", "\"") };
        }
        from = at + 1;
    }
    v.split('"').next().unwrap_or("").to_string()
}
