// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The input method host in Rust: ime-core's `host/` (fcitx's host as the app ported it to Kotlin), part by part,
//! each item named after the Kotlin one it ports, held to the Kotlin host's answers and golden files
//! (specs/rust-engine.md).
//!
//! Config files' text ([`ini`], [`engine_options`], [`profile`], [`module_configs`]); writing them to disk stays the
//! platform's. Keys ([`key`]).
//!
//! Text is UTF-16 ([`youmo_engine::text::Text`]) as the Kotlin host's strings are, so offsets and lone surrogates read
//! as they do there.
//!
//! The Chinese addons are here: punctuation ([`punctuation`]), full width ([`full_width`]), simplified to
//! traditional ([`chttrans`], [`chinese_converter`]) and the status area they sit in ([`status_area`]). They know
//! no input context type nor key pipeline: a context is any key `C` the caller keeps per context, keys come in as
//! their sym and states, and what the Kotlin modules call back is pushed, in order, as [`ModuleEvent`]s.
//!
//! Temporary modes' data: Unicode names and search ([`charselect`]), quick phrase tables ([`quickphrase_table`]), the user's
//! quick phrases and their files ([`quickphrase_book`]), what a key types into quick input ([`quickphrase_keys`]).
//!
//! The input context ([`input_context`]), its panel ([`panel`]) and the contexts with their switching
//! ([`input_contexts`]). Temporary modes ([`temp_mode`]): quick input
//! ([`quickphrase`]) and Unicode ([`unicode_input`]); each keeps its state in the context and answers with
//! [`temp_mode::TempEvent`]s, in the order the Kotlin modes call their host.
//!
//! fcitx's key phases and the event's panel batching ([`key_pipeline`]); the router to the engine ([`key_router`]);
//! the modules as the host plugs them in ([`chinese_modules`]) and what the host tells the platform ([`host_events`]).

pub mod charselect;
pub mod chinese_converter;
pub mod chinese_modules;
pub mod chttrans;
pub mod engine_options;
pub mod formatted_text;
pub mod full_width;
pub mod handwriting_retire;
pub mod host_core;
pub mod host_dump;
pub mod host_events;
pub mod im_group;
pub mod ini;
pub mod input_context;
pub mod input_contexts;
pub mod key;
pub mod key_pipeline;
pub mod key_router;
pub mod module_configs;
pub mod panel;
pub mod profile;
pub mod punctuation;
pub mod quickphrase;
pub mod quickphrase_book;
pub mod quickphrase_keys;
pub mod quickphrase_store;
pub mod quickphrase_table;
pub mod status_area;
pub mod temp_mode;
pub mod unicode_input;

pub use formatted_text::FormattedText;
pub use punctuation::PunctuationConfig;
pub use status_area::Tip;

/// What the Kotlin modules call back (`HostServices`, their `save` and `tip` arguments), in the order they call it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModuleEvent<C> {
    /// `StatusArea.onChanged` (`HostServices.updateStatusArea`).
    StatusChanged(C),
    Tip(Tip),
    /// `Punctuation`'s `save`.
    SavePunctuation(PunctuationConfig),
    /// `Punctuation`'s `asTyped`: the marks typed as the key's own character, in `.,` order.
    AsTyped(C, Vec<String>),
    /// `Chttrans`'s `save`: the input methods converted, in the order they were turned on.
    SaveChttrans(Vec<String>),
    /// `Chttrans`'s `panelChanged`.
    PanelChanged(C),
}
