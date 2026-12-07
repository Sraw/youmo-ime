//! The built-in themes and the commonTest fixtures read as the Kotlin reader reads them.
use std::path::PathBuf;
use youmo_scene::theme::reader;

fn scene_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../keyboard-scene/src")
}

#[test]
fn built_in_themes_read() {
    let dir = scene_dir().join("commonMain/themes");
    let mut n = 0;
    for e in std::fs::read_dir(&dir).unwrap() {
        let p = e.unwrap().path();
        if p.extension().is_some_and(|x| x == "xml") {
            let t = std::fs::read_to_string(&p).unwrap();
            let r = reader::theme_plain(&t);
            assert!(r.value().is_some(), "{}: {:?}", p.display(), r.problems());
            assert!(r.warnings().is_empty(), "{}: {:?}", p.display(), r.warnings());
            n += 1;
        }
    }
    assert!(n >= 7, "{n} themes");
}

#[test]
fn fixtures_read() {
    for f in ["material-light.xml", "material-dark.xml", "transparent.xml"] {
        let t = std::fs::read_to_string(scene_dir().join("commonTest/data").join(f)).unwrap();
        let r = reader::theme_plain(&t);
        assert!(r.value().is_some(), "{f}: {:?}", r.problems());
        assert!(r.warnings().is_empty(), "{f}: {:?}", r.warnings());
    }
}

// Kotlin ThemeTest.aThemeOfEveryLaterStageImports: a theme written for a later stage still imports
#[test]
fn a_theme_of_every_later_stage_imports() {
    use youmo_scene::theme::colors::Argb;
    use youmo_scene::theme::model::KeyboardSizes;
    use youmo_scene::theme::values::Twin;
    let t = std::fs::read_to_string(scene_dir().join("commonTest/data/reserved.xml")).unwrap();
    let r = reader::theme_plain(&t);
    let warnings: Vec<String> = r.warnings().iter().map(|w| format!("{}|{}", w.line, w.message)).collect();
    let theme = r.or_null().expect("reads");
    assert_eq!((true, true), theme.variants);
    assert_eq!(Some(&Argb(0xFF303030_u32 as i32)), youmo_scene::kt::oget(&theme.variant(true).colors, "key"));
    assert_eq!(Some("0.6.0"), theme.meta.as_ref().and_then(|m| m.min_app.as_deref()));
    assert_eq!(
        vec![
            "79|transition= on clipboard does nothing: it reads fill radius color",
            "79|fill= on candidate:first comment does nothing: it reads color",
            "79|transition= on candidate:first comment does nothing: it reads color",
            "81|tail= does nothing beside a shape that is no bubble: only a bubble has a tail",
            "83|<sound key=\"key\"> is not supported by this version, ignored",
        ],
        warnings
    );
    assert_eq!(
        KeyboardSizes {
            height: Some(Twin { portrait: 38.0, landscape: 52.0 }),
            side_padding: Some(Twin { portrait: 8.0, landscape: 48.0 }),
            bottom_padding: None,
        },
        theme.keyboard_sizes()
    );
}

// the lists kept by hand are the directories' files, so a layout or theme added to Kotlin's is not missed here
#[test]
fn the_built_in_lists_are_the_directories() {
    let names = |dir: &str| {
        let mut v: Vec<String> = std::fs::read_dir(scene_dir().join(dir))
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|x| x == "xml"))
            .map(|p| p.file_stem().unwrap().to_string_lossy().into_owned())
            .collect();
        v.sort();
        v
    };
    let listed = |l: &[(&str, &str)]| {
        let mut v: Vec<String> = l.iter().map(|(n, _)| n.to_string()).collect();
        v.sort();
        v
    };
    assert_eq!(names("commonMain/layouts"), listed(&youmo_scene::built_in::LAYOUTS));
    assert_eq!(names("commonMain/themes"), listed(&youmo_scene::built_in::THEMES));
}
