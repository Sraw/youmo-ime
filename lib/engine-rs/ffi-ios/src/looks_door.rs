//! How a theme has the candidates, the code row and the panels drawn, in points: youmo-scene's `bar_look` and
//! `panel_looks`. Colours 0xAARRGGBB; corners top left, top right, bottom right, bottom left ([panel_looks::corners]).
use crate::panics::calm;
use crate::scene::SceneTheme;
use std::sync::Arc;
use youmo_scene::engine::bar_look::{BarLook, CandidateLook};
use youmo_scene::engine::{bar_sample, panel_looks};
use youmo_scene::theme::Argb;
use youmo_scene::wire;

/// As many as the bar has at a time and more: the expanded page has no labels.
const LABELS: usize = 64;

fn argb(c: Argb) -> u32 {
    c.0 as u32
}

/// `inset`: top, right, bottom, left.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct BarWordLook {
    pub fill: Option<u32>,
    pub color: u32,
    pub label_color: u32,
    pub comment_color: u32,
    pub font: Option<String>,
    pub weight: i32,
    pub radius: Vec<f64>,
    pub inset: Vec<f64>,
}

/// `labels`: a number or a dot before each, none at all for a theme that has none. `padding`: left, right. `panel`: the
/// expanded page's ground, none where the theme leaves it.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct SceneBarLook {
    pub first: BarWordLook,
    pub plain: BarWordLook,
    pub labels: Vec<String>,
    pub padding: Option<Vec<f64>>,
    pub gap: f64,
    pub panel: Option<u32>,
}

fn word(b: &BarLook, c: &CandidateLook) -> BarWordLook {
    let (radius, inset) = (c.radius.as_ref().unwrap_or(&b.radius), c.inset.as_ref().unwrap_or(&b.inset));
    BarWordLook {
        fill: c.fill.map(argb),
        color: argb(c.color),
        label_color: argb(c.label_color),
        comment_color: argb(c.comment_color),
        font: c.font.clone(),
        weight: c.weight.unwrap_or(400),
        radius: panel_looks::corners(radius),
        inset: vec![inset.top, inset.right, inset.bottom, inset.left],
    }
}

/// The candidates in [scenes] (`window_scenes`'), with 首选词加底色 ([block]) or not; none for a theme that does not read.
#[uniffi::export]
pub fn scene_bar_look(theme: Arc<SceneTheme>, scenes: Vec<String>, block: bool) -> Option<SceneBarLook> {
    calm(
        || None,
        || {
            let b = wire::theme_bar_blocked(&theme.0, &scenes.into_iter().collect(), block)?;
            let labels = b.label_style.map_or(0, |_| LABELS);
            Some(SceneBarLook {
                first: word(&b, &b.first),
                plain: word(&b, &b.plain),
                labels: (0..labels).map(|i| bar_sample::label(b.label_style, i)).filter(|l| !l.is_empty()).collect(),
                padding: b.padding.map(|p| vec![p.left, p.right]),
                gap: b.gap_dp,
                panel: b.panel.map(argb),
            })
        },
    )
}

/// The rest a theme writes ([panel_looks::Shell]) of what this keyboard has: none where it writes nothing.
#[derive(uniffi::Record, Clone, Debug, Default, PartialEq)]
pub struct SceneShellLook {
    pub preedit: Option<u32>,
    pub cursor: Option<u32>,
    pub tool_fill: Option<u32>,
    pub tool_on_fill: Option<u32>,
    pub tool_radius: Option<Vec<f64>>,
    pub tool_pressed: Option<u32>,
    pub candidate_pressed: Option<u32>,
    pub divider: Option<u32>,
    pub spaced: bool,
    pub clipboard_fill: Option<u32>,
    pub clipboard_color: Option<u32>,
    pub clipboard_radius: Option<Vec<f64>>,
    pub editing_fill: Option<u32>,
    pub editing_radius: Option<Vec<f64>>,
    pub side_fill: Option<u32>,
    pub side_icon: Option<u32>,
    /// None: a circle.
    pub side_radius: Option<Vec<f64>>,
    pub side_pressed: Option<u32>,
    /// Its pictures drawn in the part's colour, not their own.
    pub tinted_icons: Vec<String>,
}

#[uniffi::export]
pub fn scene_shell_look(theme: Arc<SceneTheme>, scenes: Vec<String>) -> SceneShellLook {
    calm(SceneShellLook::default, || {
        wire::theme_shell(&theme.0, &scenes.into_iter().collect()).map_or_else(SceneShellLook::default, |s| {
            let corners = |r: &Option<_>| r.as_ref().map(panel_looks::corners);
            SceneShellLook {
                preedit: s.preedit.map(argb),
                cursor: s.cursor.map(argb),
                tool_fill: s.tool_fill.map(argb),
                tool_on_fill: s.tool_on_fill.map(argb),
                tool_radius: corners(&s.tool_radius),
                tool_pressed: s.tool_pressed.map(argb),
                candidate_pressed: s.candidate_pressed.map(argb),
                divider: s.divider.map(argb),
                spaced: s.spaced,
                clipboard_fill: Some(argb(s.clipboard_fill)),
                clipboard_color: Some(argb(s.clipboard_color)),
                clipboard_radius: corners(&s.clipboard_radius),
                editing_fill: s.editing_fill.map(argb),
                editing_radius: corners(&s.editing_radius),
                side_fill: s.side_fill.map(argb),
                side_icon: s.side_icon.map(argb),
                side_radius: corners(&s.side_radius),
                side_pressed: s.side_pressed.map(argb),
                tinted_icons: s.tinted_icons,
            }
        })
    })
}

/// A picker's categories, their ground and text, then those of the one shown ([side]: down the symbol panel's side, else in
/// the bar).
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct ScenePickerLook {
    pub fill: Option<u32>,
    pub side: Option<u32>,
    pub text: u32,
    pub shown_side: Option<u32>,
    pub shown_text: u32,
    /// The theme writes some of it.
    pub written: bool,
}

#[uniffi::export]
pub fn scene_picker_look(theme: Arc<SceneTheme>, scenes: Vec<String>, side: bool) -> Option<ScenePickerLook> {
    calm(
        || None,
        || {
            let p = wire::theme_picker(&theme.0, side, &scenes.into_iter().collect())?;
            Some(ScenePickerLook {
                fill: p.fill.map(argb),
                side: p.categories.fill.map(argb),
                text: argb(p.categories.color),
                shown_side: p.selected.fill.map(argb),
                shown_text: argb(p.selected.color),
                written: p.written,
            })
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn theme(more: &str) -> Arc<SceneTheme> {
        let pixel = youmo_scene::built_in::theme("pixel").unwrap().replace("</theme>", &format!("{more}</theme>"));
        SceneTheme::new(pixel, false, HashMap::new(), HashMap::new(), None)
    }

    #[test]
    fn the_first_candidate_is_as_the_others_but_for_its_block_or_what_the_theme_writes() {
        let plain = scene_bar_look(theme(""), vec![], false).unwrap();
        assert_eq!(plain.first, plain.plain, "no accent of its own");
        assert_eq!((plain.first.fill, plain.labels.len(), plain.padding), (None, 0, None));
        let block = scene_bar_look(theme(""), vec![], true).unwrap();
        assert!(block.first.fill.is_some_and(|f| f >> 24 > 0) && block.plain.fill.is_none());
        assert_eq!(block.first.color, plain.first.color);
        let written = r##"<style select="candidate:first" color="#ff0000"/>
            <style select="candidate" fill="@key" radius="50%" inset="4dp" gap="6dp" padding="0 9dp" label-style="number"/>"##;
        let l = scene_bar_look(theme(written), vec![], false).unwrap();
        assert_eq!((l.first.color, l.plain.color), (0xffff0000, plain.plain.color));
        assert_eq!((l.plain.radius.clone(), l.plain.inset.clone()), (vec![panel_looks::HALF_DP; 4], vec![4.0; 4]));
        assert_eq!((l.labels[1].as_str(), l.gap, l.padding), ("2", 6.0, Some(vec![9.0, 9.0])));
    }

    #[test]
    fn the_shells_look_is_what_the_theme_writes_in_the_scenes_on() {
        let none = scene_shell_look(theme(""), vec![]);
        let named = SceneShellLook {
            clipboard_fill: none.clipboard_fill,
            clipboard_color: none.clipboard_color,
            ..SceneShellLook::default()
        };
        assert_eq!(none, named, "pixel writes none of it");
        let t = theme(r##"<style select="@landscape preedit" cursor-color="#ff0000"/>"##);
        assert_eq!(scene_shell_look(t.clone(), vec![]).cursor, None);
        assert_eq!(scene_shell_look(t, vec!["landscape".into()]).cursor, Some(0xffff0000));
    }
}
