//! Kotlin `BarSample`: a few sample candidates drawn as a bar, for theme previews and the bar snapshots.
use super::bar_look::{BarLook, Base, LabelStyle};
use super::faces;
use super::measure::TextMeasurer;
use crate::scene::{KeyNode, KeyState, Op, Scene, States, TextOp};
use crate::shape::{Point, Rect, Shape, kmax};

pub struct Sample {
    pub words: &'static str,
    pub comment: &'static str,
}

pub const SAMPLES: [Sample; 5] = [
    Sample { words: "幽默", comment: "" },
    Sample { words: "输入法", comment: "" },
    Sample { words: "有", comment: "" },
    Sample { words: "油墨", comment: "yóu mò" },
    Sample { words: "又", comment: "" },
];

pub struct Metrics {
    pub width: f64,
    pub height: f64,
    pub density: f64,
    pub text_size: f64,
    pub padding_dp: f64,
    pub min_width_dp: f64,
    pub divider_dp: f64,
    pub divider_inset_dp: f64,
}

pub const DOT: &str = "•";
const REGULAR: i32 = 400;

pub fn label(style: Option<LabelStyle>, index: usize) -> String {
    match style {
        Some(LabelStyle::Number) => (index + 1).to_string(),
        Some(LabelStyle::Dot) => DOT.into(),
        _ => String::new(),
    }
}

pub fn scene(
    look: &BarLook,
    m: &Metrics,
    measurer: &dyn TextMeasurer,
    samples: &[Sample],
    font: Option<&str>,
    weight: Option<i32>,
) -> Scene {
    let font = font.unwrap_or("system");
    let weight = weight.unwrap_or(REGULAR);
    let px = |dp: f64| ((dp * m.density) as i32) as f64;
    let mut base = Vec::new();
    let whole = Shape::rect(Rect::new(0.0, 0.0, m.width, m.height));
    match &look.base {
        Some(Base::Solid(c)) => base.push(Op::Fill { shape: whole, color: *c, less: None }),
        Some(Base::Picture { blur_dp, brightness, over, .. }) => {
            base.push(Op::Picture { shape: whole, blur_dp: Some(*blur_dp), brightness: Some(*brightness), over: *over })
        }
        None => {}
    }
    let pad_left = px(look.padding.map_or(m.padding_dp, |p| p.left));
    let pad_right = px(look.padding.map_or(m.padding_dp, |p| p.right));
    let divider = kmax(1.0, px(m.divider_dp));
    let room = px(look.gap_dp) + divider;
    let mut keys = Vec::new();
    let mut x = 0.0;
    for (i, s) in samples.iter().enumerate() {
        let item = look.candidate(i == 0, false);
        let f = item.font.as_deref().unwrap_or(font);
        let w = item.weight.unwrap_or(weight);
        let label = label(look.label_style, i);
        let mut runs: Vec<(String, _, Option<&str>)> = Vec::new();
        if !label.is_empty() {
            runs.push((format!("{label} "), item.label_color, Some("label")));
        }
        runs.push((s.words.to_string(), item.color, None));
        if !s.comment.is_empty() {
            runs.push((format!(" {}", s.comment), item.comment_color, Some("comment")));
        }
        let text: String = runs.iter().map(|r| r.0.as_str()).collect();
        let metrics = measurer.measure(&text, f, w, m.text_size);
        let text_width = metrics.advance.ceil();
        let width = kmax(text_width + pad_left + pad_right, px(m.min_width_dp));
        let cell = Rect::new(x, 0.0, x + width, m.height);
        let inset = item.inset.unwrap_or(look.inset);
        let inner = cell.inset(px(inset.left), px(inset.top), px(inset.right), px(inset.bottom));
        let face = Shape::Rect(inner, faces::radii(item.radius.as_ref().unwrap_or(&look.radius), &inner, m.density));
        let mut ops = Vec::new();
        if let Some(fill) = item.fill {
            ops.push(Op::Fill { shape: face.clone(), color: fill, less: None });
        }
        let mut pen = cell.left + pad_left + (width - pad_left - pad_right - text_width) / 2.0;
        let baseline = (m.height - (metrics.bottom - metrics.top)) / 2.0 - metrics.top;
        for (t, color, part) in &runs {
            ops.push(Op::Text(TextOp {
                text: t.clone(),
                x: pen,
                baseline,
                font: f.to_string(),
                weight: w,
                size: m.text_size,
                color: *color,
                scale_x: 1.0,
                rotation: 0.0,
                letter_spacing: 0.0,
                stroke: None,
                shadow: None,
                part: part.map(str::to_string),
            }));
            pen += measurer.measure(t, f, w, m.text_size).advance;
        }
        let mut pressed_ops = ops.clone();
        pressed_ops.push(Op::Fill { shape: face.clone(), color: item.pressed, less: None });
        let mut faces_map = std::collections::BTreeMap::new();
        faces_map.insert(States::new(), ops);
        faces_map.insert([KeyState::Pressed].into_iter().collect::<States>(), pressed_ops);
        keys.push(KeyNode {
            faces: faces_map,
            anchor: Point { x: (cell.left + cell.right) / 2.0, y: m.height / 2.0 },
            ..super::popups::node(
                &format!("candidate/{i}"),
                "candidate",
                face,
                cell,
                States::new(),
                Vec::new(),
                s.words,
            )
        });
        x = cell.right;
        let at = x + (((room - divider) / 2.0) as i32) as f64;
        if let Some(d) = look.divider {
            base.push(Op::Fill {
                shape: Shape::rect(Rect::new(
                    at,
                    px(m.divider_inset_dp),
                    at + divider,
                    m.height - px(m.divider_inset_dp),
                )),
                color: d,
                less: None,
            });
        }
        x += room;
    }
    let mut scene = Scene::new(m.width, m.height, base, keys, Vec::new());
    scene.preview = false;
    scene.popups = false;
    scene
}
