//! The built-in layouts read as the Kotlin reader reads them.
use std::path::PathBuf;
use youmo_scene::layout::reader;

fn scene_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../keyboard-scene/src")
}

#[test]
fn built_in_layouts_read() {
    let mut n = 0;
    for e in std::fs::read_dir(scene_dir().join("commonMain/layouts")).unwrap() {
        let p = e.unwrap().path();
        let t = std::fs::read_to_string(&p).unwrap();
        let root = youmo_scene::xml::parse(&t, false).or_null().unwrap();
        if root.name == "fragment" {
            let r = reader::fragment_of(&root);
            assert!(
                r.value().is_some() && r.warnings().is_empty(),
                "{}: {:?} {:?}",
                p.display(),
                r.problems(),
                r.warnings()
            );
        } else {
            let r = reader::layout_of(&root);
            assert!(
                r.value().is_some() && r.warnings().is_empty(),
                "{}: {:?} {:?}",
                p.display(),
                r.problems(),
                r.warnings()
            );
        }
        n += 1;
    }
    assert!(n >= 16, "{n} layouts");
}
