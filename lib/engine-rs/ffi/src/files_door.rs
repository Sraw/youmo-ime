//! `SceneFiles`' one native: what layout, theme and look files say, their text or value in and files_bytes.rs's bytes
//! out. Plain JNI and no class of UniFFI's, so that the main thread can ask before JNA is ready. The files are
//! strangers': a panic, and what is too large, is an answer; the exception a failed allocation leaves is Kotlin's.
use crate::files_bytes::{self as bytes, In, Out};
use crate::jni_door::{bytes_out, method};
use crate::touch_door::bind;
use jni_sys::{JNIEnv, jbyteArray, jclass, jint};
use std::ffi::c_void;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use youmo_scene::built_in;
use youmo_scene::engine::expand;
use youmo_scene::json::env_json;
use youmo_scene::keys::default_marks;
use youmo_scene::keys::key_defaults::NodeFacts;
use youmo_scene::kt::{OMap, oget, oput};
use youmo_scene::layout::check::{self, Finding};
use youmo_scene::layout::key_data::{self, Ignored, Mode};
use youmo_scene::layout::model::{Fragment, Layout, Part};
use youmo_scene::layout::pack_layouts::{self, Converted};
use youmo_scene::layout::pack_separator::{self, Rewrite, Texts};
use youmo_scene::layout::{reader, table_keys, user, writer};
use youmo_scene::look::{self, older};
use youmo_scene::parsed::{Parsed, Problem};
use youmo_scene::theme::model::{Meta, Theme};
use youmo_scene::theme::{blank_keys, pack_check, raster_icon, sound_file, svg_subset};

/// The answer's first byte, which Kotlin refuses any other of.
const FORMAT: u8 = 1;
const ANSWERED: u8 = 0;
const BROKEN: u8 = 1;

// a theme's text or all of a pack's layouts, in UTF-8; a sound or an icon
const MAX_ARGS: usize = 8 << 20;
const MAX_FILE: usize = 32 << 20;

const LAYOUT_READ: i32 = 0;
const LAYOUT_CHECK: i32 = 1;
const LAYOUT_DRAWN: i32 = 2;
const LAYOUT_ROWS: i32 = 3;
const LAYOUT_CELLS: i32 = 4;
const PACK_CONVERT: i32 = 5;
const PACK_SEPARATOR: i32 = 6;
const THEME_READ: i32 = 7;
const THEME_LATER: i32 = 8;
const THEME_BLANK: i32 = 9;
const LOOK_READ: i32 = 10;
const LOOK_XML: i32 = 11;
const LOOK_SAVED: i32 = 12;
const LOOK_RAISED: i32 = 13;
const ICON_READ: i32 = 14;
const RASTER_HEADER: i32 = 15;
const SOUND_READ: i32 = 16;
const BLANK_RULE: i32 = 17;

// building boards takes more than the threads that ask may have: Java's have 1 MB, a coroutine's no more
const STACK: usize = 16 << 20;
const DEEP: [i32; 5] = [LAYOUT_CHECK, LAYOUT_CELLS, PACK_CONVERT, PACK_SEPARATOR, THEME_BLANK];

const BOM: char = '\u{feff}';

type R<T> = Result<T, String>;

fn answered(op: i32, args: &[u8], file: Option<&[u8]>) -> Vec<u8> {
    kept(DEEP.contains(&op), |out| answer(op, &mut In(args), file, out))
}

// what [f] writes, or why it broke
fn kept(deep: bool, f: impl FnOnce(&mut Out) -> R<()> + Send) -> Vec<u8> {
    crate::error::hook_panics();
    // caught on the thread it is on, where the hook kept its trace
    let run = || {
        catch_unwind(AssertUnwindSafe(|| {
            let mut out = Out(vec![FORMAT, ANSWERED]);
            f(&mut out).map(|()| out.0)
        }))
        .unwrap_or_else(|p| Err(crate::scene::panicked(&*p).1))
    };
    let done = if deep {
        std::thread::scope(|s| {
            let own = std::thread::Builder::new().name("scene-files".into()).stack_size(STACK).spawn_scoped(s, run);
            own.map_err(|e| e.to_string())?.join().unwrap_or_else(|_| Err("a panic".into()))
        })
    } else {
        run()
    };
    done.unwrap_or_else(broken)
}

fn broken(why: String) -> Vec<u8> {
    let mut out = Out(vec![FORMAT, BROKEN]);
    out.text(&why);
    out.0
}

fn answer(op: i32, i: &mut In<'_>, file: Option<&[u8]>, o: &mut Out) -> R<()> {
    match op {
        LAYOUT_READ => bytes::parsed(o, reader::layout(bare(&i.text()?)), bytes::layout),
        LAYOUT_CHECK => {
            let (text, version, strict) = (i.text()?, i.text()?, i.flag()?);
            // one that does not read tells of no key it leaves blank
            let theme = i.opt(|i| {
                let (text, dark, system) = (i.text()?, i.flag()?, i.system()?);
                Ok(theme_of(&text, &system, None).map(|t| Rc::new(t.variant(dark))))
            })?;
            let report = check::check(&text, user::sources(), &version, theme.flatten().as_ref(), strict);
            bytes::report(o, &report);
        }
        LAYOUT_DRAWN => {
            let (id, text, from, version) = (i.text()?, i.text()?, i.int()?, i.text()?);
            let own = i.texts()?;
            match drawn(&id, &text, from, &version, &own) {
                Ok(d) => {
                    o.tag(0);
                    d.write(o);
                }
                Err(not) => {
                    o.tag(1);
                    o.text(&not.why);
                    o.list(&not.problems, |o, p| o.text(&p.to_string()));
                    bytes::findings(o, &not.findings);
                    o.text_opt(not.fallback.as_ref());
                    o.opt(not.refused.as_ref(), |o, d| d.write(o));
                }
            }
        }
        LAYOUT_ROWS => {
            let (text, own, env) = (i.text()?, i.texts()?, i.text()?);
            o.opt(row_heights(&text, &own, &env), |o, all| o.list(all, Out::number));
        }
        LAYOUT_CELLS => {
            let cells = user::read(&i.text()?).map(|l| user::cells(&l)).unwrap_or_default();
            o.list(cells, |o, c| {
                [c.bounds.left, c.bounds.top, c.bounds.right, c.bounds.bottom].into_iter().for_each(|v| o.number(v));
                o.text(c.kind);
            });
        }
        PACK_CONVERT => convert(i, o)?,
        PACK_SEPARATOR => {
            let (text, own) = (i.text()?, readable(&i.texts()?));
            let app = pack_layouts::app_board("qwerty").ok_or("the app's qwerty does not read")?;
            let texts = Texts { own: &|id| oget(&own, id).cloned(), app: &app_text };
            let (rewritten, said) = match pack_separator::add_separator(bare(&text), &texts, &app) {
                Rewrite::Done(text) => (true, text),
                Rewrite::Kept(why) => (false, why),
            };
            o.flag(rewritten);
            o.text(&said);
        }
        THEME_READ => {
            let (text, system) = (i.text()?, i.system()?);
            let (version, most) = (i.opt(In::text)?, most(i.int()?));
            let read = youmo_scene::theme::reader::theme(bare(&text), &system, version.as_deref(), most);
            bytes::parsed(o, read, bytes::theme);
        }
        THEME_LATER => {
            let (text, version) = (i.text()?, i.opt(In::text)?);
            o.flag(youmo_scene::theme::reader::later_builds(bare(&text), version.as_deref()));
        }
        THEME_BLANK => {
            let (text, system, own) = (i.text()?, i.system()?, i.texts()?);
            let theme = theme_of(&text, &system, None).ok_or("the theme does not read")?;
            o.list(pack_check::hides_required(&Rc::new(theme), &boards(&own)), |o, b| {
                o.text(&b.board);
                o.text(&b.key);
                o.texts(&b.scenes);
                o.list(&b.states, |o, s| o.tag(*s as u8));
            });
        }
        LOOK_READ => {
            let (text, most) = (i.text()?, most(i.int()?));
            bytes::parsed(o, look::reader::read(&text, most), bytes::look);
        }
        LOOK_XML => {
            let file = i.look()?;
            o.text(&look::theme::xml(&file)?);
            o.list(look::theme::file_names(&file.look), |o, (path, name)| {
                o.units(path);
                o.units(&name);
            });
        }
        LOOK_SAVED => o.text(&look::writer::saved(&i.look()?)),
        LOOK_RAISED => match older::read(&i.text()?) {
            Ok((file, older)) => {
                o.tag(0);
                bytes::look(o, &file);
                o.flag(older);
            }
            Err(not) => {
                let (tag, said) = match not {
                    older::Refused::Json => (1, Vec::new()),
                    older::Refused::Version(v) => (2, vec![v]),
                    // kotlinx's words, as the app has always shown them
                    older::Refused::Older(gone) => (
                        3,
                        vec![gone.map_or("a field is not what it is to be".into(), |k| {
                            format!("Key {k} is missing in the map.")
                        })],
                    ),
                    older::Refused::Look(all) => (4, all),
                };
                o.tag(tag);
                o.texts(&said);
            }
        },
        ICON_READ => bytes::parsed(o, svg_subset::read(&i.text()?), bytes::icon),
        RASTER_HEADER => o.opt(raster_icon::header(file.ok_or("no file")?), |o, h| {
            o.int(h.width);
            o.int(h.height);
            o.flag(h.animated);
        }),
        SOUND_READ => bytes::parsed(o, sound_file::read(&i.text()?, file.ok_or("no file")?), |o, s| {
            o.tag(s.format as u8);
            [s.channels, s.rate, s.ms].into_iter().for_each(|v| o.int(v));
        }),
        BLANK_RULE => o.int(blank_keys::RULE),
        _ => return Err(format!("no question {op}")),
    }
    Ok(())
}

fn bare(text: &str) -> &str {
    text.strip_prefix(BOM).unwrap_or(text)
}

// Kotlin's Int.MAX_VALUE is no limit
fn most(n: i32) -> usize {
    usize::try_from(n).unwrap_or(0)
}

fn theme_of(text: &str, system: &youmo_scene::theme::model::SystemColors, version: Option<&str>) -> Option<Theme> {
    youmo_scene::theme::reader::theme(bare(text), system, version, usize::MAX).or_null()
}

fn app_text(id: &str) -> Option<String> {
    built_in::layout(id).map(Into::into)
}

/// Those of a pack's files that stand for the app's.
fn readable(own: &OMap<String, String>) -> OMap<String, String> {
    pack_layouts::readable(own, pack_layouts::replaces)
}

/// Every board of the app's in the order Android's `BuiltInLayouts` has them, for the same blank key found first.
const BOARDS: [&str; 18] = [
    "qwerty",
    "k14",
    "k18",
    "luan17",
    "zhuyin",
    "zhuyin-nine",
    "stroke",
    "number",
    "nine",
    "symbols",
    "emoji",
    "emoticon",
    "emoji-search",
    "expanded-side",
    "expanded-bottom",
    "number-row",
    "wide-pad",
    "wide-columns",
];

fn boards(own: &OMap<String, String>) -> Vec<blank_keys::Board> {
    let app: Vec<_> = BOARDS.iter().filter_map(|id| pack_layouts::app_board(id)).collect();
    pack_layouts::drawn(&app, &readable(own), app_text)
}

struct NotDrawn {
    why: String,
    problems: Vec<Problem>,
    findings: Vec<Finding>,
    fallback: Option<String>,
    /// A user's that reads: its list shows and previews it all the same.
    refused: Option<Box<Drawn>>,
}

impl From<String> for NotDrawn {
    fn from(why: String) -> Self {
        NotDrawn { why, problems: Vec::new(), findings: Vec::new(), fallback: None, refused: None }
    }
}

fn read_or<T>(what: String, p: Parsed<T>) -> Result<T, NotDrawn> {
    match p {
        Parsed::Ok { value, .. } => Ok(value),
        Parsed::Failed(problems) => Err(NotDrawn { problems, ..what.into() }),
    }
}

/// All the keyboard asks of a layout, read once.
struct Drawn {
    layout: Layout,
    fragments: OMap<String, Fragment>,
    base: String,
    fallback: String,
    nodes: Vec<(String, NodeFacts)>,
    form: u8,
    ignored: Vec<Ignored>,
    typed: String,
    tables: Vec<(&'static str, String)>,
}

/// Why a pack's file that is one is no layout, as `ThemePackLayouts` knows it by.
const A_FRAGMENT: &str = "a fragment";

const PACK: i32 = 0;
const OWN: i32 = 1;
const APP: i32 = 2;

fn drawn(id: &str, text: &str, from: i32, version: &str, own: &OMap<String, String>) -> Result<Drawn, NotDrawn> {
    let pack = from == PACK;
    if pack && !pack_layouts::replaces(id) {
        return Err("not a keyboard of the app".to_string().into());
    }
    if from != APP && text.len() > pack_layouts::MAX_BYTES {
        return Err("does not read".to_string().into());
    }
    let own = if pack { readable(own) } else { Vec::new() };
    let text = if pack { pack_layouts::aliased(id, bare(text)) } else { bare(text).to_string() };
    let layout =
        read_or("does not read".into(), reader::layout(&text)).map_err(|not| match reader::fragment(&text) {
            Parsed::Ok { .. } if pack => A_FRAGMENT.to_string().into(),
            _ => not,
        })?;
    let mut fragments: OMap<String, Fragment> = Vec::new();
    let mut lacks = None;
    for p in &layout.parts {
        if let Part::Include(i) = p
            && oget(&fragments, i.src.as_str()).is_none()
        {
            let text = oget(&own, i.src.as_str()).cloned().or_else(|| app_text(&i.src));
            let read = text
                .ok_or_else(|| format!("no fragment {}", i.src).into())
                .and_then(|text| read_or(format!("fragment {} does not read", i.src), reader::fragment(&text)));
            match read {
                Ok(read) => oput(&mut fragments, i.src.clone(), read),
                Err(not) => lacks = lacks.or(Some(not)),
            }
        }
    }
    if let Some(not) = lacks.take_if(|_| from != OWN) {
        return Err(not);
    }
    let (mut base, mut fallback) = (id.to_string(), id.to_string());
    let mut held = None;
    let mut refused = None;
    if pack {
        let app = pack_layouts::app_board(id);
        let app_fragments = app.as_ref().map(|a| &a.fragments).unwrap_or(&Vec::new()).clone();
        let app = app.as_ref().map(|a| &a.layout);
        if let Some(why) = pack_layouts::judge(id, &layout, &fragments, app, &app_fragments, true) {
            return Err(why.into());
        }
        held = Some(key_data::of(id, &layout, &fragments, Mode::Pack, None, None));
    } else if from == OWN {
        let instead = check::base_id(&layout, user::sources());
        let misnamed = || (layout.id != id).then(|| format!("its id is {}, its file's {id}", layout.id).into());
        let not = lacks.or_else(misnamed);
        let findings = check::loaded(&layout, user::sources(), version);
        if not.is_some() || !findings.is_empty() {
            let not = not.unwrap_or_else(|| "not taken".to_string().into());
            refused = Some(NotDrawn { findings, fallback: instead.clone(), ..not });
        }
        let based_on = layout.based_on.as_deref();
        base = based_on.unwrap_or(id).into();
        fallback = instead.unwrap_or_else(|| id.into());
        held = Some(key_data::of(id, &layout, &fragments, Mode::Own, based_on, Some(&fallback)));
    }
    let (layout, fragments, ignored) =
        held.map_or((layout, fragments, Vec::new()), |h| (h.layout, h.fragments, h.ignored));
    let nodes = if from == OWN {
        let app = |b: &str| pack_layouts::app_board(b).map(|b| (b.layout, b.fragments));
        default_marks::own_nodes(&layout, &fragments, Some(&base), &app)
    } else {
        default_marks::nodes(&layout, &fragments)
    };
    let form = default_marks::variant_of(&layout, Some(&fallback)).form as u8;
    // which tables can be typed is asked of the user's alone, and costs four boards
    let typed = if from == OWN { table_keys::typed(&layout, &fragments) } else { String::new() };
    let tables = if from == OWN && table_keys::FAMILIES.contains(&layout.family.as_str()) {
        table_keys::TABLES.iter().map(|(im, _)| (*im, table_keys::missing(im, &typed))).collect()
    } else {
        Vec::new()
    };
    let drawn = Drawn { layout, fragments, base, fallback, nodes, form, ignored, typed, tables };
    match refused {
        Some(not) => Err(NotDrawn { refused: Some(Box::new(drawn)), ..not }),
        None => Ok(drawn),
    }
}

impl Drawn {
    fn write(&self, o: &mut Out) {
        bytes::layout(o, &self.layout);
        bytes::fragments(o, &self.fragments);
        o.text(&self.base);
        o.text(&self.fallback);
        o.list(&self.nodes, |o, (name, n)| {
            o.text(name);
            o.text_opt(n.text.as_ref());
            o.text_opt(n.label.as_ref());
            o.flag(n.typing);
            o.opt(n.popup.as_ref(), bytes::popup);
            o.text_opt(n.letters.as_ref());
            o.text_opt(n.layout_first.as_ref());
            o.int(n.place);
            o.flag(n.function);
            o.flag(n.mark_off);
        });
        o.tag(self.form);
        o.list(&self.ignored, |o, i| {
            o.text(&i.file);
            o.int(i.line);
            o.text(&i.what);
            o.text(&i.key);
        });
        o.text(&self.typed);
        o.pairs(&self.tables);
        // as the scene is given them again
        o.text(&writer::write(&self.layout));
        o.list(&self.fragments, |o, (id, f)| {
            o.text(id);
            o.text(&writer::write_fragment(f));
        });
    }
}

fn row_heights(text: &str, own: &OMap<String, String>, env: &str) -> Option<Vec<f64>> {
    let layout = user::read(text)?;
    let mut fragments = Vec::new();
    for (id, t) in own {
        fragments.push((id.clone(), reader::fragment(bare(t)).or_null()?));
    }
    let env = env_json::read(env).or_null()?;
    Some(expand::rows(&layout, &fragments, &env, None).or_null()?.iter().map(|r| r.height).collect())
}

fn convert(i: &mut In<'_>, o: &mut Out) -> R<()> {
    let theme = i.text()?;
    let meta = i.opt(|i| {
        let mut next = || i.opt(In::text);
        Ok(Meta { author: next()?, version: next()?, license: next()?, min_app: next()?, preview: next()? })
    })?;
    let (id, text, own) = (i.text()?, i.text()?, readable(&i.texts()?));
    let (version, new_id) = (i.text()?, i.opt(In::text)?);
    let sources = user::sources();
    match pack_layouts::convert(&theme, meta.as_ref(), &id, &text, &own, sources, &version, new_id.as_deref()) {
        Converted::Not(why) => {
            o.flag(false);
            o.text(&why);
        }
        Converted::Done { id, name, text, renames, problems, own, commits, refused_by_060 } => {
            o.flag(true);
            [&id, &name, &text].into_iter().for_each(|t| o.text(t));
            o.pairs(&renames);
            bytes::findings(o, &problems);
            o.text(&own);
            o.texts(&commits);
            o.flag(refused_by_060);
        }
    }
    Ok(())
}

/// [a]'s bytes, copied once and never over [most]: Err says why not.
///
/// # Safety
/// [env] is the calling thread's, [a] a live byte[] or null.
unsafe fn copied(env: *mut JNIEnv, a: jbyteArray, most: usize) -> R<Option<Vec<u8>>> {
    if a.is_null() {
        return Ok(None);
    }
    // SAFETY: as above; the array holds [n] bytes, which the region call writes before they are counted
    unsafe {
        let f = &**env;
        let n = (f.v1_6.GetArrayLength)(env, a);
        let len = n as usize;
        if len > most {
            return Err(format!("{len} bytes, over {most}"));
        }
        let mut out: Vec<u8> = Vec::new();
        out.try_reserve_exact(len).map_err(|e| e.to_string())?;
        (f.v1_6.GetByteArrayRegion)(env, a, 0, n, out.as_mut_ptr().cast());
        out.set_len(len);
        Ok(Some(out))
    }
}

unsafe extern "system" fn ask(env: *mut JNIEnv, _: jclass, op: jint, args: jbyteArray, file: jbyteArray) -> jbyteArray {
    // SAFETY: JNI's arguments on JNI's thread
    let (args, file) = unsafe { (copied(env, args, MAX_ARGS), copied(env, file, MAX_FILE)) };
    let done = match (args, file) {
        (Ok(args), Ok(file)) => answered(op, args.as_deref().unwrap_or(&[]), file.as_deref()),
        (Err(why), _) | (_, Err(why)) => broken(why),
    };
    // SAFETY: as above
    unsafe { bytes_out(env, &done) }
}

/// # Safety
/// In `JNI_OnLoad`, on [env]'s thread.
pub(crate) unsafe fn register(env: *mut JNIEnv) -> bool {
    let door = [method(b"ask\0", b"(I[B[B)[B\0", ask as *mut c_void)];
    // SAFETY: as above
    unsafe { bind(env, c"org/fcitx/fcitx5/android/engine/rs/SceneFiles", &door).is_some() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(f: impl FnOnce(&mut Out)) -> Vec<u8> {
        let mut o = Out(Vec::new());
        f(&mut o);
        o.0
    }

    // [op]'s answer on a thread of [stack] bytes
    fn on(stack: usize, op: i32, args: Vec<u8>) -> Vec<u8> {
        std::thread::Builder::new().stack_size(stack).spawn(move || answered(op, &args, None)).unwrap().join().unwrap()
    }

    fn no_colours(o: &mut Out) {
        o.int(0);
        o.int(0);
    }

    #[test]
    fn a_panic_is_an_answer_on_either_thread() {
        for deep in [false, true] {
            let before = crate::scene::scene_panics();
            let said = kept(deep, |_| panic!("out of room"));
            assert!(crate::scene::scene_panics() > before, "counted");
            assert_eq!(&said[..2], [FORMAT, BROKEN]);
            let why = String::from_utf8(said[6..].to_vec()).unwrap();
            assert!(why.contains("out of room") && why.contains("files_door.rs"), "{why}");
        }
    }

    #[test]
    fn arguments_not_as_written_are_an_answer() {
        let layout = built_in::layout("qwerty").unwrap();
        let good = args(|o| {
            ["qwerty", layout].into_iter().for_each(|t| o.text(t));
            o.int(APP);
            o.text("0.8.1");
            o.int(0);
        });
        assert_eq!(answered(LAYOUT_DRAWN, &good, None)[1], ANSWERED);
        // but BLANK_RULE's, which has none
        for op in (LAYOUT_READ..BLANK_RULE).chain([BLANK_RULE + 1]) {
            assert_eq!(answered(op, &[], None)[..2], [FORMAT, BROKEN], "{op}");
            // a length past the end, and one below none
            for n in [i32::MAX, -1] {
                assert_eq!(answered(op, &n.to_le_bytes(), None)[..2], [FORMAT, BROKEN], "{op} {n}");
            }
            for cut in (0..good.len()).step_by(97) {
                answered(op, &good[..cut], None);
            }
        }
    }

    // the deepest a file may nest, on less than the smallest stack a caller has (a Java thread's is 1 MB)
    #[test]
    fn the_questions_asked_on_the_callers_thread_need_little_of_its_stack() {
        const SMALL: usize = 512 << 10;
        let xml = |root: &str, attrs: &str, depth: usize| {
            format!("<{root} {attrs}>{}{}</{root}>", "<g>".repeat(depth - 1), "</g>".repeat(depth - 1))
        };
        let json = |depth: usize| format!("{{\"version\":\"2.1\",\"x\":{}{}}}", "[".repeat(depth), "]".repeat(depth));
        let colour = (0..8).fold("#ffffff".to_string(), |c, _| format!("mix({c}, $key, 50%)"));
        let one = |text: &str| args(|o| o.text(text));
        for depth in [32, 33, 400, 5000] {
            let theme = args(|o| {
                o.text(&xml("theme", "name=\"a\" version=\"4.0\"", depth));
                no_colours(o);
                o.flag(false);
                o.int(i32::MAX);
            });
            assert_eq!(on(SMALL, THEME_READ, theme)[1], ANSWERED);
            let layout = xml("keyboard", "id=\"a\"", depth);
            assert_eq!(on(SMALL, LAYOUT_READ, one(&layout))[1], ANSWERED);
            assert_eq!(on(SMALL, ICON_READ, one(&xml("svg", "viewBox=\"0 0 1 1\"", depth)))[1], ANSWERED);
            assert_eq!(on(SMALL, LOOK_RAISED, one(&json(depth)))[1], ANSWERED);
            let look = args(|o| {
                o.text(&json(depth));
                o.int(400);
            });
            assert_eq!(on(SMALL, LOOK_READ, look)[1], ANSWERED);
        }
        let theme = args(|o| {
            o.text(
                &built_in::theme("pixel")
                    .unwrap()
                    .replace("</theme>", &format!("<style of=\"key\" fill=\"{colour}\"/></theme>")),
            );
            no_colours(o);
            o.flag(false);
            o.int(i32::MAX);
        });
        assert_eq!(on(SMALL, THEME_READ, theme)[1], ANSWERED);
        for (id, text) in built_in::LAYOUTS.iter().filter(|(id, _)| BOARDS.contains(id)) {
            let user = text.replacen(&format!("id=\"{id}\""), "id=\"mine\"", 1);
            for (id, text, from) in [(*id, *text, APP), (*id, *text, PACK), ("mine", &user[..], OWN)] {
                let args = args(|o| {
                    [id, text].into_iter().for_each(|t| o.text(t));
                    o.int(from);
                    o.text("99.0.0");
                    o.int(0);
                });
                assert_eq!(on(SMALL, LAYOUT_DRAWN, args)[1], ANSWERED, "{id} {from}");
            }
        }
    }

    #[test]
    fn a_looks_bytes_read_back_as_the_look() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../keyboard-scene/src/commonTest/data/look-3.0.json");
        let file = look::reader::read(&std::fs::read_to_string(dir).unwrap(), 400).or_null().unwrap();
        let written = args(|o| bytes::look(o, &file));
        assert_eq!(In(&written).look().as_ref(), Ok(&file));
        for cut in 0..written.len() {
            assert!(In(&written[..cut]).look().is_err(), "{cut}");
        }
    }
}
