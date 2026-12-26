//! A lone key cell's layout, as the settings draw one.
use crate::layout::model::{Cell, Key, KeyAttrs, Layout, OnSplit, Part, Row, RowSplit};

/// Kotlin `SceneKeyCell.KEY`: a cell's lone key, its row and layout.
pub const KEY: &str = "key";

/// Kotlin `SceneKeyCell.build`'s layout: the one key, of the cell's attributes.
pub fn cell_layout(attrs: KeyAttrs) -> Layout {
    let key = Key {
        id: KEY.into(),
        condition: None,
        attrs,
        popup: None,
        menu: Vec::new(),
        line: 0,
        variants: Vec::new(),
        letters: None,
        lean: None,
        place: None,
    };
    let row = Row {
        id: None,
        indent: 0.0,
        end_indent: 0.0,
        height: 1.0,
        condition: None,
        split: RowSplit::Halves,
        defaults: KeyAttrs::default(),
        cells: vec![Cell::Key(key)],
        line: 0,
    };
    Layout {
        id: KEY.into(),
        name: KEY.into(),
        family: KEY.into(),
        columns: 1.0,
        on_split: OnSplit::None,
        defaults: KeyAttrs::default(),
        parts: vec![Part::Row(row)],
        preview: false,
        popups: false,
        based_on: None,
        meta: None,
        pads: None,
    }
}
