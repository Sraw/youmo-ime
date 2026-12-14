// The keys a build trusts and the formats it reads, from where the Android build reads them (AssetPacksPlugin):
// app/pack-keys/*.pub and app/packs.properties.
use std::path::Path;

fn b64(s: &str) -> Vec<u8> {
    let val = |c: u8| match c {
        b'A'..=b'Z' => c - b'A',
        b'a'..=b'z' => c - b'a' + 26,
        b'0'..=b'9' => c - b'0' + 52,
        b'+' => 62,
        b'/' => 63,
        _ => panic!("not base64: {s}"),
    };
    let bits: Vec<u8> = s.bytes().filter(|&c| c != b'=').map(val).collect();
    bits.chunks(4)
        .flat_map(|c| {
            let n = c.iter().enumerate().fold(0u32, |n, (i, &v)| n | (u32::from(v) << (18 - 6 * i)));
            n.to_be_bytes()[1..c.len()].to_vec()
        })
        .collect()
}

fn keys(path: &Path) -> String {
    println!("cargo:rerun-if-changed={}", path.display());
    let text = std::fs::read_to_string(path).unwrap_or_default();
    let keys: Vec<String> = text
        .lines()
        .map(|l| l.split('#').next().unwrap_or("").trim())
        .filter(|l| !l.is_empty())
        .map(|l| {
            let k = b64(l);
            assert_eq!(k.len(), 32, "{}: a key of {} bytes", path.display(), k.len());
            format!("{k:?}")
        })
        .collect();
    format!("&[{}]", keys.join(", "))
}

fn main() {
    let app = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../app");
    let props = app.join("packs.properties");
    println!("cargo:rerun-if-changed={}", props.display());
    let props = std::fs::read_to_string(&props).expect("app/packs.properties");
    let prop = |name: &str| -> i32 {
        props
            .lines()
            .find_map(|l| l.strip_prefix(name)?.strip_prefix('=').map(|v| v.trim().parse().expect(name)))
            .unwrap_or_else(|| panic!("app/packs.properties: no whole number {name}"))
    };
    let mut out = String::new();
    let release = keys(&app.join("pack-keys/release.pub"));
    assert!(release != "&[]", "app/pack-keys/release.pub has no key");
    out += &format!("pub const RELEASE_KEYS: &[[u8; 32]] = {release};\n");
    // the test key's private half is in the repo: compiled in only where a build asks for it
    out += "#[cfg(any(test, feature = \"test-key\"))]\n";
    out += &format!("pub const TEST_KEYS: &[[u8; 32]] = {};\n", keys(&app.join("pack-keys/test.pub")));
    for (id, name) in [("text", "TEXT"), ("voice", "VOICE"), ("voice-fun", "VOICE_FUN")] {
        out += &format!("pub const {name}_FORMAT: i32 = {};\n", prop(&format!("{id}.format")));
        out += &format!("pub const {name}_MIN_VERSION: i32 = {};\n", prop(&format!("{id}.minVersion")));
    }
    let min_format = prop("text.minFormat");
    assert!(
        min_format <= prop("text.format"),
        "text.minFormat {min_format} above text.format: the app would refuse its own pack"
    );
    out += &format!("pub const TEXT_MIN_FORMAT: i32 = {min_format};\n");
    std::fs::write(Path::new(&std::env::var("OUT_DIR").unwrap()).join("built.rs"), out).unwrap();
}
