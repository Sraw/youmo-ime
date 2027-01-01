# Conventions

## Product rules (decided; do not reopen without the owner)

- **Offline, always.** No network permission, no cloud features, no analytics or crash upload. One
  app; the dictionaries and models are signed packs, the text pack and an optional voice pack (basic or enhanced). No on-phone LLM layer beyond the two sentence models.
- **Accuracy over size.** A 1–2 GB app is acceptable; spend size on accuracy, not on slimming.
- **The user's words come first.** What the user typed, added or blocked outranks the dictionary:
  a word they keep picking must not stay below one they never picked; a word they typed is theirs
  (a coarse word they typed is neither lowered nor hidden): respect their choice.
- **One general rule over many special cases.** Fix the class of problem, not the example. Edge-case
  branches pile up and are hard to maintain (the owner's words). If a fix needs a special case,
  look for the rule it is an instance of; if there is none, say so rather than adding the branch.
- **One concept, one setting.** Derive related behaviour from one setting instead of adding another.
- **Few settings, good defaults.** Settings are grouped by what a user wants to adjust; each input
  method has its own page; fcitx's internals are not shown.
- **Never upstream.** The fork does not go back to fcitx5-android: no upstream PRs, no
  compatibility shims for it. Change whatever should change; prefer the proper fix over a shim.
- **Licences.** Nothing research-only or non-commercial ships, and nothing that ships is trained on
  it (LCCC only measures, and helps choose parameters such as the model's mix weight). Check a
  dataset's README/data card as well as its LICENSE, and a model's training data. Two exceptions,
  disclosed: the voice packs' polish tagger is trained from non-commercial data, so a
  voice pack is licensed for non-commercial use only, and the text pack has 魔然's 辅助码 table, CC BY-NC-SA, left out of
  iPhone's (data-and-build.md "Licences of what ships", "The engine's data").
- **Privacy.** Nothing is read from or learned in sensitive fields (the board crate's `policy.rs`; the address bar
  reads around the cursor to suggest and keeps nothing, app.md "Permissions and privacy"); a backup is a
  plain zip, so what an app marks sensitive stays out of it.

## Code

- **Where:** decisions in `lib/engine-rs` with values passed in, so that the three platforms decide alike; `lib/ime-core`
  has the values and what only Android decides; each platform's app reads state and applies results (see [architecture.md](architecture.md#where-logic-goes)).
- **All three platforms at once.** A new setting, command, button or keyboard is made on Android, HarmonyOS and iPhone in the
  same change. An exception is what a platform cannot do, or a gap with a number that is to be filled; it is a line of
  `lib/engine-rs/platforms/platforms.tsv` with the reason or that number (its head says how); `cargo test -p youmo-platforms` fails without it, and again once the line is out of date. What the
  app's pages alone read counts as unread: the keyboard has to. A page
  offers only what the keyboard asks the same shared rule about (`im_keyboards::choices`, `usable`; `layout_page::Here`),
  never a list of its own, and a harness test picks each choice and looks at what is drawn (`drawnOf` in HarmonyOS's
  `harness/Offered.ets`, `drawn(_:pick:)` in iOS's `HarnessCase`). A new UAT case has a test on all three, or a line in
  `uat/platforms.tsv`: `uat.py counts` fails when more go unasserted than `UNSHOWN`.
- **Rust** as `cargo fmt` and clippy have it; **Kotlin**, matching the surrounding code: idiomatic, small functions, `val` over `var`, sealed
  classes for states and actions, data classes for values. No new DI framework, no `AppPrefs` in
  ime-core, no `runBlocking` on the main thread.
- **Allocation-free hot paths.** The decode path runs on every key: primitive collections
  (the engine's `user::counts::Counts`), reused buffers, no boxing; measure before and after.
- **Models** are int8, mapped from their resource-pack file where they lie (never read into the heap), and made and
  run by one onnxruntime version: see [data-and-build.md](data-and-build.md#models-int8-mapped-in-place-one-onnxruntime).
- **Untrusted files** (imports, models, backups) are bounds-checked before allocating and fail with a
  message saying what did not fit.
- **File header** on new source files:
  ```kotlin
  /*
   * SPDX-License-Identifier: LGPL-2.1-or-later
   * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
   */
  ```
- **detekt**: new code adds nothing to `config/detekt/baseline-*.xml`. Do not regenerate a baseline
  to silence a new finding; fix it, or suppress it at the site with the reason.

## Comments and KDoc

- **Why only**, never what: the bug that bit, the Android quirk, the hidden coupling. One sentence, two at most.
- No history, dates, review or design-page numbers, nor what the code or the name already says: git and `dev/` keep the
  stories, these pages the design and its measurements.
- A comment the change makes wrong is corrected in the same change.
- Plain English, short words, an example from the domain (`xiaoxue` 小学 / 小雪) where it helps.
- No commented-out code, no TODOs left as placeholders.

## Strings

User-facing text says what the user gets, in their words, not how it works ("错拼和按偏的键", not
"enable typo model"). Chinese is the first language: write `values-zh-rCN` with care, then
`values-zh-rTW` and English `values`. Keep the three in step: there are no others. HarmonyOS and iPhone have 简体中文
alone, written in their code (app.md "Strings and languages").

## Commits

- Subject: `Area: what changed, as a user or reader would put it`. Examples from the history:
  `Nine keys: a key pressed again soon is read as keys and as its letter`,
  `Coarse words: past the first page, and the user's once typed`,
  `Permissions: no notifications, only those listed may merge in`.
- Body: what was wrong (with the case that showed it), what it does now, and the numbers if it was
  measured; wrapped at ~72 columns. Code identifiers as they are.
- One concern per commit; review fixes may be their own commit (`Review fixes: …`).
- Commit email `15711730+Sraw@users.noreply.github.com`. Agent-made commits end with the agent's
  `Co-Authored-By:` (and session) trailer.
- Branch: a version's work is on `dev/<x.y.z>`, each feature on `feat/<xyz>-<name>`, merged into it once reviewed and deleted
  after. `main` is what is released: the dev branch goes there with the release, and a push there publishes the web makers.

## Review

A change is reviewed by someone (or an agent) other than its author before it is pushed: small,
contained changes (one module, tens of lines, no concurrency, persistence format, security or
permissions) by a verifier; larger or risky ones by a thorough code review. Pure docs and config
values need no reviewer, but are checked by whoever writes them. Findings are fixed or answered
with a reason, not ignored.

## Docs

- `README.md`, for users: kept short: what the app is, what sets it apart, where to get it (bilingual).
  `CREDITS.md`: the sources and licences of data, models and code (bilingual). `docs/accuracy.md`: the measured accuracy. `BUILDING.md`: building, the data releases, signing, where code is.
- `docs/`: the user's manual, in Chinese: every feature and every setting. A change to behaviour or
  a setting updates it in the same commit. `docs/kb/settings.tsv` and `toolbar.tsv` are generated (app.md "Adding a setting").
- `specs/`: this, for whoever changes the code. Keep it true as you change the code.
- `CLAUDE.md`: the one-page summary for agents; it links here.
- `PRIVACY.md`: what the app reads, keeps and asks for; changes with any permission or data change.
- `lexicon/README.md`: how words are curated.
- `dev/` is a local workbench (plans, experiments, device scripts), not committed.
