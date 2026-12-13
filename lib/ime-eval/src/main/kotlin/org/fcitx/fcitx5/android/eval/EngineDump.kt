/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.glide.Glide
import org.fcitx.fcitx5.android.engine.glide.GlideLayout
import org.fcitx.fcitx5.android.engine.learn.Simplifier
import org.fcitx.fcitx5.android.engine.learn.control.BackupResult
import org.fcitx.fcitx5.android.engine.learn.control.LearningOp
import org.fcitx.fcitx5.android.engine.learn.control.LearningResult
import org.fcitx.fcitx5.android.engine.learn.control.ListedItem
import org.fcitx.fcitx5.android.engine.learn.control.Why
import org.fcitx.fcitx5.android.engine.pinyin.Fuzzy
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.platform.Blobs
import org.fcitx.fcitx5.android.engine.platform.Clock
import org.fcitx.fcitx5.android.engine.reading.ReadingStyle
import org.fcitx.fcitx5.android.engine.runtime.EngineEvent
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.engine.runtime.Engines
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.fcitx.fcitx5.android.engine.runtime.TableSettings
import org.fcitx.fcitx5.android.engine.table.KeyLabels
import org.fcitx.fcitx5.android.engine.session.Action
import org.fcitx.fcitx5.android.engine.runtime.ModelLevel
import org.fcitx.fcitx5.android.engine.runtime.UserWord
import org.fcitx.fcitx5.android.engine.session.Snapshot
import java.io.File
import java.io.FileNotFoundException
import java.nio.ByteBuffer
import java.util.concurrent.Executor

/**
 * The engine driven through its doors by a script, each answer written as lines: lib/engine-rs's `youmo-engine
 * engine-dump` writes the same for the Rust `Engines`, which is held to this byte for byte (specs/rust-engine.md).
 * Pinyin's data is [pinyin]; the optional files (emoji, 拆字) under [dir] as the text pack lays them out, none if null.
 * No user directory (learning in memory), no sentence model, warm-ups in place.
 *
 * A script line is tab-separated, texts escaped as [SessionDump.esc], and echoed as is. `@` lines: a setting for the
 * next `@settings` (`@shuangpin` a config name, `@keysshown`, `@typos`, `@prediction`, `@spacepicks`, `@emoji`,
 * `@chaizi`, `@builtins`, `@latin`, `@englishsuggest` `on`/`off`, `@fuzzy` a list or `-`, `@page` and `@singles` a number, `@nine` `-` or
 * `nine:<groups>`, `@own` groups (`_` for a space) or `-`, `@reading` `OFF`/`PINYIN`/`ZHUYIN`, `@table
 * Group:auto=1,hint=0,order=1,labels=Names,offer=0` (any of them) or `-` for none); `@settings` hands
 * them over; `@uptime` the sessions' milliseconds, `@at` the learning clock's (the phrases' wall time too), `@zone` its
 * offset in milliseconds (8 h unless set); `@habits on|off` sets [Engines.useHabits];
 * `@context im on|off before flags|- after|-` (flags `c` cleared, `s` started, `x` selected, `y` said) answered
 * `Q offers`; `@addword text pinyin` and `@blockword text pinyin` answered `Q 1|0`; `@make im`;
 * `@simplifier opencc|-` OpenCC's tables of the files (`learn/`, as the app's assets) for the engines remade next.
 *
 * `e im event arg 1|0 [action...]` sends a key ([SessionDump.action] as its payload), answered by the snapshot as
 * [SessionDump] writes one. `g im path keys shift caps` (as [SessionDump]'s `glide`, keys `@` QWERTY's and `#` the
 * nine keys') asks [Engines.glide], answered
 * `Q` with its readings (`keys|word|score bits|pinyin` by `;`, `-` for none read, `none` where it does not glide),
 * then sends it with [Keyboard.GLIDE]. `i im 1|0 piece [text score]...` tells [Engines.ink] the recognizer's reading,
 * and if shown sends it with [Keyboard.INK] and tells [Engines.inkSent]. `?inkended` asks [Engines.inkEnded].
 * `?cand im from count`, `?offers im i`, `?words ADDED|LEARNED|BLOCKED`, `?counts` ask,
 * answered by `Q` lines. `!` lines go through the management door: `!menu|delete|block|pin|unpin|nopredict|report
 * im i text`, `!page <act> im i text`, `!undo im|-` (the last undo answered), `!habits on|off`, `!clearrecent
 * TEN_MINUTES|HOUR|TODAY`, `!clearlearned 0|1`, `!overview`, `!saving`, `!list PINS|NO_PREDICT|TABLE_BLOCKS`,
 * `!removeitems <list>` (all it lists), `!voicealways text on|off`; answered `L kind fields`, a menu's reason `W`,
 * a list's items `I`. Lines beyond these: [EngineDumpMore].
 */
internal object EngineDump {
    // OpenCC's tables as the app's assets lay them out
    private const val TRADITIONAL = "learn/TSCharacters.txt"
    private const val SIMPLIFIED = "learn/STCharacters.txt"

    private fun bytes(b: ByteBuffer) = ByteArray(b.remaining()).also { b.duplicate().get(it) }

    fun run(pinyin: File, dir: File?, script: Sequence<String>, out: Appendable) {
        run(fileBlobs(pinyin, dir), script, out)
    }

    /** As [run], every file from [blobs] (pinyin's data as [InputMethodCatalog.PINYIN_DATA]). */
    fun run(blobs: Blobs, script: Sequence<String>, out: Appendable) {
        val r = Runner(blobs, out)
        try {
            for (line in script) r.line(line)
        } finally {
            r.engines.close()
            r.clean()
        }
    }

    /** The settings a dump starts from: no sentence model, which the Rust engine does not run. */
    val SETTINGS = EngineSettings(modelLevel = ModelLevel.LOW)

    private fun fileBlobs(pinyin: File, dir: File?) = Blobs { name ->
        val file = if (name == InputMethodCatalog.PINYIN_DATA) pinyin else dir?.resolve(name)
        if (file == null || !file.isFile) throw FileNotFoundException(name)
        ByteBuffer.wrap(file.readBytes())
    }

    private class DumpClock : Clock {
        var at = 1_765_000_000_000L
        var uptime = 0L
        var zone = 8 * 3_600_000
        override fun now() = at
        override fun offset(at: Long) = zone
        override fun uptimeMillis() = uptime
    }

    private class Runner(override val blobs: Blobs, private val out: Appendable) : EngineDumpMore.Host {
        private val clock = DumpClock()
        private val inPlace = Executor { it.run() }
        override var engines = Engines(blobs, null, warmUps = inPlace, contextReads = inPlace, clock = clock, background = inPlace, offHostThread = null)
        private var settings = SETTINGS
        private var lastUndo = 0L
        private var simplifier: () -> Simplifier = { Simplifier.NONE }
        private val more = EngineDumpMore(this)

        fun clean() = more.clean()

        private fun opencc(): () -> Simplifier {
            val traditional = bytes(blobs.load(TRADITIONAL))
            val simplified = bytes(blobs.load(SIMPLIFIED))
            return { Simplifier.read(traditional, simplified) }
        }

        override fun remake(userDir: File?, install: File?, additions: () -> Engines.Additions) {
            engines.close()
            engines = Engines(
                blobs, EngineDumpMore.files(userDir), additions = additions, warmUps = inPlace, contextReads = inPlace, clock = clock,
                background = inPlace, offHostThread = null, installFile = EngineDumpMore.installFile(install), appVersion = "0.7.0",
                simplifier = simplifier,
            )
            engines.settings = settings
        }

        fun line(raw: String) {
            if (raw.isBlank()) return
            val f = raw.split('\t')
            out.append(raw).append('\n')
            when (raw[0]) {
                '@' -> set(f)
                '?' -> ask(f)
                '!' -> op(f)
                'g' -> glide(f)
                'i' -> ink(f)
                else -> event(f)
            }
        }

        // `g im path keys shift caps`: read as the host asks before its key, answered `Q readings`, then sent with it
        private fun glide(f: List<String>) {
            val layout = when (f[3]) {
                "@" -> GlideLayout.QWERTY
                "#" -> GlideLayout.nineKeys()
                else -> null
            }
            val parsed = (SessionDump.action(listOf("glide", f[2], if (layout != null) "a:0,0" else f[3], f[4], f[5])) as Action.Glide).glide as Glide
            val g = if (layout == null) parsed else Glide(parsed.path, layout, parsed.shift, parsed.capsLock)
            val read = engines.glide(f[1], g) ?: return q("none")
            q(read.readings?.joinToString(";") { "${esc(it.keys)}|${esc(it.word)}|${it.score.toRawBits()}|${esc(it.pinyin)}" } ?: "-")
            write(engines.onEvent(f[1], EngineEvent.CHAR, Keyboard.GLIDE, true, read))
        }

        // `i im shown piece [text score]...`: told the engine, and sent with its key if shown
        private fun ink(f: List<String>) {
            val ink = SessionDump.action(listOf("ink") + f.drop(3)) as Action.Ink
            val shown = on(f[2])
            engines.ink(ink, shown, f[1])
            if (shown) {
                write(engines.onEvent(f[1], EngineEvent.CHAR, Keyboard.INK, true, ink))
                engines.inkSent(ink, f[1])
            }
        }

        private fun event(f: List<String>) {
            require(f[0] == "e") { "no line ${f[0]}" }
            val payload = if (f.size > 5) SessionDump.action(f.drop(5)) else null
            val s = engines.onEvent(f[1], f[2].toInt(), f[3].toInt(), f[4] == "1", payload)
            more.committed(s.commit)
            write(s)
        }

        private fun set(f: List<String>) {
            val arg = f.getOrElse(1) { "" }
            when (val name = f[0].substring(1)) {
                "settings" -> engines.settings = settings
                "uptime" -> clock.uptime = arg.toLong()
                "at" -> clock.at = arg.toLong()
                "zone" -> clock.zone = arg.toInt()
                "habits" -> engines.useHabits = on(arg)
                "context" -> {
                    val flags = f.getOrNull(4)?.takeIf { it != "-" }.orEmpty()
                    val offers = engines.context(
                        f[1], SessionDump.unesc(f.getOrElse(3) { "" }), learning = on(f[2]), cleared = 'c' in flags, started = 's' in flags,
                        after = f.getOrNull(5)?.takeIf { it != "-" }?.let(SessionDump::unesc), selected = 'x' in flags, said = 'y' in flags,
                    )
                    q(b(offers))
                }
                "addword" -> q(b(engines.addWord(f[1], f[2])))
                "blockword" -> q(b(engines.blockWord(f[1], f[2])))
                "make" -> engines.make(arg)
                "simplifier" -> simplifier = if (arg == "opencc") opencc() else ({ Simplifier.NONE })
                "model" -> settings = settings.copy(modelLevel = more.model(arg))
                else -> if (!more.set(name, f)) settings = setting(settings, name, arg)
            }
        }

        private fun ask(f: List<String>) {
            when (f[0]) {
                "?cand" -> engines.candidates(f[1], f[2].toInt(), f[3].toInt()).forEach { q(esc(it.text), esc(it.hint), it.readings.joinToString(",", transform = ::esc)) }
                "?offers" -> q(engines.offers(f[1], f[2].toInt()).sortedBy { it.bit }.joinToString(",") { it.name })
                "?words" -> engines.userWords(UserWord.Kind.valueOf(f[1])).forEach { w ->
                    q(esc(w.text), esc(w.pinyin), b(w.voiceAlways), w.lastUsed, w.idle, w.order)
                }
                "?inkended" -> q(engines.inkEnded)
                "?withheld" -> q(b(engines.withheld(SessionDump.unesc(f[1]))))
                "?counts" -> engines.userWordCounts().let { c -> q(c[UserWord.Kind.ADDED] ?: 0, c[UserWord.Kind.LEARNED] ?: 0, c[UserWord.Kind.BLOCKED] ?: 0) }
                else -> require(more.ask(f)) { "no question ${f[0]}" }
            }
        }

        private fun op(f: List<String>) {
            fun im(k: Int) = f.getOrNull(k)?.takeIf { it != "-" }
            val (target, op) = more.op(f)?.let { null to it } ?: when (f[0]) {
                "!page" -> im(2) to LearningOp.OnPage(candidate(f[1], f[2], f.drop(3)))
                "!undo" -> im(1) to LearningOp.Undo(lastUndo)
                "!habits" -> null to LearningOp.UseHabits(on(f[1]))
                "!clearrecent" -> null to LearningOp.ClearRecent(LearningOp.Span.valueOf(f[1]))
                "!clearlearned" -> null to LearningOp.ClearLearned(on(f[1]))
                "!overview" -> null to LearningOp.Overview
                "!saving" -> null to LearningOp.Saving
                "!list" -> null to LearningOp.ListItems(LearningOp.Listed.valueOf(f[1]))
                "!removeitems" -> {
                    val listed = engines.learning(null, LearningOp.ListItems(LearningOp.Listed.valueOf(f[1]))) as? LearningResult.Listed
                    null to LearningOp.RemoveItems(listed?.items.orEmpty())
                }
                "!voicealways" -> null to LearningOp.VoiceAlways(SessionDump.unesc(f[1]), on(f[2]))
                else -> im(1) to candidate(f[0].substring(1), f[1], f.drop(2))
            }
            val result = engines.learning(target, op)
            if (result is LearningResult.Done && result.undo != 0L) lastUndo = result.undo
            answerOf(result)
        }

        // `*`: the engine's own text at [index], as the host would have shown it
        private fun candidate(act: String, im: String, f: List<String>): LearningOp.OnCandidate {
            val index = f[0].toInt()
            val arg = f.getOrElse(1) { "" }
            val text = if (arg == "*") engines.candidates(im, index, 1).firstOrNull()?.text.orEmpty() else SessionDump.unesc(arg)
            return when (act) {
                "menu" -> LearningOp.Menu(index, text)
                "delete" -> LearningOp.Delete(index, text)
                "block" -> LearningOp.Block(index, text)
                "pin" -> LearningOp.Pin(index, text)
                "unpin" -> LearningOp.Unpin(index, text)
                "demote" -> LearningOp.Demote(index, text)
                "undemote" -> LearningOp.Demote(index, text, on = false)
                "nopredict" -> LearningOp.NoPredict(index, text)
                "report" -> LearningOp.Report(index, text)
                else -> error("no learning op $act")
            }
        }

        private fun answerOf(r: LearningResult) {
            when (r) {
                LearningResult.Unavailable -> l("Unavailable")
                is LearningResult.Done -> l("Done", r.undo)
                LearningResult.Failed -> l("Failed")
                is LearningResult.Cleared -> l("Cleared", r.fromMinute)
                is LearningResult.Text -> l("Text", esc(r.text))
                is LearningResult.Menu -> {
                    l("Menu", esc(r.text), r.kind.name, r.items.joinToString(",") { it.name }, r.scope.name)
                    line("W", why(r.why))
                }
                is LearningResult.Overview -> l("Overview", r.mine, r.added, r.pinned, r.blocked, r.noPredict, b(r.habits), b(r.saving), *(if (r.demoted > 0) arrayOf(r.demoted) else emptyArray()))
                is LearningResult.Saving -> l("Saving", b(r.saving), b(r.rewrites))
                is LearningResult.Listed -> {
                    l("Listed", r.items.size)
                    r.items.forEach { line("I", item(it)) }
                }
                is BackupResult -> more.backup(r)
                else -> l("Backup")
            }
        }

        private fun why(w: Why?): List<Any?> = SessionDump.whyFields(w)

        private fun item(i: ListedItem): List<Any?> =
            listOf(i.code?.let { esc(it.kind) } ?: "-", i.code?.let { esc(it.keys) } ?: "-", esc(i.prev), esc(i.text), esc(i.reading), b(i.blocked)) +
                if (i.demoted) listOf("demoted") else emptyList()

        private fun l(vararg fields: Any?) = line("L", fields.toList())

        override fun answer(r: LearningResult) = answerOf(r)

        override fun line(tag: String, fields: List<Any?>) {
            out.append(tag).append(fields.joinToString("") { "\t" + it }).append('\n')
        }

        private fun q(vararg fields: Any?) = line("Q", fields.toList())

        private fun write(s: Snapshot) = SessionDump.write(s, out)
    }

    /** [s] with the `@` line [name]'s setting [arg]: the dump's settings, which the UAT replay writes as well. */
    fun setting(s: EngineSettings, name: String, arg: String): EngineSettings =
        (SETTERS[name] ?: error("no setting @$name"))(s, arg)

    private val SETTERS: Map<String, (EngineSettings, String) -> EngineSettings> = mapOf(
        "shuangpin" to { s, arg -> s.copy(shuangpin = arg) },
        "keysshown" to { s, arg -> s.copy(shuangpinKeysShown = on(arg)) },
        "fuzzy" to { s, arg -> s.copy(fuzzy = list(arg).map(Fuzzy::valueOf).toSet()) },
        "typos" to { s, arg -> s.copy(typos = on(arg)) },
        "prediction" to { s, arg -> s.copy(prediction = on(arg)) },
        "spacepicks" to { s, arg -> s.copy(spacePicksPrediction = on(arg)) },
        "emoji" to { s, arg -> s.copy(emoji = on(arg)) },
        "chaizi" to { s, arg -> s.copy(chaizi = on(arg)) },
        "builtins" to { s, arg -> s.copy(builtInPhrases = on(arg)) },
        "page" to { s, arg -> s.copy(pageSize = arg.toInt()) },
        "latin" to { s, arg -> s.copy(latinWords = on(arg)) },
        "nine" to { s, arg -> s.copy(nineKeys = if (arg == "-") NineKeyLetters.STANDARD else NineKeyLetters.of(arg.removePrefix("nine:").split(','))) },
        "own" to { s, arg -> s.copy(ownKeys = if (arg == "-") null else list(arg).map { it.replace('_', ' ') }) },
        "reading" to { s, arg -> s.copy(candidateReading = ReadingStyle.valueOf(arg)) },
        "englishsuggest" to { s, arg -> s.copy(englishSuggest = on(arg)) },
        "autospace" to { s, arg -> s.copy(englishAutoSpace = on(arg)) },
        "singles" to { s, arg -> s.copy(strokeSingles = arg.toInt()) },
        "abbrev" to { s, arg -> s.copy(abbreviations = on(arg)) },
        "unpairedslips" to { s, arg -> s.copy(shuangpinUnpairedSlips = on(arg)) },
        "wubi98" to { s, arg -> s.copy(wubi98 = on(arg)) },
        "table" to { s, arg -> if (arg == "-") s.copy(tables = emptyMap()) else s.copy(tables = s.tables + table(arg)) },
    )

    private fun list(arg: String) = if (arg == "-" || arg.isEmpty()) emptyList() else arg.split(',')

    // `Group:auto=1,top=1,hint=0,order=1,labels=Names,offer=0`, any of them
    private fun table(arg: String): Pair<String, TableSettings> {
        val (group, rest) = arg.split(':', limit = 2)
        var t = TableSettings()
        for (kv in rest.split(',').filter { it.isNotEmpty() }) {
            val (k, v) = kv.split('=', limit = 2)
            t = when (k) {
                "auto" -> t.copy(autoSelect = on(v))
                "top" -> t.copy(topOnNext = on(v))
                "hint" -> t.copy(hint = on(v))
                "order" -> t.copy(orderByUse = on(v))
                "labels" -> t.copy(keyLabels = KeyLabels.of(v))
                "offer" -> t.copy(offerWords = on(v))
                else -> error("no table setting $k")
            }
        }
        return group to t
    }

    private fun on(arg: String) = arg == "on" || arg == "1"

    private fun b(v: Boolean) = if (v) "1" else "0"

    private fun esc(s: String) = SessionDump.esc(s)
}
