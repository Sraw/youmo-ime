/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.data.PinyinData
import org.fcitx.fcitx5.android.engine.glide.Glide
import org.fcitx.fcitx5.android.engine.glide.GlideLayout
import org.fcitx.fcitx5.android.engine.glide.GlideReading
import org.fcitx.fcitx5.android.engine.handwriting.InkReading
import org.fcitx.fcitx5.android.engine.lattice.CoarseWords
import org.fcitx.fcitx5.android.engine.lattice.LayerPrior
import org.fcitx.fcitx5.android.engine.lattice.Predictor
import org.fcitx.fcitx5.android.engine.learn.Kinds
import org.fcitx.fcitx5.android.engine.learn.LearnClock
import org.fcitx.fcitx5.android.engine.learn.LearnLog
import org.fcitx.fcitx5.android.engine.learn.LearnRecord
import org.fcitx.fcitx5.android.engine.learn.LearnRecords
import org.fcitx.fcitx5.android.engine.learn.LearnTo
import org.fcitx.fcitx5.android.engine.learn.LogHabits
import org.fcitx.fcitx5.android.engine.learn.control.Why
import org.fcitx.fcitx5.android.engine.phrase.Chaizi
import org.fcitx.fcitx5.android.engine.phrase.CommonWordBook
import org.fcitx.fcitx5.android.engine.phrase.CommonWords
import org.fcitx.fcitx5.android.engine.phrase.CustomPhrases
import org.fcitx.fcitx5.android.engine.phrase.PartsLookup
import org.fcitx.fcitx5.android.engine.phrase.PhraseBook
import org.fcitx.fcitx5.android.engine.pinyin.Fuzzy
import org.fcitx.fcitx5.android.engine.pinyin.GroupedShuangpinSegmenter
import org.fcitx.fcitx5.android.engine.pinyin.LatinWords
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.pinyin.PinyinSegmenter
import org.fcitx.fcitx5.android.engine.pinyin.Segmenter
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinSegmenter
import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import org.fcitx.fcitx5.android.engine.pinyin.T9Segmenter
import org.fcitx.fcitx5.android.engine.pinyin.Touch
import org.fcitx.fcitx5.android.engine.pinyin.ZhuyinKeys
import org.fcitx.fcitx5.android.engine.reading.CandidateReadings
import org.fcitx.fcitx5.android.engine.reading.ReadingStyle
import org.fcitx.fcitx5.android.engine.rerank.GatedPicker
import org.fcitx.fcitx5.android.engine.rerank.LargeHandle
import org.fcitx.fcitx5.android.engine.rerank.Reranker
import org.fcitx.fcitx5.android.engine.rerank.SentenceModel
import org.fcitx.fcitx5.android.engine.rerank.SentencePicker
import org.fcitx.fcitx5.android.engine.session.Action
import org.fcitx.fcitx5.android.engine.session.PinyinSession
import org.fcitx.fcitx5.android.engine.session.Snapshot
import org.fcitx.fcitx5.android.engine.user.HabitCounts
import org.fcitx.fcitx5.android.engine.user.UserModel
import java.io.File
import java.nio.ByteBuffer
import java.util.Calendar
import java.util.TimeZone

/**
 * A pinyin session driven by a script, each step's [Snapshot] and answers written as lines: lib/engine-rs's
 * `youmo-engine session-dump` writes the same for the Rust session, which is held to this byte for byte
 * (specs/rust-engine.md). The format is the one the other sessions' dumps will share.
 *
 * A script line is tab-separated; texts escape `\\`, tab, newline and `\uXXXX`. A line starting with `@` sets what
 * the next `@new` session is made with, and is echoed: `@keys` (`-`, `nine`, `g14`, `g18`, `ninesp`, `zhuyin`,
 * `dachen`, `nine:<groups>`, `custom:<groups>`), `@shuangpin` a scheme or `-`, `@fuzzy` a list or `-`, `@prior`
 * `layer=value,...` or `-` (a [LayerPrior] over the data's layers), `@rerank` a sentence model's file (a second: the
 * large one behind the gate) or `-`, files relative to the run's base, `@readings` `off`, `pinyin` or `zhuyin` (候选词注音,
 * each snapshot's readings and hints as Engines annotates them) or `-` for none, `@typos`,
 * `@neighbours`, `@abbreviations`, `@latin`, `@tones`, `@spell`, `@keysshown`, `@prediction`, `@spacepicks`,
 * `@builtins`, `@long`, `@block`, `@user` with `on`/`off`, `@page` a number, `@coarse` and `@added` comma lists or
 * `-`, `@phrases`, `@common` and `@chaizi` their files' text, `@emoji` `word=e,e;word=e` or `-`; `@new` makes the
 * session (over the same user model and learning record); `@learning on|off` sets the session's learning;
 * `@uptime` the session clock's milliseconds, `@now y,m,d,h,mi,s` its calendar, `@at` the learning clock's
 * milliseconds; `@mark i` keeps candidate i's text and reading, `@import batch` writes the kept ones to the learning
 * record as an import batch, `@unimport batch` takes one back.
 *
 * Any other line is an action, echoed with `>` and followed by the snapshot: `=` its fields, then `c` candidates,
 * `h` hints, `y` syllables, `ys` said, `r` a reading list each, `wo` a word offer, `rm` remembered, the empty ones
 * left out. Actions: `key c [glided at|- touch|- caps]`, `bs`, `select i`, `pick i`, `forget i`, `pin i`,
 * `unpin i`, `block i`, `next`, `prev`, `syllable i of`, `letter c again glided`, `ninekey d upper touch|-`, `raw`,
 * `ink piece [text score]...`, `glide -|path keys shift caps [readings|-]` (path `x,y,...`, keys `c:x,y;...`,
 * readings `keys|word|score|pinyin;...`), `stroke c`, `cursor i`, `step n|min|max`, `lookup`, `reset`,
 * `remember id index before`, `unremember text code`, `shown id`, `drop`, `context before flags|- after|-` (flags
 * `c` cleared, `h` host, `s` started, `x` selected, `n` no offers, `y` said). A line starting with `?` asks, echoed
 * as is and answered by `Q` lines: `?cand from count`, `?offers i`, `?why i`, `?reading i`, `?lookedup i`,
 * `?scope i`, `?last`, `?reread`, `?handback`, `?follow text`, `?typeall keys`, `?passedon`, `?reads c`, `?ends c`,
 * `?typed text`, `?props`.
 */
internal object SessionDump {
    fun run(data: PinyinData, script: Sequence<String>, out: Appendable, base: File = File(".")) {
        val r = Runner(data, out, base)
        for (line in script) r.line(line)
    }

    private class Config {
        var keys: String? = null
        var shuangpin: String? = null
        var fuzzy: Set<Fuzzy> = emptySet()
        val flags = HashMap<String, Boolean>().apply {
            for (on in listOf("typos", "abbreviations", "prediction", "builtins", "long", "block", "user")) put(on, true)
            for (off in listOf("neighbours", "latin", "tones", "spell", "keysshown", "spacepicks")) put(off, false)
        }
        var page = PinyinSession.DEFAULT_PAGE_SIZE
        var coarse: List<String> = emptyList()
        var added: List<String> = emptyList()
        var phrases = ""
        var common = ""
        var chaizi = ""
        var emoji: Map<String, List<String>> = emptyMap()
        var prior: String? = null
        var rerank: List<String> = emptyList()
        var readings: ReadingStyle? = null

        fun on(name: String) = flags.getValue(name)

        fun set(name: String, args: List<String>) {
            val arg = args.firstOrNull().orEmpty()
            fun list() = if (arg == "-" || arg.isEmpty()) emptyList() else arg.split(',')
            when (name) {
                "keys" -> keys = arg.takeIf { it != "-" }
                "shuangpin" -> shuangpin = arg.takeIf { it != "-" }
                "fuzzy" -> fuzzy = list().map(Fuzzy::valueOf).toSet()
                "page" -> page = arg.toInt()
                "prior" -> prior = arg.takeIf { it != "-" }
                "rerank" -> rerank = if (arg == "-") emptyList() else args
                "readings" -> readings = if (arg == "-") null else ReadingStyle.valueOf(arg.uppercase())
                "coarse" -> coarse = list()
                "added" -> added = list()
                "phrases" -> phrases = unesc(arg)
                "common" -> common = unesc(arg)
                "chaizi" -> chaizi = unesc(arg)
                "emoji" -> emoji = if (arg == "-") emptyMap() else arg.split(';').associate { p ->
                    p.substringBefore('=') to p.substringAfter('=').split(',').map(::unesc)
                }
                else -> {
                    require(name in flags) { "no setting @$name" }
                    flags[name] = arg == "on"
                }
            }
        }
    }

    private class Clock : LearnClock {
        var at = 1_765_000_000_000L
        override fun now() = at
        override fun offset(at: Long) = 8 * 3_600_000
    }

    private class Runner(private val data: PinyinData, private val out: Appendable, private val base: File) {
        private val config = Config()
        private val clock = Clock()
        private val model = UserModel(data.dictionary, data.vocabulary, index = data.wordIndex)
        private val log = LearnLog(null, clock).apply { open() }
        private val habits = LogHabits({ log })
        private val counts = HabitCounts(model).also { it.attach(log.state) }
        private var uptime = 0L
        private var now = intArrayOf(2026, 1, 1, 0, 0, 0)
        private var session: PinyinSession? = null
        private val marked = ArrayList<Pair<String, String>>()
        private val models = HashMap<String, SentenceModel>()
        private val readings by lazy { CandidateReadings(data, data.tones) { Predictor.charReadingsOf(data.dictionary, data.vocabulary) } }

        init {
            log.listener = { counts.apply(log.state, it) }
        }

        fun line(raw: String) {
            if (raw.isBlank()) return
            val f = raw.split('\t')
            when {
                raw.startsWith('@') -> {
                    out.append(raw).append('\n')
                    val name = f[0].substring(1)
                    when (name) {
                        "new" -> session = make()
                        "learning" -> session!!.learning = f[1] == "on"
                        "uptime" -> uptime = f[1].toLong()
                        "now" -> now = f[1].split(',').map(String::toInt).toIntArray()
                        "at" -> clock.at = f[1].toLong()
                        "mark" -> mark(f[1].toInt())
                        "import" -> {
                            val batch = f[1].toInt()
                            log.imports(listOf(LearnRecord.ImportBatch(batch, "dump", IMPORT_DAY, marked.size)) + marked.mapIndexed { i, (t, r) -> LearnRecord.Imported(batch, i, t, r) })
                            marked.clear()
                        }
                        "unimport" -> log.imports(listOf(LearnRecord.ImportUndo(f[1].toInt())))
                        else -> config.set(name, f.drop(1))
                    }
                }
                raw.startsWith('?') -> {
                    out.append(raw).append('\n')
                    ask(f)
                }
                else -> {
                    out.append('>').append(raw).append('\n')
                    write(annotated(session!!.apply(action(f))))
                }
            }
        }

        // a candidate's words as one, at their syllables (spelt, a space apart)
        private fun mark(index: Int) {
            val words = session!!.readingOf(index) ?: return
            marked += words.joinToString("") { it.text } to words.flatMap { w -> w.syllables.map(Syllables::spelling) }.joinToString(" ")
        }

        private fun segmenter(keys: NineKeyLetters?, latin: LatinWords?): Segmenter {
            val c = config
            val name = c.shuangpin
            val tones = if (c.on("tones")) ::toneAllows else null
            return when {
                name == null && keys != null -> T9Segmenter(c.fuzzy, c.on("abbreviations"), keys, toneAllows = tones, neighbours = c.on("neighbours"), latin = latin)
                name == null -> PinyinSegmenter(fuzzy = c.fuzzy, typos = c.on("typos"), neighbours = c.on("neighbours"), latin = latin)
                keys != null -> GroupedShuangpinSegmenter(scheme(name), keys, fuzzy = c.fuzzy, neighbours = c.on("neighbours"), abbreviations = c.on("abbreviations"), latin = latin)
                else -> ShuangpinSegmenter(scheme(name), fuzzy = c.fuzzy, typos = c.on("typos"), abbreviations = c.on("abbreviations"), neighbours = c.on("neighbours"), latin = latin)
            }
        }

        private fun make(): PinyinSession {
            val c = config
            val keys = c.keys?.let(::keyboard)
            val segmenter = segmenter(keys, if (c.on("latin")) LatinWords.of(data.dictionary) else null)
            val kind = when {
                keys === ZhuyinKeys.NINE -> Kinds.ZHUYIN_NINE
                keys === ZhuyinKeys.DACHEN -> Kinds.ZHUYIN_DACHEN
                c.shuangpin != null -> Kinds.shuangpin(c.shuangpin!!)
                else -> Kinds.FULL
            }
            val chaizi = Chaizi.read(c.chaizi)
            val user = model.takeIf { c.on("user") }
            val prior = c.prior?.let { LayerPrior.parse(data.layers, it, extra = user ?: LayerPrior.PackLayers { -1 }) }
            val added = c.added
            val emoji = c.emoji
            return PinyinSession(
                data, segmenter,
                spell = c.on("spell"),
                keysShown = c.on("keysshown"),
                pageSize = c.page,
                user = user,
                prediction = c.on("prediction"),
                spacePicksPrediction = c.on("spacepicks"),
                uptime = { uptime },
                phraseBook = PhraseBook(CustomPhrases.parse(c.phrases)),
                builtInPhrases = c.on("builtins"),
                longPhrases = c.on("long"),
                commonWords = CommonWordBook(CommonWords.parse(c.common).words),
                emoji = { emoji[it].orEmpty() },
                chaizi = PartsLookup { l -> chaizi.of(l).map { it to l } },
                now = ::calendar,
                block = if (c.on("block")) { e -> model.block(e) } else null,
                addedWords = { added.toCollection(LinkedHashSet()) },
                coarse = CoarseWords.of({ data.wordIndex.find(it) }, c.coarse),
                learnTo = LearnTo(habits, kind),
                prior = prior,
                reranker = picker(keys != null),
            )
        }

        // as ime-eval's Models: the small model alone, or the gate before the large one, each session its own
        private fun picker(nineKeys: Boolean): SentencePicker? {
            val names = config.rerank.takeIf { it.isNotEmpty() } ?: return null
            val small = Reranker(model(names[0]))
            val large = names.getOrNull(1)?.let(::model) ?: return small
            return GatedPicker.of(small, object : LargeHandle {
                private val picker by lazy(LazyThreadSafetyMode.NONE) { Reranker(large) }
                override fun get() = picker
                override fun loaded() = picker
            }, nineKeys)
        }

        private fun model(path: String) = models.getOrPut(path) {
            val file = File(path).takeIf { it.isAbsolute } ?: File(base, path)
            SentenceModel.load(ByteBuffer.wrap(file.readBytes()))
        }

        /** [s] with 候选词注音's readings and the hints drawn above, as Engines.annotated has them for pinyin. */
        private fun annotated(s: Snapshot): Snapshot {
            val style = config.readings ?: return s
            val off = style == ReadingStyle.OFF
            if (off && s.hints.none { it.isNotEmpty() } || s.candidates.isEmpty()) return s
            val both = s.candidates.mapIndexed { i, text -> readingAndHint(s.first + i, text, s.hints.getOrElse(i) { "" }, style) }
            val hints = s.hints.mapIndexed { i, h -> both.getOrNull(i)?.second ?: h }
            return s.copy(readings = both.map { it.first }, hints = if (!off && hints.all { it.isEmpty() }) emptyList() else hints)
        }

        private fun readingAndHint(index: Int, text: String, hint: String, style: ReadingStyle): Pair<List<String>, String> {
            val s = session!!
            // a several-readings hint is drawn as it reads after what was put before it
            val before = if (CandidateReadings.SEPARATOR in hint) s.lookedUp(index).orEmpty() else ""
            val above = if (hint.isEmpty()) emptyList() else readings.ofHint(text, hint, if (style == ReadingStyle.OFF) ReadingStyle.PINYIN else style, before)
            if (above.isNotEmpty()) return above to ""
            return (if (style == ReadingStyle.OFF) emptyList() else readings.of(text, style, s.readingOf(index))) to hint
        }

        private fun calendar(): Calendar = Calendar.getInstance(TimeZone.getTimeZone("UTC")).apply {
            clear()
            set(now[0], now[1] - 1, now[2], now[3], now[4], now[5])
        }

        private fun write(s: Snapshot) = write(s, out)

        private fun q(vararg fields: Any?) {
            out.append("Q").append(fields.joinToString("") { "\t" + it }).append('\n')
        }

        private fun ask(f: List<String>) {
            val s = session!!
            fun i(k: Int) = f[k].toInt()
            when (f[0]) {
                "?cand" -> s.candidates(i(1), i(2)).forEach { q(esc(it.text), esc(it.hint), it.readings.joinToString(",", transform = ::esc)) }
                "?offers" -> q(s.offers(i(1)).sortedBy { it.bit }.joinToString(",") { it.name })
                "?why" -> s.why(i(1)).let { w ->
                    q(*whyFields(w).toTypedArray())
                }
                "?reading" -> s.readingOf(i(1)).let { r ->
                    if (r == null) q("-") else q(r.joinToString("\t") { w -> esc(w.text) + ":" + w.word + ":" + w.syllables.joinToString(" ") { Syllables.spelling(it) } })
                }
                "?lookedup" -> q(s.lookedUp(i(1))?.let(::esc) ?: "-")
                "?scope" -> q(s.blockScope(i(1))?.name ?: "-")
                "?last" -> q(s.lastCommit?.let { hex(LearnRecords.encode(it)) } ?: "-")
                "?reread" -> s.reread().let { if (it == null) q("-") else write(annotated(it)) }
                "?handback" -> s.handBack().let { h -> q(esc(h.picked), esc(h.keys), h.record?.let { hex(LearnRecords.encode(it)) } ?: "-") }
                "?follow" -> write(annotated(s.follow(unesc(f[1]))))
                "?typeall" -> write(annotated(s.typeAll(unesc(f[1]))))
                "?passedon" -> s.passedOn()
                "?reads" -> q(b(s.reads(unesc(f[1])[0])))
                "?ends" -> q(b(s.endsInput(unesc(f[1])[0])))
                "?typed" -> s.typed(unesc(f.getOrElse(1) { "" }))
                "?props" -> q(b(s.takesEveryCharacter), b(s.picksByDigit), b(s.rereads), b(s.learning))
                else -> error("no question ${f[0]}")
            }
        }
    }

    /** [w] as a `?why` answer's fields; demoted (往后排) only where it is, so older answers read alike. */
    fun whyFields(w: Why?): List<Any?> = if (w == null) listOf("-") else
        listOf(w.tier?.name ?: "-", w.uses, w.code?.let { esc(it.kind) } ?: "-", w.code?.let { esc(it.keys) } ?: "-", esc(w.whole), b(w.remembered), b(w.long)) +
            if (w.demoted) listOf("demoted") else emptyList()

    /** A snapshot's every field, as each session's dump writes it. */
    fun write(s: Snapshot, out: Appendable) {
        val fields = listOf(
            esc(s.commit), esc(s.preedit), s.page, b(s.hasPreviousPage), b(s.hasNextPage), b(s.handled), b(s.predicting),
            s.total, s.first, b(s.actionable), esc(s.labels), s.syllablesId, s.deleteBefore, s.cursor, b(s.lookingUp),
            b(s.picked), s.spacePicks, b(s.spaceMarks), s.spacePicksIn,
        )
        out.append('=').append('\t').append(fields.joinToString("\t")).append('\n')
        list(out, "c", s.candidates)
        list(out, "h", s.hints)
        list(out, "y", s.syllables)
        list(out, "ys", s.syllablesSaid)
        for (r in s.readings) out.append("r").append(r.joinToString("") { "\t" + esc(it) }).append('\n')
        s.wordOffer?.let { o -> out.append("wo\t").append(o.id.toString()).append(o.words.joinToString("") { "\t" + esc(it.text) + "\t" + esc(it.code) }).append('\n') }
        // the preedit's places read other than as typed, as `from-to`
        if (s.preeditMarks.isNotEmpty()) out.append("pm").append(s.preeditMarks.joinToString("") { "\t${it.first}-${it.last}" }).append('\n')
        s.remembered?.let { out.append("rm\t").append(esc(it.text)).append('\t').append(esc(it.code)).append('\n') }
    }

    private fun list(out: Appendable, tag: String, items: List<String>) {
        if (items.isEmpty()) return
        out.append(tag).append(items.joinToString("") { "\t" + esc(it) }).append('\n')
    }

    fun action(f: List<String>): Action {
        fun i(k: Int) = f[k].toInt()
        fun c(k: Int) = unesc(f[k])[0]
        fun flag(k: Int) = f.getOrNull(k) == "1"
        fun touch(k: Int) = f.getOrNull(k)?.takeIf { it != "-" }?.let { Touch.parse(it) ?: error("a touch: $it") }
        return when (f[0]) {
            "key" -> Action.Key(c(1), flag(2), f.getOrNull(3)?.takeIf { it != "-" }?.toFloat() ?: Float.NaN, touch(4), flag(5))
            "bs" -> Action.Backspace
            "select" -> Action.Select(i(1))
            "pick" -> Action.Pick(i(1))
            "forget" -> Action.Forget(i(1))
            "pin" -> Action.Pin(i(1))
            "unpin" -> Action.Unpin(i(1))
            "demote" -> Action.Demote(i(1), f.getOrNull(2) != "0")
            "showntext" -> Action.Shown(unesc(f[1]))
            "block" -> Action.Block(i(1))
            "next" -> Action.NextPage
            "prev" -> Action.PreviousPage
            "syllable" -> Action.Syllable(i(1), i(2))
            "letter" -> Action.Letter(c(1), flag(2), flag(3))
            "ninekey" -> Action.NineKey(c(1), flag(2), touch(3))
            "raw" -> Action.CommitRaw
            "ink" -> Action.Ink(i(1), if (f.size < 3) null else InkReading(f.drop(2).chunked(2).map { unesc(it[0]) }, f.drop(2).chunked(2).map { it[1].toDouble() }.toDoubleArray()))
            "glide" -> Action.Glide(glide(f), f.getOrNull(5)?.takeIf { it != "-" }?.split(';')?.map { r ->
                r.split('|').let { GlideReading(unesc(it[0]), unesc(it[1]), it[2].toFloat(), unesc(it[3])) }
            })
            "stroke" -> Action.Stroke(c(1))
            "cursor" -> Action.Cursor(i(1))
            "step" -> when (f[1]) { "min" -> Action.Step.START; "max" -> Action.Step.END; else -> Action.Step(i(1)) }
            "lookup" -> Action.LookUp
            "reset" -> Action.Reset
            "remember" -> Action.Remember(i(1), i(2), unesc(f[3]))
            "unremember" -> Action.Unremember(unesc(f[1]), unesc(f[2]))
            "shown" -> Action.OfferShown(i(1))
            "drop" -> Action.DropPredictions
            "context" -> {
                val flags = f.getOrNull(2)?.takeIf { it != "-" }.orEmpty()
                Action.Context(
                    unesc(f[1]), cleared = 'c' in flags, host = 'h' in flags, started = 's' in flags,
                    after = f.getOrNull(3)?.takeIf { it != "-" }?.let(::unesc), selected = 'x' in flags, offers = 'n' !in flags, said = 'y' in flags,
                )
            }
            else -> error("no action ${f[0]}")
        }
    }

    private fun glide(f: List<String>): Glide? {
        if (f[1] == "-") return null
        val path = f[1].split(',').map(String::toFloat).toFloatArray()
        val keys = f[2].split(';').map { k -> k[0] to k.substring(2).split(',').let { it[0].toFloat() to it[1].toFloat() } }
        return Glide(path, GlideLayout(keys), f[3] == "1", f[4] == "1")
    }

    fun scheme(name: String) = when (name) {
        "ZIRANMA" -> ShuangpinScheme.ZIRANMA
        "MICROSOFT" -> ShuangpinScheme.MICROSOFT
        "XIAOHE" -> ShuangpinScheme.XIAOHE
        "SHOUDAO" -> ShuangpinScheme.SHOUDAO
        "LUAN17" -> ShuangpinScheme.LUAN17
        else -> error("no 双拼 scheme $name")
    }

    private fun keyboard(name: String): NineKeyLetters = when {
        name == "nine" -> NineKeyLetters.STANDARD
        name == "g14" -> NineKeyLetters.G14
        name == "g18" -> NineKeyLetters.G18
        name == "ninesp" -> NineKeyLetters.NINE_SP
        name == "zhuyin" -> ZhuyinKeys.NINE
        name == "dachen" -> ZhuyinKeys.DACHEN
        name.startsWith("nine:") -> NineKeyLetters.of(name.substring(5).split(','))
        name.startsWith("custom:") -> NineKeyLetters.custom(name.substring(7).split(',').map { it.replace('_', ' ') })
        else -> error("no keyboard $name")
    }

    // the decode dump's made-up rule, as the zhuyin keyboards' readings would answer
    private fun toneAllows(codePoint: Int, syllable: Int, tone: Int) = (codePoint.toLong() + syllable + tone) % 3 != 0L

    fun b(v: Boolean) = if (v) "1" else "0"

    private const val IMPORT_DAY = 20_428

    fun hex(bytes: ByteArray) = bytes.joinToString("") { "%02x".format(it) }

    fun esc(s: String): String = buildString {
        var i = 0
        while (i < s.length) {
            val c = s[i]
            val pair = Character.isHighSurrogate(c) && i + 1 < s.length && Character.isLowSurrogate(s[i + 1])
            when {
                pair -> { append(c).append(s[i + 1]); i++ }
                c == '\\' -> append("\\\\")
                c == '\t' -> append("\\t")
                c == '\n' -> append("\\n")
                c < ' ' || c == '\u007f' || Character.isSurrogate(c) -> append("\\u%04x".format(c.code))
                else -> append(c)
            }
            i++
        }
    }

    fun unesc(s: String): String = buildString {
        var i = 0
        while (i < s.length) {
            val c = s[i]
            if (c != '\\' || i + 1 >= s.length) { append(c); i++; continue }
            when (s[i + 1]) {
                't' -> { append('\t'); i += 2 }
                'n' -> { append('\n'); i += 2 }
                'u' -> { append(s.substring(i + 2, i + 6).toInt(16).toChar()); i += 6 }
                else -> { append(s[i + 1]); i += 2 }
            }
        }
    }
}
