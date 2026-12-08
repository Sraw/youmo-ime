//! `youmo-backup.json`, a backup's first entry: who wrote it, the replaced items its writer has an editor for
//! (`owns`), and every item with a digest of its files.

use crate::Refusal;
use crate::limits::ENTRIES;
use crate::paths::Names;
use serde::de::{Deserialize, Deserializer, IgnoredAny, SeqAccess, Visitor};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fmt;
use std::marker::PhantomData;

pub const MANIFEST: &str = "youmo-backup.json";
/// Raised only where an older reader would restore wrongly; a new item, key or field leaves it.
pub const FORMAT: u64 = 1;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Manifest {
    pub format: u64,
    pub app: AppInfo,
    /// UTC milliseconds
    pub created: u64,
    pub owns: Vec<String>,
    pub items: Vec<Item>,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize)]
pub struct AppInfo {
    pub platform: String,
    pub version: String,
    pub build: u64,
    /// Android's alone, for the prefs files' names; nothing that tells the phone or its user apart
    pub package: Option<String>,
}

/// One optional field written as null is one left out.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Deserialize)]
pub struct Item {
    pub kind: String,
    /// a file's, or a directory's ending in `/` holding every entry under it
    pub path: String,
    pub v: u64,
    pub digest: String,
    pub count: Option<u64>,
    pub files: Option<u64>,
    pub id: Option<String>,
    pub name: Option<String>,
    pub min_app: Option<String>,
    pub from_custom: Option<String>,
}

impl Item {
    pub fn is_dir(&self) -> bool {
        self.path.ends_with('/')
    }

    pub fn holds(&self, entry: &str) -> bool {
        if self.is_dir() { entry.starts_with(&self.path) } else { entry == self.path }
    }
}

/// One entry's line in its item's digest.
#[derive(Clone, Debug)]
pub struct Line {
    pub path: String,
    pub len: u64,
    pub sha256: [u8; 32],
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// sha256 over the item's `path\tlength\tsha256\n` lines in the paths' byte order.
pub fn digest(mut lines: Vec<Line>) -> String {
    lines.sort_by(|a, b| a.path.cmp(&b.path));
    let mut h = Sha256::new();
    for l in &lines {
        h.update(format!("{}\t{}\t{}\n", l.path, l.len, hex(&l.sha256)).as_bytes());
    }
    hex(&h.finalize())
}

pub fn sha256(data: &[u8]) -> [u8; 32] {
    Sha256::digest(data).into()
}

/// What tells whether the rest is read at all.
#[derive(serde::Deserialize)]
struct Head {
    format: u64,
}

/// Read straight into this, never a tree of any JSON: 4 MB of it would take 400.
#[derive(serde::Deserialize)]
struct Body {
    app: AppInfo,
    created: u64,
    owns: Few<String>,
    items: Few<Item>,
}

/// A list's elements, None for one as long as a zip may have entries: the rest not kept.
pub(crate) struct Few<T>(pub(crate) Option<Vec<T>>);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Few<T> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Elements<T>(PhantomData<T>);
        impl<'de, T: Deserialize<'de>> Visitor<'de> for Elements<T> {
            type Value = Few<T>;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a list")
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut a: A) -> Result<Few<T>, A::Error> {
                let mut out = Vec::new();
                while (out.len() as u64) < ENTRIES {
                    match a.next_element()? {
                        Some(e) => out.push(e),
                        None => return Ok(Few(Some(out))),
                    }
                }
                while a.next_element::<IgnoredAny>()?.is_some() {}
                Ok(Few(None))
            }
        }
        d.deserialize_seq(Elements(PhantomData))
    }
}

/// A word of the writer's a dialog or a log may show.
fn word(s: &str, most: usize) -> bool {
    s.len() <= most && s.bytes().all(|b| matches!(b, b' '..=b'~'))
}

fn valid_digest(d: &str) -> bool {
    d.len() == 64 && d.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

impl Manifest {
    /// UTF-8 without a BOM, keys sorted (serde_json's map without `preserve_order`), a `\n` at the end.
    pub fn to_json(&self) -> String {
        let mut app = Map::new();
        app.insert("platform".into(), json!(self.app.platform));
        app.insert("version".into(), json!(self.app.version));
        app.insert("build".into(), json!(self.app.build));
        if let Some(p) = &self.app.package {
            app.insert("package".into(), json!(p));
        }
        let items: Vec<Value> = self
            .items
            .iter()
            .map(|i| {
                let mut o = Map::new();
                o.insert("kind".into(), json!(i.kind));
                o.insert("path".into(), json!(i.path));
                o.insert("v".into(), json!(i.v));
                o.insert("digest".into(), json!(i.digest));
                for (k, v) in [("count", i.count), ("files", i.files)] {
                    if let Some(v) = v {
                        o.insert(k.into(), json!(v));
                    }
                }
                for (k, v) in
                    [("id", &i.id), ("name", &i.name), ("min_app", &i.min_app), ("from_custom", &i.from_custom)]
                {
                    if let Some(v) = v {
                        o.insert(k.into(), json!(v));
                    }
                }
                Value::Object(o)
            })
            .collect();
        let v = json!({
            "format": self.format,
            "app": app,
            "created": self.created,
            "owns": self.owns,
            "items": items,
        });
        format!("{v}\n")
    }

    /// The manifest read and checked: a newer `format` refused before anything else in it is trusted; fields this
    /// reader does not know are left.
    pub fn parse(bytes: &[u8]) -> Result<Manifest, Refusal> {
        let corrupt = || Refusal::Corrupt { item: Some(MANIFEST.into()) };
        let Head { format } = serde_json::from_slice(bytes).map_err(|_| corrupt())?;
        if format > FORMAT {
            return Err(Refusal::NewerFormat { version: format });
        }
        let Body { app, created, owns, items } = serde_json::from_slice(bytes).map_err(|_| corrupt())?;
        // every item has an entry at least: more items than entries is a zip refused anyway
        let (Few(Some(owns)), Few(Some(items))) = (owns, items) else { return Err(Refusal::TooManyEntries) };
        let good = |i: &Item| !i.kind.is_empty() && word(&i.kind, 32) && i.v > 0 && valid_digest(&i.digest);
        if format == 0 || !word(&app.platform, 32) || !word(&app.version, 64) || !items.iter().all(good) {
            return Err(corrupt());
        }
        let m = Manifest { format, app, created, owns, items };
        m.check_paths()?;
        Ok(m)
    }

    /// No two items alike once case is ignored, none the manifest's name, and none inside a directory item: each
    /// entry then belongs to one item at most.
    fn check_paths(&self) -> Result<(), Refusal> {
        let mut names = Names::default();
        names.add(MANIFEST);
        for i in &self.items {
            names.take(&i.path)?;
        }
        let dirs: HashSet<&str> = self.items.iter().filter(|i| i.is_dir()).map(|i| i.path.as_str()).collect();
        let nested = self.items.iter().any(|i| {
            let within = i.path.strip_suffix('/').unwrap_or(&i.path);
            within.match_indices('/').any(|(at, _)| dirs.contains(&i.path[..=at]))
        });
        if nested { Err(Refusal::Corrupt { item: Some(MANIFEST.into()) }) } else { Ok(()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(kind: &str, path: &str) -> Item {
        Item { kind: kind.into(), path: path.into(), v: 1, digest: "0".repeat(64), ..Item::default() }
    }

    fn sample() -> Manifest {
        Manifest {
            format: 1,
            app: AppInfo {
                platform: "android".into(),
                version: "0.7.2".into(),
                build: 7224,
                package: Some("io.github.sraw.youmo".into()),
            },
            created: 1_796_000_000_000,
            owns: vec!["customphrase".into(), "fcitx-config".into()],
            items: vec![
                Item { count: Some(168), ..item("settings", "settings.json") },
                Item {
                    id: Some("mine".into()),
                    name: Some("我的主题".into()),
                    min_app: Some("0.7.0".into()),
                    from_custom: Some("我的主题".into()),
                    files: Some(7),
                    ..item("theme", "themes/mine/")
                },
            ],
        }
    }

    #[test]
    fn written_and_read_back() {
        let m = sample();
        let json = m.to_json();
        assert!(json.ends_with("}\n") && !json.starts_with('\u{feff}'));
        assert_eq!(Manifest::parse(json.as_bytes()), Ok(m));
        let keys: Vec<usize> = ["\"app\"", "\"created\"", "\"format\"", "\"items\"", "\"owns\""]
            .iter()
            .map(|k| json.find(k).unwrap())
            .collect();
        assert!(keys.is_sorted(), "{json}");
        assert!(json.find("\"build\"") < json.find("\"package\"") && json.find("\"digest\"") < json.find("\"kind\""));
    }

    fn with(edit: impl FnOnce(&mut Value)) -> Result<Manifest, Refusal> {
        let mut v: Value = serde_json::from_str(&sample().to_json()).unwrap();
        edit(&mut v);
        Manifest::parse(v.to_string().as_bytes())
    }

    #[test]
    fn newer_fields_left_and_newer_formats_refused() {
        let m = with(|v| {
            v["later"] = json!(1);
            v["items"][0]["later"] = json!({"x": 1});
            v["items"][0]["name"] = json!(null);
        });
        assert_eq!(m, Ok(sample()));
        // a later kind's id may be of other characters
        assert!(with(|v| v["items"][0]["id"] = json!("Pack.1")).is_ok());
        assert_eq!(with(|v| v["format"] = json!(2)), Err(Refusal::NewerFormat { version: 2 }));
        // a newer format may change any other field: it is refused before they are read
        assert_eq!(with(|v| *v = json!({"format": 3, "items": "?"})), Err(Refusal::NewerFormat { version: 3 }));
    }

    #[test]
    fn damaged_ones_refused() {
        let corrupt = Err(Refusal::Corrupt { item: Some(MANIFEST.into()) });
        assert_eq!(Manifest::parse(b"\xef\xbb\xbf{}"), corrupt);
        assert_eq!(Manifest::parse(b"[]"), corrupt);
        type Edit = Box<dyn FnOnce(&mut Value)>;
        let edits: Vec<Edit> = vec![
            Box::new(|v| v["format"] = json!(0)),
            Box::new(|v| v["format"] = json!("1")),
            Box::new(|v| {
                v.as_object_mut().unwrap().remove("app");
            }),
            Box::new(|v| v["app"]["build"] = json!(-1)),
            Box::new(|v| v["app"]["package"] = json!(1)),
            Box::new(|v| v["created"] = json!(1.5)),
            Box::new(|v| v["owns"] = json!([1])),
            Box::new(|v| v["items"][0]["kind"] = json!("")),
            Box::new(|v| v["items"][0]["v"] = json!(0)),
            Box::new(|v| v["items"][0]["digest"] = json!("A".repeat(64))),
            Box::new(|v| v["items"][0]["count"] = json!("168")),
            Box::new(|v| v["items"][1]["name"] = json!(1)),
            Box::new(|v| v["items"][0]["kind"] = json!("k".repeat(33))),
            Box::new(|v| v["app"]["version"] = json!("0.7.2\n\n")),
            Box::new(|v| v["app"]["version"] = json!("1".repeat(65))),
            Box::new(|v| v["app"]["platform"] = json!("安卓")),
            Box::new(|v| {
                v["items"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!({"kind": "x", "path": "themes/mine/x", "v": 1, "digest": "0".repeat(64)}))
            }),
        ];
        for (n, e) in edits.into_iter().enumerate() {
            assert_eq!(with(e), corrupt, "edit {n}");
        }
        for bad in ["../x", "/x", "themes/cafe\u{301}/", "youmo-backup.json", "themes/MINE/"] {
            assert_eq!(with(|v| v["items"][0]["path"] = json!(bad)), Err(Refusal::BadPath), "{bad}");
        }
        let many = |v: &mut Value| v["items"] = json!(vec![v["items"][0].clone(); ENTRIES as usize + 1]);
        assert_eq!(with(many), Err(Refusal::TooManyEntries));
    }

    #[test]
    fn digest_of_lines() {
        let line = |path: &str, data: &[u8]| Line { path: path.into(), len: data.len() as u64, sha256: sha256(data) };
        let a = digest(vec![line("t/b", b"bb"), line("t/a", b"a")]);
        let b = digest(vec![line("t/a", b"a"), line("t/b", b"bb")]);
        assert_eq!(a, b);
        let text = format!("t/a\t1\t{}\nt/b\t2\t{}\n", hex(&sha256(b"a")), hex(&sha256(b"bb")));
        assert_eq!(a, hex(&sha256(text.as_bytes())));
        assert_eq!(
            digest(vec![line("settings.json", b"{}")]),
            hex(&sha256(format!("settings.json\t2\t{}\n", hex(&sha256(b"{}"))).as_bytes()))
        );
    }
}
