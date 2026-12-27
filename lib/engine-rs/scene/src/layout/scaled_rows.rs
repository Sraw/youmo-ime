//! Kotlin `ScaledRows`: LayoutCheck's `split-scaled` warning, a `split="halves"` row that, split, has other than 9 or 10
//! keys to halve in one of the scenes it is checked in. The engine scales such a row instead of halving it (a scene's
//! warning only), so the user, who meant halves, is told: its line, the keys it has there and that scene's name, once a row.
use super::check::{Finding, Scene};
use super::model::*;
use crate::engine::{expand, place};
use crate::kt::OMap;

pub fn find(layout: &Layout, fragments: &OMap<String, Fragment>, scenes: &[Scene]) -> Vec<Finding> {
    if layout.on_split != OnSplit::Split {
        return Vec::new();
    }
    let mut out: OMap<i32, Finding> = Vec::new();
    // every scene split: its when= as a split board has it; a part at a time, a fragment's row (its line the fragment's)
    // told at the <include> that brings it
    let alone = Layout { parts: Vec::new(), ..layout.clone() };
    let parts: Vec<(i32, Layout)> = layout
        .parts
        .iter()
        .map(|p| (p.line(), alone.with(layout.defaults.clone(), vec![p.clone()], layout.popups)))
        .collect();
    let asks = expand::Asks::new(layout, fragments);
    let mut seen: Vec<Vec<bool>> = Vec::new();
    for scene in scenes {
        let mut env = scene.env.clone();
        env.split = true;
        let asked = asks.of(&env);
        if seen.contains(&asked) {
            continue;
        }
        seen.push(asked);
        for (line, one) in &parts {
            let line = *line;
            let Some(rows) = expand::rows(one, fragments, &env, None).or_null() else { continue };
            for row in &rows {
                let Some(n) = place::unhalved(row) else { continue };
                if !out.iter().any(|(l, _)| *l == line) {
                    out.push((line, Finding::new(line, "split-scaled", vec![n.to_string(), scene.name.clone()])));
                }
            }
        }
    }
    out.into_iter().map(|(_, f)| f).collect()
}
