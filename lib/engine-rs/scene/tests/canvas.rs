//! A lone key cell, as the settings draw one.
use std::rc::Rc;
use youmo_scene::canvas;
use youmo_scene::engine::env::Env;
use youmo_scene::engine::measure::{FixedMeasurer, Material};
use youmo_scene::engine::scene_builder::SceneBuilder;
use youmo_scene::layout::model::{KeyAttrs, Text};

#[test]
fn a_cells_layout_draws_its_one_key() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../keyboard-scene/src/commonTest/data/material-light.xml");
    let theme = youmo_scene::theme::reader::theme_plain(&std::fs::read_to_string(dir).unwrap());
    let env = Env::new(160.0, 160.0, 2.625);
    let b = SceneBuilder::new(Rc::new(theme.or_null().expect("reads")), &env, &FixedMeasurer, &Material, None);
    let attrs = KeyAttrs { label: Some(Text::Literal("a".into())), ..Default::default() };
    let scene = b.build(&canvas::cell_layout(attrs), &Vec::new()).or_null().expect("a cell's scene");
    assert_eq!(vec![canvas::KEY], scene.keys.iter().map(|k| k.id.as_str()).collect::<Vec<_>>());
}
