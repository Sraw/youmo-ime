// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What 笔画 recalls of text typed a character at a time, and what that costs the lexicon's words (`stroke-recall`).

use crate::args::Options;
use crate::metrics::percent;
use crate::strokes::{dictionary_words, on_screen};
use crate::typist::{As, Files, Keyboard, World, characters, columns, scripts};
use crate::{Result, ensure};
use std::collections::BTreeSet;
use youmo_engine::data::NO_WORD;
use youmo_engine::runtime::im;
use youmo_engine::runtime::settings::ModelLevel;
use youmo_engine::session::table_run::is_han_script;
use youmo_engine::stroke::StrokeKeys;
use youmo_engine::text::{Text, lossy, u16s};

/// Candidates looked through for a word.
const LOOKED: i32 = 50;
/// Strokes of each character of a word typed by 分词, at most.
const WORD_STROKES: usize = 3;
/// The places counted: the first, the first 5 (a page of a hardware keyboard's least), 7 (the default page), 10.
const WITHIN: [usize; 4] = [1, 5, 7, 10];

fn order(w: &World, c: char) -> Option<Text> {
    let order = w.strokes?.orders_of(c as i32).into_iter().next()?;
    Some(order.into_iter().map(on_screen).collect())
}

// each Han character by all its strokes, the rest put in by other keys
fn typed_apart(w: &World, k: &mut Keyboard, line: &str) {
    k.context(true);
    for c in line.chars() {
        let text = u16s(c.encode_utf8(&mut [0; 4]));
        match order(w, c).filter(|_| is_han_script(c as u32)) {
            None => k.other(&lossy(&text)),
            Some(strokes) => {
                k.code(&strokes);
                match k.at(&text, LOOKED) {
                    Some(at) => drop(k.pick(at)),
                    None => k.other(&lossy(&text)),
                }
            }
        }
    }
    k.context(true);
}

// [word]'s place by the first [n] strokes of each character, typed after [before]
fn place(w: &World, k: &mut Keyboard, word: &str, before: &str, n: usize) -> Option<usize> {
    let keys: Vec<Text> =
        word.chars().map(|c| Some(order(w, c)?.into_iter().take(n).collect())).collect::<Option<_>>()?;
    k.context(true);
    k.other(before);
    k.code(&keys.join(&StrokeKeys::SPLIT));
    k.at(&u16s(word), LOOKED).map(|at| at as usize)
}

/// `stroke-recall <data dir> <text.txt or set.tsv>...`: of each text the first two thirds typed a character at a time,
/// then words of the lexicon in the rest by 分词, beside the same with nothing typed before, and where each word
/// recalled is itself.
pub fn command(operands: &[String], o: &Options) -> Result<i32> {
    let limit = o.count("limit", 400)?;
    let files = Files::read(&operands[0], &[ModelLevel::Low])?;
    let world = World::new(&files)?.with_strokes()?;
    let keyboard = || world.keyboard(im::STROKE, im::STROKE, &As { level: ModelLevel::Low, as_typed: false });
    let heads = WITHIN.map(|n| if n == 1 { "first".into() } else { format!("in {n}") });
    let head = ["text", "strokes", "words", "n"].map(String::from);
    let mut rows = vec![head.into_iter().chain(heads).collect::<Vec<_>>()];
    for script in scripts(&operands[1..])? {
        let (typed, rest) = script.lines.split_at(script.lines.len() * 2 / 3);
        ensure!(!typed.is_empty() && !rest.is_empty(), "{}: too few lines", script.name);
        let (mut without, mut with) = (keyboard(), keyboard());
        typed.iter().for_each(|line| typed_apart(&world, &mut with, line));
        let recalled: BTreeSet<Text> = with.recalled();
        let mut asked: Vec<(String, String)> = Vec::new();
        for line in &rest[..rest.len().min(limit)] {
            let text: Vec<char> = line.chars().collect();
            let known = |w: &[char]| world.index.find(&u16s(&w.iter().collect::<String>())) != NO_WORD;
            for (from, to) in dictionary_words(&text, known) {
                asked.push((text[from..to].iter().collect(), text[..from].iter().collect()));
            }
        }
        let again =
            rest.iter().take(limit).map(|l| recalled.iter().filter(|w| l.contains(&lossy(w))).count()).sum::<usize>();
        println!(
            "{}: {} characters typed, {} words recalled, {again} times in the {} lines after",
            script.name,
            typed.iter().map(|l| characters(&u16s(l)).len()).sum::<usize>(),
            recalled.len(),
            rest.len().min(limit)
        );
        for n in 1..=WORD_STROKES {
            let mut row = |what: &str, k: &mut Keyboard, words: &[(String, String)]| {
                let places: Vec<_> = words.iter().map(|(w, before)| place(&world, k, w, before, n)).collect();
                let within = WITHIN.map(|m| {
                    percent(places.iter().filter(|p| p.is_some_and(|p| p < m)).count(), places.len().max(1), 1)
                });
                let head = [script.name.clone(), n.to_string(), what.into(), places.len().to_string()];
                rows.push(head.into_iter().chain(within).collect());
            };
            row("lexicon, nothing typed before", &mut without, &asked);
            row("lexicon", &mut with, &asked);
            let own: Vec<_> = recalled.iter().map(|w| (lossy(w), String::new())).collect();
            row("recalled", &mut with, &own);
        }
    }
    print!("{}", columns(&rows));
    Ok(0)
}
