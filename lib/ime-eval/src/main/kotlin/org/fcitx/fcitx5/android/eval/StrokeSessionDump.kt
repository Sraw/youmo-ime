/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.data.CodeTable
import org.fcitx.fcitx5.android.engine.data.NgramModel.Companion.NO_WORD
import org.fcitx.fcitx5.android.engine.data.PinyinData
import org.fcitx.fcitx5.android.engine.lattice.CoarseWords
import org.fcitx.fcitx5.android.engine.lattice.Predictor
import org.fcitx.fcitx5.android.engine.lattice.TextWords
import org.fcitx.fcitx5.android.engine.learn.Code
import org.fcitx.fcitx5.android.engine.learn.Kinds
import org.fcitx.fcitx5.android.engine.learn.LearnClock
import org.fcitx.fcitx5.android.engine.learn.LearnLog
import org.fcitx.fcitx5.android.engine.learn.LearnRecords
import org.fcitx.fcitx5.android.engine.learn.LogHabits
import org.fcitx.fcitx5.android.engine.learn.Words
import org.fcitx.fcitx5.android.engine.learn.control.BlockScope
import org.fcitx.fcitx5.android.engine.phrase.CharInfo
import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import org.fcitx.fcitx5.android.engine.session.Action
import org.fcitx.fcitx5.android.engine.session.Choice
import org.fcitx.fcitx5.android.engine.session.Offer
import org.fcitx.fcitx5.android.engine.session.Session
import org.fcitx.fcitx5.android.engine.session.Snapshot
import org.fcitx.fcitx5.android.engine.stroke.StrokeFilter
import org.fcitx.fcitx5.android.engine.stroke.StrokeIndex
import org.fcitx.fcitx5.android.engine.stroke.StrokeKeys
import org.fcitx.fcitx5.android.engine.stroke.StrokeLookup
import org.fcitx.fcitx5.android.engine.stroke.StrokeSession
import org.fcitx.fcitx5.android.engine.stroke.StrokeWords
import org.fcitx.fcitx5.android.engine.stroke.Strokes
import org.fcitx.fcitx5.android.engine.table.TableLanguage
import org.fcitx.fcitx5.android.engine.user.HabitCounts
import org.fcitx.fcitx5.android.engine.user.UserModel

/**
 * The 笔画 sessions driven by a script, in [SessionDump]'s format (whose doc gives the actions, questions and
 * snapshot lines): lib/engine-rs's `youmo-engine stroke-session-dump` writes the same for the Rust sessions, held
 * to this byte for byte (specs/rust-engine.md). Made as the app makes them (SessionFactory: a table's language under
 * [StrokeLookup.BLOCK_TABLE]), over one user model and learning record.
 *
 * Settings, echoed, for the next `@new`: `@page` a number, `@order` (调频), `@offer` (记住逐字打出的词),
 * `@spacepicks`, `@prediction`, `@user`, `@block`, `@mainland`, `@strokes` (the strokes' data at all) with
 * `on`/`off`; `@held` characters 生僻字屏蔽 holds back (`-` none), `@coarse` a comma list or `-`; `@wrap` `-`, `filter`
 * (笔画筛选 over the 笔画 session, with `@singles` and `@lookahead` numbers) or `lookup` (笔画查字 over [Typed], with
 * `@key` its key and `@lookupblock` on/off). `@new`, `@learning`, `@uptime` and `@at` as [SessionDump]'s. One more
 * question: `?habit keys text`, what the record says of [text] under the strokes [keys]: its uses, the pin there,
 * whether blocked there, whether anything of it is known; `?unblock keys text` lets [text] show under [keys] again
 * (a block undone, as 撤销 does it). [StrokeSessionScript] makes scripts for it.
 */
internal class StrokeSessionDump(private val data: PinyinData, table: CodeTable, private val charInfo: CharInfo?) {
    val strokes = Strokes(table) { c -> data.wordIndex.find(c).let { if (it < 0) Float.NEGATIVE_INFINITY else data.model.score(it) } }
    private val words = StrokeWords.of(strokes, data).also { it.build() }
    private val textWords = TextWords(data.model, data.wordIndex)
    private val indexes = listOf(true, false).associateWith { on ->
        StrokeIndex(strokes) { c, pattern, whole -> if (on) charInfo?.orderMatches(c, pattern, StrokeKeys.WILDCARD, whole) else null }
    }

    private val clock = object : LearnClock {
        var at = 1_765_000_000_000L
        override fun now() = at
        override fun offset(at: Long) = 8 * 3_600_000
    }
    private val model = UserModel(data.dictionary, data.vocabulary, index = data.wordIndex)
    private val log = LearnLog(null, clock).apply { open() }
    private val habits = LogHabits({ log })
    private val counts = HabitCounts(model).also { it.attach(log.state) }
    private val kind = Kinds.table(StrokeLookup.BLOCK_TABLE)

    private val flags = HashMap<String, Boolean>().apply {
        for (on in listOf("order", "offer", "prediction", "user", "block", "mainland", "strokes", "lookupblock")) put(on, true)
        put("spacepicks", false)
    }
    private var page = 5
    private var held: Set<String> = emptySet()
    private var coarse: List<String> = emptyList()
    private var wrap = "-"
    private var singles = StrokeFilter.SINGLES
    private var lookAhead = StrokeFilter.LOOK_AHEAD
    private var key = StrokeLookup.KEY
    private var uptime = 0L
    private var session: Session? = null

    init {
        log.listener = { counts.apply(log.state, it) }
    }

    fun run(script: Sequence<String>, out: Appendable) {
        for (raw in script) line(raw, out)
    }

    private fun on(name: String) = flags.getValue(name)

    /** One line of a script, its lines into [out]. */
    fun line(raw: String, out: Appendable) {
        if (raw.isBlank()) return
        val f = raw.split('\t')
        when {
            raw.startsWith('@') -> {
                out.append(raw).append('\n')
                set(f[0].substring(1), f.getOrElse(1) { "" })
            }
            raw.startsWith('?') -> {
                out.append(raw).append('\n')
                ask(f, out)
            }
            else -> {
                out.append('>').append(raw).append('\n')
                write(session!!.apply(SessionDump.action(f)), out)
            }
        }
    }

    private fun set(name: String, arg: String) {
        fun list() = if (arg == "-" || arg.isEmpty()) emptyList() else arg.split(',').map(SessionDump::unesc)
        when (name) {
            "new" -> session = make()
            "learning" -> session!!.learning = arg == "on"
            "uptime" -> uptime = arg.toLong()
            "at" -> clock.at = arg.toLong()
            "page" -> page = arg.toInt()
            "held" -> held = list().toSet()
            "coarse" -> coarse = list()
            "wrap" -> wrap = arg
            "singles" -> singles = arg.toInt()
            "lookahead" -> lookAhead = arg.toInt()
            "key" -> key = SessionDump.unesc(arg)[0]
            else -> {
                require(name in flags) { "no setting @$name" }
                flags[name] = arg == "on"
            }
        }
    }

    private fun make(): Session {
        val user = model.takeIf { on("user") }
        val readings = Predictor(data.model, data.vocabulary, data.dictionary, user, coarse = CoarseWords.of({ data.wordIndex.find(it) }, coarse))
        // without the user's readings: what learning does to those is the session's, not this stand-in's
        val plain = Predictor(data.model, data.vocabulary, data.dictionary)
        val held = held
        val language = TableLanguage(
            textWords, user,
            reading = { t -> data.wordIndex.find(t).takeIf { it != NO_WORD }?.let(readings::reading) },
            predictor = readings.takeIf { on("prediction") },
            // the session's user model only: one it does not hold is not its to block in
            block = if (on("block") && user != null) { e -> model.block(e) } else null,
            forgotten = { habits.forget(it) },
            habits = habits,
            kind = kind,
            held = { it in held },
        )
        val options = StrokeSession.Options(page, orderByUse = on("order"), offerWords = on("offer"), spacePicksPrediction = on("spacepicks"))
        val (index, byParts) = if (on("strokes")) indexes.getValue(on("mainland")) to words else null to null
        val stroke = StrokeSession(index, byParts, language, options, readingOf = { pinyinOf(plain, it) }, now = { uptime })
        val shown = strokes.takeIf { on("strokes") }
        return when (wrap) {
            "filter" -> {
                val orders = charInfo?.takeIf { on("mainland") }
                StrokeFilter(stroke, { shown }, page, lookAhead = lookAhead, singles = singles) { cp, d -> orders?.orderStartsWith(cp, d) }
            }
            "lookup" -> StrokeLookup(
                Typed(), { shown }, reading = { pinyinOf(plain, it).orEmpty() }, page, blocked = { it in held },
                blockedUnder = { s -> habits.blockedUnder(Code(kind, s)) },
                blockUnder = if (on("lookupblock")) { s, t -> habits.blockUnder(Code(kind, s), t, on = true) } else null,
                key = key,
            )
            else -> stroke
        }
    }

    // each character's likeliest reading, apostrophed (zhong'guo): a made-up stand-in for the pack's readings
    private fun pinyinOf(readings: Predictor, text: String): String? {
        if (text.isEmpty()) return null
        return text.map { c ->
            val id = data.wordIndex.find(c.toString())
            val r = if (id == NO_WORD) null else readings.reading(id)
            Syllables.spelling(r?.firstOrNull() ?: return null)
        }.joinToString("'")
    }

    private fun write(s: Snapshot, out: Appendable) {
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
        s.remembered?.let { out.append("rm\t").append(esc(it.text)).append('\t').append(esc(it.code)).append('\n') }
    }

    private fun list(out: Appendable, tag: String, items: List<String>) {
        if (items.isEmpty()) return
        out.append(tag).append(items.joinToString("") { "\t" + esc(it) }).append('\n')
    }

    private fun q(out: Appendable, vararg fields: Any?) {
        out.append("Q").append(fields.joinToString("") { "\t" + it }).append('\n')
    }

    private fun ask(f: List<String>, out: Appendable) {
        val s = session!!
        (asks[f[0]] ?: error("no question ${f[0]}"))(s, f, out)
    }

    private val asks: Map<String, (Session, List<String>, Appendable) -> Unit> = mapOf(
        "?cand" to { s, f, out -> s.candidates(f[1].toInt(), f[2].toInt()).forEach { q(out, esc(it.text), esc(it.hint), it.readings.joinToString(",", transform = ::esc)) } },
        "?offers" to { s, f, out -> q(out, s.offers(f[1].toInt()).sortedBy { it.bit }.joinToString(",") { it.name }) },
        "?why" to { s, f, out ->
            s.why(f[1].toInt()).let { w ->
                q(out, *SessionDump.whyFields(w).toTypedArray())
            }
        },
        "?reading" to { s, f, out ->
            s.readingOf(f[1].toInt()).let { r ->
                if (r == null) q(out, "-") else q(out, r.joinToString("\t") { w -> esc(w.text) + ":" + w.word + ":" + w.syllables.joinToString(" ") { Syllables.spelling(it) } })
            }
        },
        "?lookedup" to { s, f, out -> q(out, s.lookedUp(f[1].toInt())?.let(::esc) ?: "-") },
        "?scope" to { s, f, out -> q(out, s.blockScope(f[1].toInt())?.name ?: "-") },
        "?last" to { s, _, out -> q(out, s.lastCommit?.let { hex(LearnRecords.encode(it)) } ?: "-") },
        "?reread" to { s, _, out -> s.reread().let { if (it == null) q(out, "-") else write(it, out) } },
        "?handback" to { s, _, out -> s.handBack().let { h -> q(out, esc(h.picked), esc(h.keys), h.record?.let { hex(LearnRecords.encode(it)) } ?: "-") } },
        "?passedon" to { s, _, _ -> s.passedOn() },
        "?reads" to { s, f, out -> q(out, b(s.reads(SessionDump.unesc(f[1])[0]))) },
        "?ends" to { s, f, out -> q(out, b(s.endsInput(SessionDump.unesc(f[1])[0]))) },
        "?typed" to { s, f, _ -> s.typed(SessionDump.unesc(f.getOrElse(1) { "" })) },
        "?props" to { s, _, out -> q(out, b(s.takesEveryCharacter), b(s.picksByDigit), b(s.rereads), b(s.learning)) },
        "?unblock" to { _, f, _ -> habits.blockUnder(Code(kind, f[1]), SessionDump.unesc(f[2]), on = false) },
        "?habit" to { _, f, out ->
            val code = Code(kind, f[1])
            val text = SessionDump.unesc(f[2])
            q(out, habits.uses(code, Words.of(text)), habits.pinned(code)?.text?.let(::esc) ?: "-", b(text in habits.blockedUnder(code)), b(habits.knows(text)))
        },
    )

    /**
     * A stand-in pinyin under 笔画查字: letters typed as they are (`;` too once one is), its candidates the text, its
     * upper case and it twice; the text a context last went on from as its [Snapshot.labels], a step as its cursor.
     */
    private class Typed : Session {
        private val typed = StringBuilder()
        private var cursor = 0
        private var after = ""
        override var learning = true

        override fun reads(c: Char) = c in 'a'..'z' || c == ';' && typed.isNotEmpty()

        private fun shown() = if (typed.isEmpty()) emptyList() else typed.toString().let { listOf(it, it.uppercase(), it + it) }

        override fun apply(action: Action): Snapshot = when (action) {
            is Action.Key -> if (reads(action.char)) {
                typed.append(action.char)
                cursor = typed.length
                snapshot()
            } else {
                done(typed.toString(), handled = false)
            }
            Action.Backspace -> if (typed.isEmpty()) snapshot(handled = false) else {
                typed.setLength(typed.length - 1)
                cursor = typed.length
                snapshot()
            }
            is Action.Select -> pick(action.index)
            is Action.Pick -> pick(action.index)
            Action.CommitRaw -> done(typed.toString())
            Action.Reset -> done("")
            is Action.Context -> {
                after = action.before
                done("")
            }
            is Action.Step -> {
                cursor = action.applyTo(cursor, typed.length)
                snapshot()
            }
            else -> snapshot()
        }

        private fun pick(i: Int): Snapshot = shown().getOrNull(i)?.let { done(it) } ?: snapshot()

        private fun done(commit: String, handled: Boolean = true): Snapshot {
            typed.setLength(0)
            cursor = 0
            return snapshot(commit, handled)
        }

        private fun snapshot(commit: String = "", handled: Boolean = true): Snapshot {
            val all = shown()
            return Snapshot(
                commit, typed.toString(), all, 0, hasPreviousPage = false, hasNextPage = false, handled = handled, predicting = false,
                cursor = if (cursor < typed.length) cursor else -1, labels = after,
            )
        }

        override fun candidates(from: Int, count: Int): List<Choice> {
            val all = shown()
            return all.subList(minOf(from, all.size), minOf(from + count, all.size)).map { Choice(it) }
        }

        override fun offers(index: Int): Set<Offer> = if (index in shown().indices) setOf(Offer.FORGET) else emptySet()

        override fun blockScope(index: Int): BlockScope? = if (index in shown().indices) BlockScope.EVERYWHERE else null
    }

    private companion object {
        fun esc(s: String) = SessionDump.esc(s)

        fun b(v: Boolean) = if (v) "1" else "0"

        fun hex(bytes: ByteArray) = bytes.joinToString("") { "%02x".format(it) }
    }
}
