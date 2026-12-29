// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use crate::engine::{Family, TIERS, corrections, family, fuzzy_pairs, keys_of};
use crate::sets::HALVES;
use crate::touch::{Hand, Taps, TouchSim};
use crate::typed::{SHUANGPIN, SHUANGPIN_KEYS};
use crate::{Fail, Result, usage};
use std::collections::HashMap;
use std::str::FromStr;
use youmo_engine::pinyin::NineKeyLetters;

/// Options that take no value.
const FLAGS: [&str; 7] = ["user", "gate", "stale", "first-char", "typed", "split", "learned"];

/// The `--name value` options given.
#[derive(Default)]
pub struct Options(HashMap<String, String>);

impl Options {
    pub fn get(&self, name: &str) -> Option<&str> {
        self.0.get(name).map(String::as_str)
    }

    pub fn has(&self, name: &str) -> bool {
        self.0.contains_key(name)
    }

    /// [name]'s value, a [T] that is [right]; None if not given.
    pub fn of<T: FromStr>(&self, name: &str, right: impl Fn(&T) -> bool) -> Result<Option<T>> {
        let Some(text) = self.get(name) else { return Ok(None) };
        match text.parse().ok().filter(|v| right(v)) {
            Some(v) => Ok(Some(v)),
            None => usage(format!("--{name}: not {text}")),
        }
    }

    pub fn float(&self, name: &str, default: f32) -> Result<f32> {
        Ok(self.of(name, |v: &f32| v.is_finite())?.unwrap_or(default))
    }

    /// Finite and not negative.
    pub fn weight(&self, name: &str, default: f32) -> Result<f32> {
        Ok(self.of(name, |v: &f32| v.is_finite() && *v >= 0.0)?.unwrap_or(default))
    }

    pub fn count(&self, name: &str, default: usize) -> Result<usize> {
        Ok(self.of(name, |v: &usize| *v > 0)?.unwrap_or(default))
    }

    /// [name]'s values, commas between, each [right]; [default]'s where not given.
    pub fn list<T: FromStr>(&self, name: &str, default: &str, right: impl Fn(&T) -> bool) -> Result<Vec<T>> {
        let text = self.get(name).unwrap_or(default);
        let each = text.split(',').map(|v| v.parse().ok().filter(|v| right(v)));
        match each.collect() {
            Some(all) => Ok(all),
            None => usage(format!("--{name}: not {text}")),
        }
    }

    /// How often something happens: 0, never, where not given.
    pub fn share(&self, name: &str) -> Result<f64> {
        Ok(self.of(name, |v| (0.0..=1.0).contains(v))?.unwrap_or(0.0))
    }

    pub fn threads(&self) -> Result<usize> {
        self.count("threads", std::thread::available_parallelism().map_or(1, usize::from))
    }

    /// One of [names].
    pub fn one_of(&self, name: &str, names: &[&str]) -> Result<Option<&str>> {
        match self.get(name) {
            Some(v) if !names.contains(&v) => usage(format!("--{name}: {}, not {v}", names.join(", "))),
            v => Ok(v),
        }
    }

    pub fn on(&self, name: &str, default: bool) -> Result<bool> {
        Ok(self.one_of(name, &["on", "off"])?.map_or(default, |v| v == "on"))
    }

    /// What several commands take alike, checked before any data is read.
    fn check(&self) -> Result<()> {
        let scheme = self.get("scheme");
        let Some(family) = family(scheme) else { return usage(format!("no scheme {}", scheme.unwrap_or_default())) };
        let needs = |name: &str, right: bool| {
            if self.has(name) && !right {
                usage(format!("--{name} not on {}", scheme.unwrap_or("the full keyboard")))
            } else {
                Ok(())
            }
        };
        self.one_of("half", &HALVES)?;
        self.one_of("tier", &TIERS)?;
        if self.get("tier").is_some_and(|t| t != TIERS[0]) && !self.has("models") {
            return usage("--tier medium or high with --models".into());
        }
        if self.get("fuzzy").is_some_and(|f| fuzzy_pairs(f).is_none()) {
            return usage(format!("no fuzzy pair: {}", self.get("fuzzy").unwrap_or_default()));
        }
        if self.has("fuzzy-cost") {
            self.of("fuzzy-cost", |v: &f32| v.is_finite() && *v <= 0.0)?;
            if !self.has("fuzzy") {
                return usage("--fuzzy-cost with --fuzzy".into());
            }
        }
        self.on("neighbours", false)?;
        if self.get("corrections").is_some_and(|c| corrections(c).is_none()) {
            return usage(format!("no correction: {}", self.get("corrections").unwrap_or_default()));
        }
        self.on("typos", true)?;
        needs("typos", matches!(family, Family::Pinyin | Family::NoLatin | Family::Shuangpin))?;
        // 中英混输 on keys and in 双拼; full pinyin's full keyboard's off is the scheme no-latin
        self.on("latin", true)?;
        needs("latin", matches!(family, Family::Shuangpin | Family::Grouped | Family::Keys))?;
        if self.get("sp-abbrev") != Some("off") {
            self.of("sp-abbrev", |v: &f32| v.is_finite() && *v <= 0.0)?;
        }
        needs("sp-abbrev", matches!(family, Family::Shuangpin | Family::Grouped))?;
        if let Some(taps) = self.get("taps") {
            Taps::parse(taps).or_else(|e| usage(e.0))?;
            needs("taps", keys_of(scheme).is_some_and(|k| k == NineKeyLetters::g14() || k == NineKeyLetters::g18()))?;
            if self.has("touch") {
                return usage("--touch or --taps, not both".into());
            }
        }
        if let Some(touch) = self.get("touch") {
            TouchSim::parse(touch).or_else(|e| usage(e.0))?;
        }
        if let Some(hand) = self.get("hand") {
            Hand::parse(hand).or_else(|e| usage(e.0))?;
        }
        if self.has("stale") && !self.has("merged") {
            return usage("--stale with --merged".into());
        }
        Ok(())
    }
}

/// A command: what follows its [name] in the usage, how many operands it takes, its [options], and its exit code.
pub struct Command {
    pub name: &'static str,
    pub usage: &'static str,
    pub operands: (usize, usize),
    pub options: &'static str,
    pub run: fn(&[String], &Options) -> Result<i32>,
}

/// The command of [commands] that [args] are, run.
pub fn run(commands: &[Command], args: &[String]) -> Result<i32> {
    let mut positional = Vec::new();
    let mut options = Options::default();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let Some(name) = arg.strip_prefix("--") else {
            positional.push(arg.clone());
            continue;
        };
        let value = if FLAGS.contains(&name) { Some(String::new()) } else { args.next().cloned() };
        // the next option is no value
        let Some(value) = value.filter(|v| !v.starts_with("--")) else { return usage(format!("--{name}: no value")) };
        if options.0.insert(name.into(), value).is_some() {
            return usage(format!("--{name} given twice"));
        }
    }
    let name = positional.first().cloned().unwrap_or_default();
    let Some(command) = commands.iter().find(|c| c.name == name) else { return Err(Fail(help(commands), 2)) };
    let operands = &positional[1..];
    let wrong = || usage(format!("usage: {} {}", command.name, command.usage));
    if !(command.operands.0..=command.operands.1).contains(&operands.len()) {
        return wrong();
    }
    if let Some(unknown) = options.0.keys().find(|o| !command.options.split(' ').any(|c| c == *o)) {
        eprintln!("no option --{unknown}");
        return wrong();
    }
    options.check()?;
    (command.run)(operands, &options)
}

fn help(commands: &[Command]) -> String {
    let each: Vec<String> = commands.iter().map(|c| format!("{} {}", c.name, c.usage)).collect();
    let schemes: Vec<&str> = SHUANGPIN.iter().map(|s| s.0).collect();
    let pairs: Vec<String> = youmo_engine::pinyin::Fuzzy::ALL.iter().map(|f| f.name().to_lowercase()).collect();
    format!(
        "usage: {}\nschemes: {} (each -{}) {} {} {}\npairs: {}\nhalves: {}\npresets: {}",
        each.join("\n       "),
        schemes.join(" "),
        SHUANGPIN_KEYS.join(", -"),
        crate::typed::T9_SCHEMES.join(" "),
        crate::typed::ZHUYIN_SCHEMES.join(" "),
        crate::engine::NO_LATIN,
        pairs.join(" "),
        HALVES.join(" "),
        crate::table::PRESETS.map(|p| p.0).join(" "),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_option_is_no_value_of_the_one_before() {
        let args = ["x", "--misses", "--threads", "4"].map(String::from);
        let Err(Fail(told, _)) = run(&[], &args) else { panic!("run") };
        assert!(told.contains("--misses: no value"), "{told}");
    }
}
