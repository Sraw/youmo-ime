//! The pencil over a long press's list: which keys have it, and the place it opens on 按键字符和快捷键.
use youmo_board::shortcut_pages::{all, edits_list, place_of};

#[test]
fn every_key_whose_list_the_page_edits_has_the_pencil() {
    for name in ["full/q", "t9/2", "g14/qw", "zy9/1", "num/1", "fn/comma", "fn/period"] {
        assert!(edits_list(name, false), "{name}");
    }
    // Return's list, the space bar's menu, and the like
    for name in ["fn/return", "fn/space", "fn/backspace", "fn/shift", "fn/none"] {
        assert!(!edits_list(name, false) && !edits_list(name, true), "{name}");
    }
    // a board of its own names: where it has a tab
    for name in ["luan17/q", "stroke/1", "wubi3/q"] {
        assert!(!edits_list(name, false) && edits_list(name, true), "{name}");
    }
}

#[test]
fn each_of_them_is_on_the_page() {
    let pages = all(&[]);
    for (name, form) in [("full/q", "full"), ("t9/2", "t9"), ("num/1", "num"), ("fn/comma", "fn")] {
        let (tab, row, key) = place_of(&pages, name, None).unwrap_or_else(|| panic!("{name}"));
        assert_eq!(pages[tab].form, form, "{name}");
        let k = &pages[tab].rows[row][key];
        assert!(k.name == name || k.label == "comma" && name == "fn/comma", "{name}: {k:?}");
    }
    assert_eq!(place_of(&pages, "wubi3/q", Some("gone")), None);
    assert_eq!(place_of(&pages, "full/q", Some("gone")), place_of(&pages, "full/q", None));
}
