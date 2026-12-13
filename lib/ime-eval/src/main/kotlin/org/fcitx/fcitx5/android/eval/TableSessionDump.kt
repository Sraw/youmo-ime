/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.data.NgramModel.Companion.NO_WORD
import org.fcitx.fcitx5.android.engine.data.PinyinData
import org.fcitx.fcitx5.android.engine.lattice.CoarseWords
import org.fcitx.fcitx5.android.engine.lattice.Predictor
import org.fcitx.fcitx5.android.engine.lattice.TextWords
import org.fcitx.fcitx5.android.engine.learn.Habits
import org.fcitx.fcitx5.android.engine.learn.Kinds
import org.fcitx.fcitx5.android.engine.learn.LearnLog
import org.fcitx.fcitx5.android.engine.learn.LearnRecords
import org.fcitx.fcitx5.android.engine.learn.LearnTo
import org.fcitx.fcitx5.android.engine.learn.LogHabits
import org.fcitx.fcitx5.android.engine.phrase.CustomPhrases
import org.fcitx.fcitx5.android.engine.phrase.PhraseBook
import org.fcitx.fcitx5.android.engine.pinyin.PinyinSegmenter
import org.fcitx.fcitx5.android.engine.pinyin.SlipCost
import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import org.fcitx.fcitx5.android.engine.rerank.SentencePicker
import org.fcitx.fcitx5.android.engine.session.PinyinSession
import org.fcitx.fcitx5.android.engine.session.Snapshot
import org.fcitx.fcitx5.android.engine.table.CodedWords
import org.fcitx.fcitx5.android.engine.table.KeyLabels
import org.fcitx.fcitx5.android.engine.table.SavedPhrases
import org.fcitx.fcitx5.android.engine.table.SharedWords
import org.fcitx.fcitx5.android.engine.table.TableDictionary
import org.fcitx.fcitx5.android.engine.table.TableLanguage
import org.fcitx.fcitx5.android.engine.table.TableOptions
import org.fcitx.fcitx5.android.engine.table.TableSession
import org.fcitx.fcitx5.android.engine.table.TableSlips
import org.fcitx.fcitx5.android.engine.user.HabitCounts
import org.fcitx.fcitx5.android.engine.user.UserModel
import java.util.Calendar
import java.util.TimeZone

/**
 * A table session driven by a script, in [SessionDump]'s format: lib/engine-rs's `youmo-engine table-session-dump`
 * writes the same for the Rust session, which is held to this byte for byte (specs/rust-engine.md).
 *
 * Settings (`@`, echoed; `@new` makes the session with them): `@preset` a [TableOptions] preset or `DEFAULT`; `@opt
 * name=value` as [TableDump]'s, and `pageSize`, `lookUpKey`, `offerWords`, `spacePicks` (`on`/`off`), `keyLabels`
 * (`NONE`, `NAMES`, `ROOTS`); `@im` the input method's name (its kind in the record); `@language`, `@habits`,
 * `@predictor`, `@picker`, `@lookup`, `@saved` `on`/`off`: a [TableLanguage], its habits the record's or none, its
 * predictor, a made-up sentence picker ([pick]), a pinyin session for lookups, the record's remembered words;
 * `@shared` and `@merged` as [TableDump]'s; `@held` texts; `@emoji` and `@wphrases` `word=a,b;word=c` or `-`;
 * `@phrases` a custom phrase file's text, escaped; `@slips` `-` ([TableSlips.SLIPS]), `off` or
 * `<floor>,<toppingFloor>`; `@learning`, `@uptime`, `@now`, `@at` as [SessionDump]'s. Actions as [SessionDump]'s.
 * Questions: `?cand`, `?offers`, `?why`, `?reading`, `?scope`, `?reread`, `?handback`, `?passedon`, `?reads`,
 * `?ends`, `?props` as [SessionDump]'s; `?heldback word`; `?saved` the remembered words; `?state` the record's
 * versions; `?told` the texts the language was told to block and forget since the last ask.
 *
 * The language's user model is the data's alone, never counted; the lookup's pinyin session learns into its own,
 * as the record's listener counts it. Words are the model's ([TextWords] without the user's scorer).
 */
internal object TableSessionDump {
    fun run(table: TableDictionary, data: PinyinData, script: Sequence<String>, out: Appendable) {
        val r = Runner(table, data, out)
        for (line in script) r.line(line)
    }

    /** A made-up sentence picker: the text with the greatest last unit after the context's length in units, ties the first. */
    fun pick(context: String, texts: List<String>): Int {
        var best = 0
        for (i in texts.indices) if (key(context, texts[i]) > key(context, texts[best])) best = i
        return best
    }

    private fun key(context: String, text: String) = ((text.lastOrNull()?.code ?: 0) + context.length * 7) % 101

    private class Picker : SentencePicker {
        override fun pick(context: String, readings: List<String>, scores: List<Float>): Int = TableSessionDump.pick(context, readings)
    }

    /** [TableDump]'s stand-in for a user's lexicon; a word of two or more is blockable. */
    private class Shared(table: TableDictionary, shared: List<String>, merged: List<String>) : SharedWords {
        private val coded = CodedWords(table, shared.map { if (it[0] == '*' || it[0] == '!') it.substring(1) else it })
        private val mine = shared.filter { it.startsWith('*') }.map { it.substring(1) }.toSet()
        private val blocked = shared.filter { it.startsWith('!') }.map { it.substring(1) }.toSet()
        private val merged = LinkedHashSet<Pair<String, String>>().also { set ->
            for (t in merged) {
                if (t.codePointCount(0, t.length) < 2) continue
                table.encode(t)?.takeUnless { table.contains(it, t) }?.let { set += it to t }
            }
        }.toList()

        override fun words(prefix: String) = coded.words(prefix)
        override fun mine(code: String) = coded.words(code).filter { it.first == code && it.second in mine }
        override fun longer(prefix: String, byLength: Boolean): Sequence<Pair<String, String>> {
            val under = merged.filter { it.first.length > prefix.length && it.first.startsWith(prefix) }
            return (if (byLength) under.sortedWith(compareBy({ it.first.length }, { it.first })) else under.sortedBy { it.first }).asSequence()
        }
        override fun leadsAnywhere(prefix: String) = coded.leadsAnywhere(prefix) || (prefix.isNotEmpty() && merged.any { it.first.startsWith(prefix) })
        override fun blocked(text: String) = text in blocked
        override fun blockable(text: String) = text.codePointCount(0, text.length) >= 2
        override fun forget(text: String) = Unit
    }

    private class Config {
        var options = TableOptions()
        var im = "t"
        val flags = HashMap<String, Boolean>().apply {
            for (on in listOf("language", "habits", "predictor", "lookup", "saved")) put(on, true)
            put("picker", false)
        }
        var slips: TableSlips.Costs? = null
        var shared: List<String> = emptyList()
        var merged: List<String> = emptyList()
        var held: Set<String> = emptySet()
        var emoji: Map<String, List<String>> = emptyMap()
        var wphrases: Map<String, List<String>> = emptyMap()
        var phrases = ""

        fun on(name: String) = flags.getValue(name)

        fun set(name: String, arg: String) {
            val act = sets[name]
            if (act != null) {
                act(arg)
            } else {
                require(name in flags) { "no setting @$name" }
                flags[name] = arg == "on"
            }
        }

        private fun list(arg: String) = if (arg == "-" || arg.isEmpty()) emptyList() else arg.split(',').map(SessionDump::unesc)

        private fun map(arg: String) = if (arg == "-" || arg.isEmpty()) emptyMap() else arg.split(';').associate { p ->
            SessionDump.unesc(p.substringBefore('=')) to p.substringAfter('=').split(',').map(SessionDump::unesc)
        }

        private val sets: Map<String, (String) -> Unit> = mapOf(
            "preset" to { arg -> options = PRESETS.getValue(arg) },
            "opt" to { arg -> options = option(options, arg) },
            "im" to { arg -> im = arg },
            "slips" to { arg ->
                slips = when (arg) {
                    "off" -> null
                    "-" -> TableSlips.SLIPS
                    else -> arg.split(',').let { (f, t) -> TableSlips.Costs(SlipCost(floor = f.toFloat()), t.toFloat()) }
                }
            },
            "shared" to { arg -> shared = list(arg) },
            "merged" to { arg -> merged = list(arg) },
            "held" to { arg -> held = list(arg).toSet() },
            "emoji" to { arg -> emoji = map(arg) },
            "wphrases" to { arg -> wphrases = map(arg) },
            "phrases" to { arg -> phrases = SessionDump.unesc(arg) },
        )
    }

    private val PRESETS = mapOf(
        "WUBI" to TableOptions.WUBI, "WUBI_PINYIN" to TableOptions.WUBI_PINYIN, "CANGJIE" to TableOptions.CANGJIE,
        "ZIRANMA" to TableOptions.ZIRANMA, "ERBI" to TableOptions.ERBI, "DEFAULT" to TableOptions(),
    )

    // the on/off options, apart from [option]'s when, which they would make too long to read
    private val FLAGS: Map<String, (TableOptions, Boolean) -> TableOptions> = mapOf(
        "autoSelect" to { o, on -> o.copy(autoSelect = on) },
        "topOnNext" to { o, on -> o.copy(topOnNext = on) },
        "sortByCodeLength" to { o, on -> o.copy(sortByCodeLength = on) },
        "orderByUse" to { o, on -> o.copy(orderByUse = on) },
        "hint" to { o, on -> o.copy(hint = on) },
        "lookUpKey" to { o, on -> o.copy(lookUpKey = on) },
        "offerWords" to { o, on -> o.copy(offerWords = on) },
        "spacePicks" to { o, on -> o.copy(spacePicksPrediction = on) },
    )

    private fun option(o: TableOptions, arg: String): TableOptions {
        val name = arg.substringBefore('=')
        val value = arg.substringAfter('=')
        val on = value == "on"
        val key = if (value == "-") null else value[0]
        val keys = if (value == "-") "" else value
        FLAGS[name]?.let { return it(o, on) }
        return when (name) {
            "autoSelectLength" -> o.copy(autoSelectLength = value.toInt())
            "noMatchAutoSelectLength" -> o.copy(noMatchAutoSelectLength = value.toInt())
            "noSortInputLength" -> o.copy(noSortInputLength = value.toInt())
            "matchingKey" -> o.copy(matchingKey = key)
            "pinyinKey" -> o.copy(pinyinKey = key)
            "endKeys" -> o.copy(endKeys = keys)
            "selectionKeys" -> o.copy(selectionKeys = keys)
            "pageSize" -> o.copy(pageSize = value.toInt())
            "keyLabels" -> o.copy(keyLabels = KeyLabels.valueOf(value))
            else -> error("no option $name")
        }
    }

    private class Clock : org.fcitx.fcitx5.android.engine.learn.LearnClock {
        var at = 1_765_000_000_000L
        override fun now() = at
        override fun offset(at: Long) = 8 * 3_600_000
    }

    class Runner(private val table: TableDictionary, private val data: PinyinData, private val out: Appendable) {
        private val config = Config()
        private val clock = Clock()
        private val log = LearnLog(null, clock).apply { open() }
        private val logHabits = LogHabits({ log })
        // the lookup's pinyin learns into this one, as the record's listener counts it
        private val pinyinModel = UserModel(data.dictionary, data.vocabulary, index = data.wordIndex)
        private val counts = HabitCounts(pinyinModel).also { it.attach(log.state) }
        private val languageModel = UserModel(data.dictionary, data.vocabulary, index = data.wordIndex)
        private val words = TextWords(data.model, data.wordIndex)
        private val predictor = Predictor(data.model, data.vocabulary, data.dictionary, languageModel)
        private val lookUpMode = TableSession.LookUpMode()
        private val told = ArrayList<String>()
        private var uptime = 0L
        private var now = intArrayOf(2026, 1, 1, 0, 0, 0)
        private var saved: SavedPhrases? = null
        var session: TableSession? = null
            private set
        var last: Snapshot? = null
            private set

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
                    val arg = f.getOrElse(1) { "" }
                    when (name) {
                        "new" -> session = make()
                        "learning" -> session!!.learning = arg == "on"
                        "uptime" -> uptime = arg.toLong()
                        "now" -> now = arg.split(',').map(String::toInt).toIntArray()
                        "at" -> clock.at = arg.toLong()
                        else -> config.set(name, arg)
                    }
                }
                raw.startsWith('?') -> {
                    out.append(raw).append('\n')
                    ask(f)
                }
                else -> {
                    out.append('>').append(raw).append('\n')
                    write(session!!.apply(SessionDump.action(f)).also { last = it })
                }
            }
        }

        private fun habits(): Habits = if (config.on("habits")) logHabits else Habits.OFF

        private fun make(): TableSession {
            val c = config
            val im = c.im
            val habits = habits()
            val emoji = c.emoji
            val wphrases = c.wphrases
            val held = c.held
            val language = if (!c.on("language")) null else TableLanguage(
                words, languageModel,
                reading = { text -> data.wordIndex.find(text).takeIf { it != NO_WORD }?.let(predictor::reading) },
                predictor = predictor.takeIf { c.on("predictor") },
                reranker = if (c.on("picker")) Picker() else null,
                block = { e -> told += "block:" + e.text },
                forgotten = { t -> told += "forgot:$t" },
                emoji = { emoji[it].orEmpty() },
                phrases = { wphrases[it].orEmpty() },
                habits = habits,
                kind = Kinds.table(im),
                blockedUnder = logHabits::blockedUnder,
                held = { it in held },
            )
            val saved = if (c.on("saved")) {
                SavedPhrases(table, im, { log.state }, { log.dropTableWords(it) }) { code, text -> log.rememberTableWord(im, code, text) }
            } else {
                SavedPhrases(table, im, { null })
            }
            this.saved = saved
            val pinyin = if (!c.on("lookup")) null else PinyinSession(
                data, PinyinSegmenter(), user = pinyinModel, prediction = false, builtInPhrases = false, longPhrases = false,
                uptime = { uptime }, now = ::calendar, coarse = CoarseWords.of({ data.wordIndex.find(it) }, emptyList()),
                learnTo = LearnTo(habits, Kinds.FULL),
            )
            return TableSession(
                table, c.options, pinyin, saved, Shared(table, c.shared, c.merged), language, { uptime },
                PhraseBook(CustomPhrases.parse(c.phrases)), ::calendar, lookUpMode, c.slips,
            )
        }

        private fun calendar(): Calendar = Calendar.getInstance(TimeZone.getTimeZone("UTC")).apply {
            clear()
            set(now[0], now[1] - 1, now[2], now[3], now[4], now[5])
        }

        private fun write(s: Snapshot) {
            val fields = listOf(
                esc(s.commit), esc(s.preedit), s.page, b(s.hasPreviousPage), b(s.hasNextPage), b(s.handled), b(s.predicting),
                s.total, s.first, b(s.actionable), esc(s.labels), s.syllablesId, s.deleteBefore, s.cursor, b(s.lookingUp),
                b(s.picked), s.spacePicks, b(s.spaceMarks), s.spacePicksIn,
            )
            out.append('=').append('\t').append(fields.joinToString("\t")).append('\n')
            list("c", s.candidates)
            list("h", s.hints)
            list("y", s.syllables)
            list("ys", s.syllablesSaid)
            for (r in s.readings) out.append("r").append(r.joinToString("") { "\t" + esc(it) }).append('\n')
            s.wordOffer?.let { o -> out.append("wo\t").append(o.id.toString()).append(o.words.joinToString("") { "\t" + esc(it.text) + "\t" + esc(it.code) }).append('\n') }
            if (s.preeditMarks.isNotEmpty()) out.append("pm").append(s.preeditMarks.joinToString("") { "\t${it.first}-${it.last}" }).append('\n')
            s.remembered?.let { out.append("rm\t").append(esc(it.text)).append('\t').append(esc(it.code)).append('\n') }
        }

        private fun list(tag: String, items: List<String>) {
            if (items.isEmpty()) return
            out.append(tag).append(items.joinToString("") { "\t" + esc(it) }).append('\n')
        }

        private fun q(vararg fields: Any?) {
            out.append("Q").append(fields.joinToString("") { "\t" + it }).append('\n')
        }

        private fun ask(f: List<String>) {
            val s = session!!
            (asks[f[0]] ?: error("no question ${f[0]}"))(s, f)
        }

        private val asks: Map<String, (TableSession, List<String>) -> Unit> = mapOf(
            "?cand" to { s, f -> s.candidates(f[1].toInt(), f[2].toInt()).forEach { q(esc(it.text), esc(it.hint), it.readings.joinToString(",", transform = ::esc)) } },
            "?offers" to { s, f -> q(s.offers(f[1].toInt()).sortedBy { it.bit }.joinToString(",") { it.name }) },
            "?why" to { s, f ->
                s.why(f[1].toInt()).let { w ->
                    q(*SessionDump.whyFields(w).toTypedArray())
                }
            },
            "?reading" to { s, f ->
                s.readingOf(f[1].toInt()).let { r ->
                    if (r == null) q("-") else q(r.joinToString("\t") { w -> esc(w.text) + ":" + w.word + ":" + w.syllables.joinToString(" ") { Syllables.spelling(it) } })
                }
            },
            "?scope" to { s, f -> q(s.blockScope(f[1].toInt())?.name ?: "-") },
            "?reread" to { s, _ -> s.reread().let { if (it == null) q("-") else write(it) } },
            "?handback" to { s, _ -> s.handBack().let { h -> q(esc(h.picked), esc(h.keys), h.record?.let { hex(LearnRecords.encode(it)) } ?: "-") } },
            "?passedon" to { s, _ -> s.passedOn() },
            "?reads" to { s, f -> q(b(s.reads(SessionDump.unesc(f[1])[0]))) },
            "?ends" to { s, f -> q(b(s.endsInput(SessionDump.unesc(f[1])[0]))) },
            "?props" to { s, _ -> q(b(s.takesEveryCharacter), b(s.picksByDigit), b(s.rereads), b(s.learning)) },
            "?heldback" to { s, f -> s.heldBack(SessionDump.unesc(f[1])) },
            "?saved" to { _, _ -> q(saved!!.all().joinToString(",") { (c, t) -> esc(c) + ":" + esc(t) }) },
            "?state" to { _, _ -> log.state.let { st -> q(st.version, st.tableWordsVersion, st.tableBlocksVersion, st.pins.size, st.tableWords.size) } },
            "?told" to { _, _ ->
                q(told.joinToString(",", transform = ::esc))
                told.clear()
            },
        )

        private fun esc(s: String) = SessionDump.esc(s)

        private fun b(v: Boolean) = if (v) "1" else "0"

        private fun hex(bytes: ByteArray) = bytes.joinToString("") { "%02x".format(it) }
    }
}
