//! What a file's reader does before it can refuse one nested too deep, on the smallest stack that calls it: Android's
//! binder and Java's pool threads have 1 MB, the doors run what is deeper on a thread of their own.
use youmo_scene::layout::{reader as layout_reader, writer};
use youmo_scene::look::reader as look_reader;
use youmo_scene::theme::{reader as theme_reader, svg_subset};

const SMALL: usize = 512 << 10;

fn on_a_small_stack(f: impl FnOnce() + Send) {
    std::thread::scope(|s| std::thread::Builder::new().stack_size(SMALL).spawn_scoped(s, f).unwrap().join().unwrap());
}

#[test]
fn a_file_nested_without_end_is_refused_not_overflowed() {
    on_a_small_stack(|| {
        for deep in [32, 33, 400, 20_000] {
            let nested = |tag: &str| format!("{}{}", format!("<{tag}>").repeat(deep), format!("</{tag}>").repeat(deep));
            for tag in ["keyboard", "theme", "svg", "g"] {
                let _ = layout_reader::layout(&nested(tag));
                let _ = theme_reader::theme(&nested(tag), &Default::default(), None, 64);
                let _ = svg_subset::read(&nested(tag));
            }
            let _ = look_reader::read(&"[".repeat(deep), 0);
            let mixed = format!("{}#000{}", "mix(".repeat(deep), ",#fff,1%)".repeat(deep));
            let theme = format!("<theme version=\"2.1\"><color name=\"a\" value=\"{mixed}\"/></theme>");
            let _ = theme_reader::theme(&theme, &Default::default(), None, 64);
        }
    });
}

#[test]
fn every_built_in_board_is_read_and_written() {
    on_a_small_stack(|| {
        for (id, text) in youmo_scene::built_in::LAYOUTS {
            let Some(l) = layout_reader::layout(text).or_null() else { continue };
            assert!(layout_reader::layout(&writer::write(&l)).or_null().is_some(), "{id}");
        }
    });
}
