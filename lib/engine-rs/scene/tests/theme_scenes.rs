//! Kotlin ThemeScenesTest: what is typed as a theme's scenes, the cascades they make, the keyboard's size.
mod common;
use common::*;
use std::rc::Rc;
use youmo_scene::engine::env::{Env, Input};
use youmo_scene::kt::oget;
use youmo_scene::theme::Theme;
use youmo_scene::theme::cascade::{Cascade, Cascades, KEPT, KeyLook};
use youmo_scene::theme::colors::ColorExpr;
use youmo_scene::theme::model::KeyboardSizes;
use youmo_scene::theme::reader::theme_plain;
use youmo_scene::theme::selector::{Set, Target};
use youmo_scene::theme::values::{Fill, Twin, Value};

fn read(styles: &[&str]) -> Rc<Theme> {
    Rc::new(ok(theme_plain(&with_style(styles))))
}

fn set_of(v: Vec<String>) -> Set {
    v.into_iter().collect()
}

fn input(ime: Option<&str>, table: Option<&str>, field: Option<&str>) -> Input {
    Input { ime: ime.map(Into::into), table: table.map(Into::into), field: field.map(Into::into), ..Input::default() }
}

#[test]
fn typed_scenes_select_as_the_environment_is() {
    let t = read(&[
        "<style select=\"@im=wubi key\" fill=\"#000001\"/>\n<style select=\"@field=password key\" fill=\"#000002\"/>\n<style select=\"@keyboard=nine key\" fill=\"#000003\"/>",
    ]);
    let q = Target {
        widget: "key".into(),
        board: Some("qwerty".into()),
        key: Some("q".into()),
        classes: ["letter".to_string()].into(),
        ..Default::default()
    };
    let fill = |env: &Env| {
        let v = Cascade::new(t.clone(), &set_of(env.scenes())).of(&q);
        match (KeyLook { v: &v, theme: &t }).fill() {
            Some(Fill::Solid(c)) => c.clone(),
            x => panic!("{x:?}"),
        }
    };
    let plain = portrait();
    let before = fill(&plain);
    let wubi = Env { input: input(Some("table"), Some("wubi"), Some("text")), ..plain.clone() };
    let c = |s: &str| ColorExpr::parse(s).unwrap();
    assert_eq!(c("#000001"), fill(&wubi));
    // a table by its kind is no table by its name
    assert_eq!(before, fill(&Env { input: input(Some("table"), Some("cangjie"), Some("text")), ..plain.clone() }));
    assert_eq!(c("#000002"), fill(&Env { input: input(Some("pinyin"), None, Some("password")), ..plain.clone() }));
    assert_eq!(before, fill(&Env { input: input(Some("pinyin"), None, Some("text")), ..plain.clone() }));
    assert_eq!(c("#000003"), fill(&Env { board: Some("nine".into()), ..plain.clone() }));
    assert_eq!(before, fill(&Env { board: Some("qwerty".into()), ..plain.clone() }));
    // as specific as a class: the later of two that both hold, the password's
    assert_eq!(
        c("#000002"),
        fill(&Env { input: Input { field: Some("password".into()), ..wubi.input.clone() }, ..wubi })
    );
    // no warning: they work now
    assert!(
        warnings(&with_style(&["<style select=\"@im=wubi @field=url @keyboard=k18 key\" fill=\"#000001\"/>"]))
            .is_empty()
    );
    assert!(warnings(&with_style(&["<style select=\"@im=pinyin key, @im=table key\" fill=\"#000001\"/>"])).is_empty());
    // an input method the app has none of: read, warned of, once; it selects nothing
    let wubbi = with_style(&["<style select=\"@im=wubbi key, @im=wubbi @dark key\" fill=\"#000001\"/>"]);
    assert_eq!(vec!["@im=wubbi is no input method of this app: it selects nothing"], warnings(&wubbi));
}

// what the input method, the field and the board make of a theme's cascades: none more where it names
// none of them, and for one that does, one for each set of those it names met together (060-render-p3 T5)
#[test]
fn cascades_are_kept_by_the_scenes_a_theme_names() {
    let ims = [
        input(Some("pinyin"), None, None),
        input(Some("shuangpin"), None, None),
        input(Some("english"), None, None),
        input(Some("table"), Some("wubi"), None),
        input(Some("table"), Some("cangjie"), None),
        input(None, None, None),
    ];
    let fields = [Some("text"), Some("password"), Some("url"), Some("email"), Some("number"), None];
    let made = |theme: &Rc<Theme>, board: &str| {
        let c = Cascades::new(theme.clone());
        for im in &ims {
            for field in fields {
                for dark in [false, true] {
                    let env = Env {
                        input: Input { field: field.map(Into::into), ..im.clone() },
                        board: Some(board.into()),
                        dark,
                        ..portrait()
                    };
                    let s = set_of(env.scenes());
                    c.of(&s);
                    c.of(&s.iter().filter(|x| *x != "flat").cloned().collect());
                }
            }
        }
        c.size()
    };
    // material-light names no scene of these: one, whatever is typed
    assert_eq!(1, made(&material_light(), "qwerty"));
    let named = read(&[
        "<style select=\"@im=wubi key\" fill=\"#000001\"/>\n<style select=\"@field=password key, @field=url key\" fill=\"#000002\"/>\n<style select=\"@keyboard=nine key\" fill=\"#000003\"/>",
    ]);
    for board in ["qwerty", "nine"] {
        // wubi or not, a password, a URL or neither; light or dark the same, the theme naming no @dark
        assert_eq!(2 * 3, made(&named, board), "{board}");
    }
}

// a theme naming many scenes: the last Cascades.KEPT used kept, the least used let go first
#[test]
fn cascades_kept_are_the_last_used() {
    let many = read(&[
        "<style select=\"@im=wubi key, @field=password key, @field=url key, @keyboard=nine key\" fill=\"#000001\"/>\n<style select=\"@dark key, @landscape key, @compact key\" fill=\"#000002\"/>",
    ]);
    let names = ["im=wubi", "field=password", "keyboard=nine", "dark", "landscape", "compact"];
    // 2^6 sets of them, then the URL's
    let sets: Vec<Set> = (0..64)
        .map(|bits: u32| {
            names.iter().enumerate().filter(|(i, _)| bits >> i & 1 == 1).map(|(_, n)| n.to_string()).collect()
        })
        .collect();
    let c = Cascades::new(many);
    let made: Vec<Rc<Cascade>> = sets.iter().map(|s| c.of(s)).collect();
    // the indices here are for 32 kept of 64: a new cap is a new test
    assert_eq!(32, KEPT, "the cap these indices assume");
    // the last 32 kept, 32 to 63, the oldest first
    assert_eq!(KEPT, c.size());
    assert!(Rc::ptr_eq(&made[63], &c.of(&sets[63])));
    // 33 used again: the newest now
    assert!(Rc::ptr_eq(&made[33], &c.of(&sets[33])));
    // 0 let go, made again; 32 let go for it, the least used
    assert!(!Rc::ptr_eq(&made[0], &c.of(&sets[0])));
    assert!(!Rc::ptr_eq(&made[32], &c.of(&sets[32])));
    // 34 let go for that, 33 still kept
    assert!(Rc::ptr_eq(&made[33], &c.of(&sets[33])));
    assert_eq!(KEPT, c.size());
    // a scene the theme names not: the same as without it
    let mut split = sets[1].clone();
    split.insert("split".into());
    assert!(Rc::ptr_eq(&c.of(&split), &c.of(&sets[1])));
    let url: Set = ["field=url".to_string()].into();
    let url_split: Set = ["field=url".to_string(), "split".to_string()].into();
    assert!(Rc::ptr_eq(&c.of(&url), &c.of(&url_split)));
}

fn sizes(style: &str) -> KeyboardSizes {
    read(&[style]).keyboard_sizes()
}

fn twin(portrait: f64, landscape: f64) -> Option<Twin> {
    Some(Twin { portrait, landscape })
}

fn single(v: Vec<String>, what: &str) {
    assert_eq!(1, v.len(), "{v:?}");
    assert!(v[0].contains(what), "{v:?}");
}

#[test]
fn the_keyboards_size_is_read_and_checked() {
    assert_eq!(KeyboardSizes::default(), material_light().keyboard_sizes());
    assert_eq!(
        KeyboardSizes { height: twin(40.0, 40.0), side_padding: twin(0.0, 24.5), bottom_padding: twin(4.0, 0.0) },
        sizes("<style select=\"keyboard\" height=\"40%\" side-padding=\"0 24.5dp\" bottom-padding=\"4dp 0\"/>")
    );
    assert!(warnings(&with_style(&["<style select=\"keyboard\" height=\"20% 90%\"/>"])).is_empty());
    // the later style's, a property at a time
    let two = "<style select=\"keyboard\" height=\"30% 40%\" side-padding=\"8dp\"/>\n<style select=\"keyboard\" height=\"35% 45%\"/>";
    assert_eq!(
        KeyboardSizes { height: twin(35.0, 45.0), side_padding: twin(8.0, 8.0), bottom_padding: None },
        sizes(two)
    );
    // out of the settings' ranges, of another unit, three values: refused
    for bad in [
        "height=\"95%\"",
        "height=\"9%\"",
        "height=\"19.5%\"",
        "height=\"300dp\"",
        "side-padding=\"301dp\"",
        "side-padding=\"5%\"",
        "bottom-padding=\"101dp\"",
        "bottom-padding=\"-1dp\"",
        "height=\"30% 40% 50%\"",
        "height=\"\"",
    ] {
        let p = problems(&with_style(&[&format!("<style select=\"keyboard\" {bad}/>")]));
        assert!(p.first().is_some_and(|x| x.contains(&bad[..bad.find('=').unwrap()])), "{bad}: {p:?}");
    }
    // under a scene: of its form, ignored with a warning; one size a theme
    single(
        warnings(&with_style(&["<style select=\"@landscape keyboard\" height=\"40%\"/>"])),
        "height= of a keyboard under a scene is ignored",
    );
    // in a state: the same, said so
    single(
        warnings(&with_style(&["<style select=\"keyboard:pressed\" height=\"40%\"/>"])),
        "height= of a keyboard in a state is ignored",
    );
    // in a list with another widget: said so, and the other's ignored too (the bar's height read on a style of bars alone, T6b)
    let listed = warnings(&with_style(&["<style select=\"keyboard, bar\" height=\"40%\"/>"]));
    assert_eq!(2, listed.len(), "{listed:?}");
    assert!(listed[0].contains("height= of a keyboard in a list of other widgets is ignored"), "{listed:?}");
    assert!(listed[1].contains("height= is not supported"), "{listed:?}");
    assert_eq!(KeyboardSizes::default(), sizes("<style select=\"keyboard, bar\" height=\"40%\"/>"));
    assert_eq!(KeyboardSizes::default(), sizes("<style select=\"@landscape keyboard\" height=\"40%\"/>"));
    assert!(!problems(&with_style(&["<style select=\"@landscape keyboard\" height=\"95%\"/>"])).is_empty());
    // the bar's (T6b): 80%–140% of its height of 候选字号, under a scene too; else refused; on another widget ignored
    let bar = read(&["<style select=\"@landscape bar\" height=\"85%\"/>"]);
    assert_eq!(Some(&Value::Percent(85.0)), oget(&bar.styles.last().unwrap().values, "height"));
    for wrong in ["40dp", "79%", "141%", "100% 90%"] {
        assert!(
            !problems(&with_style(&[&format!("<style select=\"bar\" height=\"{wrong}\"/>")])).is_empty(),
            "{wrong}"
        );
    }
    single(warnings(&with_style(&["<style select=\"candidate\" height=\"40dp\"/>"])), "height= is not supported");
    // the toolbar's icons', all or a button's own, 80%–140% too; the same lit and pressed
    for on in ["toolbar", "toolbar/emoji", "@landscape toolbar/key-sound-off", "toolbar, toolbar/voice"] {
        let style = |v: &str| with_style(&[&format!("<style select=\"{on}\" height=\"{v}\"/>")]);
        assert_eq!(Vec::<String>::new(), warnings(&style("140%")), "{on}");
        for wrong in ["28dp", "79%", "141%", "100% 90%"] {
            // as 0.8.0 took it: imported, said to do nothing
            single(warnings(&style(wrong)), "80%–140%, ignored");
        }
    }
    let told = |select: &str, props: &str| warnings(&with_style(&[&format!("<style select=\"{select}\" {props}/>")]));
    for state in ["selected", "pressed"] {
        single(
            told(&format!("toolbar:{state}"), "height=\"120%\""),
            &format!("height= on toolbar:{state} does nothing"),
        );
        single(
            told(&format!("toolbar/emoji:{state}"), "height=\"120%\""),
            &format!("height= on toolbar/emoji:{state} does nothing"),
        );
    }
    single(told("toolbar/emoji", "fill=\"#123456\""), "fill= on toolbar/emoji does nothing: it reads height");
    single(told("toolbar/emojis", "height=\"120%\""), "toolbar/emojis is no button of the toolbar");
    single(told("@floating toolbar/emoji", "height=\"120%\""), "@floating toolbar/emoji never matches");
    // with today's properties, the keyboard's fill still works
    let both = read(&["<style select=\"keyboard\" fill=\"#123456\" height=\"40%\"/>"]);
    let mut keys: Vec<&str> = both.styles.last().unwrap().values.iter().map(|x| x.0.as_str()).collect();
    keys.sort();
    assert_eq!(vec!["fill", "height"], keys);
}
