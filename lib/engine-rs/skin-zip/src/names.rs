//! Kotlin `ThemeFileName`: which picked files are themes, and which skins.

/// `cskin`, `hskin`, `sxi`, `apk`, `pack` only to be told they are not supported, not "no theme file".
const SKINS: [&str; 15] =
    ["bds", "bdi", "bda", "ssf", "it", "flex", "yaml", "yml", "zip", "qisx", "cskin", "hskin", "sxi", "apk", "pack"];

/// Lowered; "" for none.
pub fn extension(name: &str) -> String {
    let leaf = name.rsplit('/').next().unwrap_or(name);
    leaf.rfind('.').filter(|&i| i > 0).map_or(String::new(), |i| leaf[i + 1..].to_lowercase())
}

pub fn is_theme(name: &str) -> bool {
    extension(name) == "theme"
}

pub fn is_skin(name: &str) -> bool {
    SKINS.contains(&extension(name).as_str())
}

pub fn is_yaml(name: &str) -> bool {
    matches!(extension(name).as_str(), "yaml" | "yml")
}

/// A ZIP entry's name, `/`-separated; none for one that leads out of where it is unpacked, or on Windows one it would
/// not keep as it is (a stream, a device, a dot at the end: [youmo_os_file::windows_keeps]).
pub fn inside(name: &str) -> Option<String> {
    let name = name.replace('\\', "/");
    let drive = name.as_bytes().first().is_some_and(u8::is_ascii_alphabetic) && name.as_bytes().get(1) == Some(&b':');
    if name.starts_with('/') || drive || name.split('/').any(|p| p == "..") || name.chars().any(|c| c < ' ') {
        return None;
    }
    let parts: Vec<&str> = name.split('/').filter(|p| !p.is_empty() && *p != ".").collect();
    Some(parts.join("/") + if name.ends_with('/') { "/" } else { "" }).filter(|n| youmo_os_file::fits_here(n))
}

#[cfg(test)]
mod tests {
    use super::inside;

    #[test]
    fn an_entry_stays_inside_and_where_windows_keeps_it() {
        assert_eq!(inside("a\\./b/").as_deref(), Some("a/b/"));
        for out in ["/etc/x", "C:x", "c:/x", "a/../../x", "a\u{1}b"] {
            assert_eq!(inside(out), None, "{out:?}");
        }
        for odd in ["a/b:stream", "con", "a/NUL.png", "a/b.", "a/b ", "a/b?.png"] {
            assert_eq!(inside(odd).is_none(), cfg!(windows), "{odd:?}");
        }
    }
}
