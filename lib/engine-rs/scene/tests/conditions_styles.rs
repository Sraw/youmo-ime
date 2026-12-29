//! Condition, based on styles, label lines, built in marks as before.
mod common;
use common::*;
use std::rc::Rc;
use youmo_scene::engine::content::LINES_SCALE;
use youmo_scene::engine::env::{Env, Input, Shift};
use youmo_scene::engine::mark_content::MarkContent;
use youmo_scene::engine::measure::{FixedMeasurer, Material};
use youmo_scene::engine::scene_builder::SceneBuilder;
use youmo_scene::kt::{OMap, oget};
use youmo_scene::layout::model::{Condition, Fragment, Layout};
use youmo_scene::layout::reader;
use youmo_scene::parsed::Parsed;
use youmo_scene::rules::key_marks::At;
use youmo_scene::rules::split_keyboard::Dock;
use youmo_scene::scene::{Scene, TextOp};
use youmo_scene::scene_text;
use youmo_scene::shape::Rect;
use youmo_scene::theme::Theme;
use youmo_scene::theme::reader::theme_plain;
use youmo_scene::theme::selector::{Selector, Target};

// layout-1.xsd's `when=` (README layout #8): terms and-ed, ", " groups or-ed, `!` negates
fn env0() -> Env {
    Env::new(1080.0, 720.0, 2.625)
}

fn holds(text: &str, e: &Env) -> bool {
    ok(Condition::parse(text)).holds(e)
}

fn input(f: impl FnOnce(&mut Input)) -> Input {
    let mut i = Input::default();
    f(&mut i);
    i
}

fn with_input(i: Input) -> Env {
    Env { input: i, ..env0() }
}

#[test]
fn semicolon_key_rule_a1_or_groups() {
    let c = "ime=shuangpin scheme-types=semicolon !split, table-extra=semicolon";
    let shuangpin = with_input(input(|i| {
        i.ime = Some("shuangpin".into());
        i.scheme = Some("Ziranma".into());
        i.scheme_types = vec!["semicolon".into()];
    }));
    assert!(holds(c, &shuangpin));
    assert!(!holds(c, &Env { split: true, ..shuangpin.clone() }), "not split");
    assert!(!holds(c, &env0()), "pinyin");
    let table = |extra: &str| {
        with_input(input(|i| {
            i.ime = Some("table".into());
            i.table = Some("wubi".into());
            i.table_extra = Some(extra.into());
        }))
    };
    assert!(holds(c, &table("semicolon")));
    assert!(!holds(c, &table("star")));
}

#[test]
fn values_and_bare_valued_names() {
    let env = env0();
    assert!(holds("field=url|email", &with_input(input(|i| i.field = Some("email".into())))));
    assert!(!holds("field=url|email", &env));
    assert!(holds("!field=url|email", &env));
    assert!(holds("table", &with_input(input(|i| i.table = Some("wubi".into())))));
    assert!(!holds("table", &env));
    assert!(holds("scheme-types", &with_input(input(|i| i.scheme_types = vec!["semicolon".into()]))));
    assert!(!holds("scheme-types", &env));
    assert!(holds("action=search", &with_input(input(|i| i.action = Some("search".into())))));
    assert!(holds("scheme=Ziranma", &with_input(input(|i| i.scheme = Some("Ziranma".into())))));
    assert!(!holds("split-side=left", &env));
}

#[test]
fn flags() {
    let env = env0();
    let all = Env {
        compact: true,
        landscape: true,
        split: true,
        floating: Some(0.85),
        one_handed: Dock::Left,
        shift: Shift::Lock,
        input: input(|i| {
            i.roots = true;
            i.voice = true;
            i.hold_voice = true;
            i.lang_key = true;
            i.composing = true;
            i.looking_up = true;
            i.table_look_up = true;
            i.under_backspace_on_top = true;
            i.filter_tones = true;
            i.filter_kinds = true;
            i.filter_singles = true;
            i.filter_strokes = true;
        }),
        ..env.clone()
    };
    let off = with_input(input(|i| i.lang_key = false));
    for flag in Condition::FLAGS {
        // one thumb's keyboard is only while the letters do not split (SplitKeyboard.placement), nor float; roots not while shifted
        let on = match flag {
            "one-handed" => Env { split: false, floating: None, ..all.clone() },
            "roots" => Env { shift: Shift::None, ..all.clone() },
            _ => all.clone(),
        };
        assert!(holds(flag, &on), "{flag}");
        assert!(!holds(flag, &off), "{flag}");
    }
    // a floating keyboard is never one-handed: it is placed by its own (FloatingKeyboard)
    assert!(!holds("one-handed", &Env { one_handed: Dock::Left, floating: Some(0.85), ..env.clone() }));
    assert!(holds("shifted", &Env { shift: Shift::Once, ..env.clone() }));
    // ⇧ on a table: the letter on the key, not its roots
    assert!(!holds("roots", &Env { shift: Shift::Once, input: input(|i| i.roots = true), ..env.clone() }));
    assert!(!holds("caps-lock", &Env { shift: Shift::Once, ..env }));
}

#[test]
fn malformed_conditions_are_problems() {
    for t in ["", "ime=pin yin", "weather=rain", "composing=yes"] {
        assert!(matches!(Condition::parse(t), Parsed::Failed(_)), "{t}");
    }
    assert_eq!("!split, ime=a|b", ok(Condition::parse("!split, ime=a|b")).to_string());
}

// a layout of the user's styled as the board it is based on: `<board>/<key>`, `<board>/*` and
// `@keyboard=<board>` select both its own id and its based-on
fn s(text: &str) -> Selector {
    Selector::parse(text).unwrap()
}

fn mine() -> Target {
    Target {
        widget: "key".into(),
        board: Some("my-qwerty".into()),
        key: Some("q".into()),
        classes: ["letter".to_string()].into(),
        base: Some("qwerty".into()),
        ..Default::default()
    }
}

#[test]
fn a_boards_name_selects_its_own_id_and_its_base() {
    for sel in ["qwerty/q", "qwerty/*", "my-qwerty/q", "my-qwerty/*", "key"] {
        assert!(s(sel).selects(&mine()), "{sel}");
    }
    for sel in ["nine/q", "qwerty/w", "k18/*"] {
        assert!(!s(sel).selects(&mine()), "{sel}");
    }
    // none based on: its own id alone
    assert!(!s("qwerty/q").selects(&Target { base: None, ..mine() }));
    // the order of the styles as before: a name's selector weighs what it weighed
    assert_eq!(s("qwerty/q").specificity(), s("my-qwerty/q").specificity());
}

#[test]
fn the_environment_is_in_the_bases_keyboard_scene_too() {
    let env = Env { board: Some("my-qwerty".into()), base: Some("qwerty".into()), ..portrait() };
    let sc = env.scenes();
    assert!(sc.contains(&"keyboard=qwerty".to_string()) && sc.contains(&"keyboard=my-qwerty".to_string()));
    assert!(!Env { base: None, ..env }.scenes().contains(&"keyboard=qwerty".to_string()));
}

fn fill(
    theme: &Rc<Theme>,
    layout: &Layout,
    fragments: &OMap<String, Fragment>,
    base: Option<&str>,
    key: &str,
) -> Option<usize> {
    let env = Env { board: Some(layout.id.clone()), base: base.map(Into::into), ..portrait() };
    let b = SceneBuilder::new(theme.clone(), &env, &FixedMeasurer, &Material, None);
    oget(&b.sources(layout, fragments, key, None, &Default::default()), "fill").copied()
}

fn styled(style: &str) -> Rc<Theme> {
    Rc::new(ok(theme_plain(&material_light_source().replace("</theme>", &format!("{style}</theme>")))))
}

#[test]
fn a_scene_of_the_users_layout_takes_the_bases_styles() {
    let layout = layout(&test_data("qwerty.xml").replacen("id=\"qwerty\"", "id=\"my-qwerty\" based-on=\"qwerty\"", 1));
    let theme = styled(
        "<style select=\"qwerty/q\" fill=\"#ff0000\"/>\n<style select=\"@keyboard=qwerty my-qwerty/w\" fill=\"#00ff00\"/>\n",
    );
    let named = theme.styles.len() - 2;
    let scened = theme.styles.len() - 1;
    let none = Vec::new();
    assert_eq!(Some(named), fill(&theme, &layout, &none, Some("qwerty"), "q"));
    assert_eq!(Some(scened), fill(&theme, &layout, &none, Some("qwerty"), "w"));
    assert_ne!(Some(named), fill(&theme, &layout, &none, None, "q"));
    assert_ne!(Some(scened), fill(&theme, &layout, &none, None, "w"));
}

// L8 (§10): the layout maker's 17 keys example, based on k18: a theme's style for an 18 keys key by its id is the
// 17 keys' key of that id's too; HJK, a key of its own, takes what is written for k17/hjk, not k18's H or JK
#[test]
fn a_themes_eighteen_keys_styles_are_the_seventeen_keys_of_the_same_id() {
    let layout = layout(&test_data("../../../../../web/theme-maker/examples/layouts/k17.layout"));
    assert_eq!(Some("k18"), layout.based_on.as_deref());
    let fragments = vec![("grouped-bottom".to_string(), ok(reader::fragment(&test_data("grouped-bottom.xml"))))];
    // k18/r2c4 (H) last: were it HJK's, it would be the one taken
    let theme = styled(
        "<style select=\"k18/r1c1\" fill=\"#ff0000\"/>\n<style select=\"k17/hjk\" fill=\"#0000ff\"/>\n<style select=\"k18/r2c4\" fill=\"#00ff00\"/>\n",
    );
    let n = theme.styles.len();
    let (q, hjk, h) = (n - 3, n - 2, n - 1);
    assert_eq!(Some(q), fill(&theme, &layout, &fragments, Some("k18"), "r1c1"));
    assert_eq!(Some(hjk), fill(&theme, &layout, &fragments, Some("k18"), "hjk"));
    assert_ne!(Some(h), fill(&theme, &layout, &fragments, Some("k18"), "hjk"));
    // the app's 18 keys' style not the user's where the scene is not based on it
    assert_ne!(Some(q), fill(&theme, &layout, &fragments, None, "r1c1"));
}

// a pack's 乱序17 written with its finals under the initials (the app's own has none)
const TWO_LINES: &str = "luan17-full-names";

fn len16(s: &str) -> f64 {
    s.encode_utf16().count() as f64
}

#[test]
fn a_labels_lines_after_the_first_smaller_in_one_lines_height() {
    let s = forms::scene(TWO_LINES, &forms::env(TWO_LINES, &portrait()));
    for (id, lines) in [("h", ["HP", "a ia ua"]), ("x", ["X", "o uai uan ü"]), ("d", ["D", "u"])] {
        let t: Vec<TextOp> = texts(&s, id).into_iter().filter(|x| lines.contains(&x.text.as_str())).collect();
        assert_eq!(lines.to_vec(), t.iter().map(|x| x.text.as_str()).collect::<Vec<_>>(), "{id}");
        near(LINES_SCALE * t[0].size, t[1].size, &format!("{id}: the finals smaller"));
        assert!(t[1].baseline > t[0].baseline, "{id}: the finals under");
        let f = face(&s, id);
        // FakeMeasurer's 0.6 em a letter
        let wide = |x: &TextOp| 0.6 * len16(&x.text) * x.size;
        near(f.center_x(), t[0].x + wide(&t[0]) / 2.0, &format!("{id} centred"));
        near(f.center_x(), t[1].x + wide(&t[1]) / 2.0, &format!("{id} centred"));
        assert!(t.iter().all(|x| x.x >= f.left && x.x + wide(x) <= f.right + 0.01), "{id} inside its face");
    }
    // a key whose lines fit keeps its size
    near(texts(&s, "d").iter().find(|x| x.text == "D").unwrap().size, 20.0 * DENSITY, "");
}

// FakeMeasurer's ink: 0.6 em a letter (1 em a wide one), 0.7 em above the baseline
fn text_ink(t: &TextOp) -> Rect {
    let w: f64 = t.text.encode_utf16().map(|c| if c >= 0x2E80 { 1.0 } else { 0.6 }).sum();
    Rect::new(t.x, t.baseline - 0.7 * t.size, t.x + w * t.size, t.baseline)
}

fn meets(a: &Rect, o: &Rect) -> bool {
    a.left < o.right && o.left < a.right && a.top < o.bottom && o.top < a.bottom
}

fn is_label(t: &TextOp) -> bool {
    t.part.as_deref() == Some("label")
}

// @Uat("SP-76")
#[test]
fn luan17s_keys_show_only_their_initials() {
    let s = forms::scene("luan17", &forms::env("luan17", &portrait()));
    let initials: Vec<Vec<String>> =
        "HP Sh Zh B X MS L D Y WZ JK NR Ch Q G CF T".split(' ').map(|x| vec![x.to_string()]).collect();
    let labels: Vec<Vec<String>> = "hszbxmldywjncqgft"
        .chars()
        .map(|id| texts(&s, &id.to_string()).into_iter().filter(is_label).map(|t| t.text).collect())
        .collect();
    assert_eq!(initials, labels);
}

// @Uat("SP-76")
#[test]
fn a_labels_lines_give_way_to_the_keys_marks_as_one_label() {
    // short keys, and a long shortcut on x and q: a pack's two lines and 乱序17's own one alike
    for (board, prefix, lines) in [(TWO_LINES, "full", 2), ("luan17", "luan17", 1)] {
        let form = forms::env(board, &Env { height: 400.0, ..compact() });
        let extra: OMap<String, MarkContent> = vec![
            (format!("{prefix}/x:down"), MarkContent::text("abcdefgh", None, None)),
            (format!("{prefix}/q:down"), MarkContent::text("【】", None, None)),
        ];
        let mut env = form.clone();
        env.marks.shortcuts = youmo_scene::kt::oplus(&form.marks.shortcuts, &extra);
        env.marks.user = extra.iter().map(|x| x.0.clone()).collect();
        let s = forms::scene(board, &env);
        for id in ["x", "q", "h"] {
            let (labels, marks): (Vec<TextOp>, Vec<TextOp>) = texts(&s, id).into_iter().partition(is_label);
            assert_eq!(lines, labels.len(), "{board} {id}");
            let drawn: Vec<Rect> =
                marks.iter().map(text_ink).chain(icon_boxes(&s, id).into_iter().map(|x| x.1)).collect();
            assert!(!drawn.is_empty(), "{board} {id}: its marks drawn");
            for l in &labels {
                for m in &drawn {
                    assert!(!meets(&text_ink(l), m), "{board} {id}: {} under a mark at {m:?}", l.text);
                }
            }
        }
    }
}

// With no mark of the user's, every board in every form draws its built-in marks as committed (built-in-marks.txt), for every place the two ways' marks may be put.
const MARK_BOARDS: [&str; 8] = ["qwerty", "nine", "k14", "k18", "zhuyin", "zhuyin-nine", "number", "symbols"];
const AT: [At; 7] = [At::TopRight, At::BottomRight, At::TopLeft, At::BottomLeft, At::Top, At::Bottom, At::None];

fn places() -> Vec<(At, At)> {
    AT.iter().flat_map(|&up| AT.iter().filter(move |&&d| d != up || d == At::None).map(move |&d| (up, d))).collect()
}

// FNV-1a over UTF-16 units, so the JVM and JS agree
fn hash(s: &str) -> String {
    let mut h: u64 = 0x811c9dc5;
    for c in s.encode_utf16() {
        h = ((h ^ c as u64) * 0x01000193) & 0xffffffff;
    }
    format!("{h:08x}")
}

fn marks_line(board: &str, form_name: &str, form: &Env) -> String {
    let env = forms::env(board, form);
    let hashes: Vec<String> = places()
        .into_iter()
        .map(|(up, down)| {
            let mut e = env.clone();
            e.marks.up_at = up;
            e.marks.down_at = down;
            let s: Scene = forms::scene(board, &e);
            hash(&scene_text::of(&s))
        })
        .collect();
    format!("{board} {form_name} {}", hashes.join(" "))
}

#[test]
fn built_in_marks_are_drawn_as_before() {
    let p = places();
    let header = format!(
        "# recorded at c474e75e9 (Return's 换行 menu item); record anew only for a reviewed change, its reason in the commit. board form, then a hash of the scene for each up/down place: {}",
        p.iter().map(|(u, d)| format!("{u:?}/{d:?}")).collect::<Vec<_>>().join(" ")
    );
    let forms = forms::all();
    let mut lines = vec![header];
    for b in MARK_BOARDS {
        for (f, env) in &forms {
            lines.push(marks_line(b, f, env));
        }
    }
    if youmo_golden::recording() {
        return hold_data(&[("built-in-marks.txt".to_string(), lines.join("\n") + "\n")]);
    }
    let committed: Vec<String> =
        test_data("built-in-marks.txt").lines().filter(|l| !l.is_empty()).map(String::from).collect();
    let changed: Vec<String> = lines
        .iter()
        .zip(&committed)
        .filter(|(now, was)| now != was)
        .map(|(now, was)| {
            let n: Vec<&str> = now.split(' ').collect();
            let w: Vec<&str> = was.split(' ').collect();
            let at: Vec<String> = (0..p.len())
                .filter(|i| n.get(i + 2) != w.get(i + 2))
                .map(|i| format!("{:?}/{:?}", p[i].0, p[i].1))
                .collect();
            format!("{} in form {}, up at / down at: {}", n[0], n[1], at.join(", "))
        })
        .collect();
    assert!(
        changed.is_empty() && lines.len() == committed.len(),
        "built-in marks drawn otherwise:\n{}",
        changed.join("\n")
    );
}
