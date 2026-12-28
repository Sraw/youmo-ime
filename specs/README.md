# specs/: how this project is built, for whoever changes it

These pages are for an agent (or a person) about to change the code. They say where things are,
how they fit together, the rules the code follows and why, and the traps that have bitten before.
`CLAUDE.md` at the root is the one-page summary; this is the long form. What the app does for a
user, and every setting, is in [`docs/`](../docs/README.md).

| Page | Read it before |
|---|---|
| [architecture.md](architecture.md) | any change: the modules, the processes and threads, a key's way from the screen to the editor |
| [engine.md](engine.md) | touching `lib/engine-rs/core`: pinyin, tables, English, learning, ranking, the data files |
| [app.md](app.md) | touching `app`: its packages, settings, persistence and backups, permissions; the entry to the next four |
| [keyboard.md](keyboard.md) | touching the service or the keyboard's view: notices, motion, size and shape, the bar, floating, a hardware keyboard, the code row |
| [keys.md](keys.md) | touching a key, a gesture or a command, the drawing, a layout, which keyboard is shown |
| [themes.md](themes.md) | touching theme files, packs, what a theme draws, skins of other input methods |
| [voice.md](voice.md) | touching voice input, either voice pack |
| [data-and-build.md](data-and-build.md) | touching `build-logic`, a data release, `lexicon/`, native code, versions, CI |
| [testing.md](testing.md) | finishing any change: which tests, the evaluation, trying it on a device |
| [conventions.md](conventions.md) | writing code, comments, commits; adding a setting; product rules that are decided |
| [rust-engine.md](rust-engine.md) | touching `lib/engine-rs` or a binding: the crates, the boundary with each platform, threads and panics, the golden files |
| [host.md](host.md) | touching `lib/engine-rs/host` or `KotlinHost`, the fcitx host in Rust: the key pipeline and its phases, which input method a field is on |
| [pitfalls.md](pitfalls.md) | debugging something odd; before building an APK to ship or test |

## The project in five lines

- 幽默输入法 (Youmo IME), `io.github.sraw.youmo`: an offline Chinese input method for Android,
  HarmonyOS and iOS, branched from fcitx5-android and never merged back. Upstream compatibility is not a constraint.
- One engine in Rust (`lib/engine-rs`) under all three: fcitx5's input method framework, ported (`host`, settings still in
  fcitx's INI files), the input methods themselves (pinyin, 九键, 双拼, the code tables, 笔画, handwriting
  over their keys, English: `core`), the keyboard's own rules (`board`), the drawing (`scene`) and voice. No native fcitx is left.
- Ranking: an n-gram decoder over a word lattice, two small sentence models (4M, 25M) reranking its
  best sentences, and what the user typed. All on the phone; the app has no network permission.
- One APK; the dictionaries and models are two resource packs the user imports: the text pack, and
  the optional voice pack (offline voice input: X-ASR on sherpa-onnx, or the enhanced one, Fun-ASR-Nano) ([data-and-build.md](data-and-build.md#resource-packs)).
  Android's is released for arm64-v8a. iOS's files (`ios/`) are in [architecture.md](architecture.md#the-iphones-files), HarmonyOS's in [harmony/README.md](../harmony/README.md).
- Data (language model, new words, English, sentence models) is built outside the app and pinned
  by SHA-256 to this repository's GitHub releases; the build fetches and compiles it.

## Keeping these pages true

They describe the code as it is. A change that makes a sentence here wrong changes the sentence in
the same commit, as it would a comment. Prefer naming a class (`PinyinSession`) over a line number,
and a rule's reason over the rule alone.
