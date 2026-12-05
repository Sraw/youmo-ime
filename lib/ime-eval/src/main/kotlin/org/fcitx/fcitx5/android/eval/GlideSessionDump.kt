/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.data.NgramModel.Companion.NO_WORD
import org.fcitx.fcitx5.android.engine.data.PinyinData
import org.fcitx.fcitx5.android.engine.glide.Glide
import org.fcitx.fcitx5.android.engine.glide.GlideLayout
import org.fcitx.fcitx5.android.engine.glide.GlideSession
import org.fcitx.fcitx5.android.engine.glide.PinyinGlide
import org.fcitx.fcitx5.android.engine.glide.TableGlide
import org.fcitx.fcitx5.android.engine.lattice.TextWords
import org.fcitx.fcitx5.android.engine.learn.Code
import org.fcitx.fcitx5.android.engine.learn.Kinds
import org.fcitx.fcitx5.android.engine.learn.LearnClock
import org.fcitx.fcitx5.android.engine.learn.LearnLog
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.Commit
import org.fcitx.fcitx5.android.engine.learn.LearnRecords
import org.fcitx.fcitx5.android.engine.learn.LogHabits
import org.fcitx.fcitx5.android.engine.learn.Row
import org.fcitx.fcitx5.android.engine.learn.Words
import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import org.fcitx.fcitx5.android.engine.session.Action
import org.fcitx.fcitx5.android.engine.session.Session
import org.fcitx.fcitx5.android.engine.table.TableDictionary
import org.fcitx.fcitx5.android.engine.user.HabitCounts
import org.fcitx.fcitx5.android.engine.user.UserModel
import org.fcitx.fcitx5.android.engine.user.UserScorer
import org.fcitx.fcitx5.android.engine.user.WordLists

/**
 * A [GlideSession] over a [StandInSession] driven by a script, in [SessionDump]'s format: lib/engine-rs's
 * `youmo-engine glide-session-dump` writes the same for the Rust one. The glides are read by a real [PinyinGlide]
 * or [TableGlide] over the user's model and learning record; picks of the stand-in are learned there.
 *
 * Settings, echoed, for the next `@new`: `@mode pinyin|table`, `@spelling full|<双拼 scheme>`, `@readings n`,
 * `@between key c|pick n`, `@typed key|letter`, `@withheld` words or `-`, `@blockother on|off`, `@user on|off` (the
 * glide reads the user's model), `@page n`, `@hints`, `@labels`, `@total` (`off`: unknown) `on|off`, `@predict` and
 * `@words code` words or `-`; at once: `@new`, `@learning on|off`, `@at` ms, `@undo` (the last pick learned),
 * `@block word pinyin`. A glide's keys `@` are the QWERTY letters. `?read path @ shift caps` answers the readings
 * a glide reads (score bits in hex); the other questions are [SessionDump]'s. What the stand-in and the hooks were
 * told follows each step as `e` lines.
 */
internal object GlideSessionDump {
    fun run(data: PinyinData, table: TableDictionary?, tableName: String, script: Sequence<String>, out: Appendable) {
        val r = Runner(data, table, tableName, out)
        for (line in script) r.line(line)
    }

    /** The QWERTY letters as a glide's keys. */
    val QWERTY = GlideLayout(('a'..'z').map { it to GlideLayout.QWERTY.centre(it) })

    /** [f]'s action, a glide's keys `@` the QWERTY letters. */
    fun action(f: List<String>): Action {
        if (f[0] != "glide" || f.getOrNull(2) != "@") return SessionDump.action(f)
        val a = SessionDump.action(f.toMutableList().also { it[2] = "a:0,0" }) as Action.Glide
        val g = a.glide!!
        return Action.Glide(Glide(g.path, QWERTY, g.shift, g.capsLock), a.readings)
    }

    private class Config {
        var table = false
        var spelling: String? = null
        var readings = GlideSession.READINGS
        var between: Action? = null
        var letters = false
        var withheld: Set<String> = emptySet()
        var blockOther = true
        var user = true
        var page = 5
        var hints = false
        var labels = false
        var total = true
        var predict: List<String> = emptyList()
        val words = HashMap<String, List<String>>()

        fun set(name: String, f: List<String>) {
            val arg = f.getOrElse(1) { "" }
            fun list(s: String) = if (s == "-" || s.isEmpty()) emptyList() else s.split(',').map(SessionDump::unesc)
            when (name) {
                "mode" -> table = arg == "table"
                "spelling" -> spelling = arg.takeIf { it != "full" }
                "readings" -> readings = arg.toInt()
                "between" -> between = if (arg == "pick") Action.Pick(f[2].toInt()) else Action.Key(SessionDump.unesc(f[2])[0])
                "typed" -> letters = arg == "letter"
                "withheld" -> withheld = list(arg).toSet()
                "blockother" -> blockOther = arg == "on"
                "user" -> user = arg == "on"
                "page" -> page = arg.toInt()
                "hints" -> hints = arg == "on"
                "labels" -> labels = arg == "on"
                "total" -> total = arg == "on"
                "predict" -> predict = list(arg)
                "words" -> words[SessionDump.unesc(arg)] = list(f.getOrElse(2) { "-" })
                else -> error("no setting @$name")
            }
        }
    }

    private class Clock : LearnClock {
        var at = 1_765_000_000_000L
        override fun now() = at
        override fun offset(at: Long) = 8 * 3_600_000
    }

    private class Runner(private val data: PinyinData, private val table: TableDictionary?, tableName: String, private val out: Appendable) {
        private val config = Config()
        private val clock = Clock()
        private val model = UserModel(data.dictionary, data.vocabulary, index = data.wordIndex)
        private val log = LearnLog(null, clock).apply { open() }
        private val habits = LogHabits({ log })
        private val counts = HabitCounts(model).also { it.attach(log.state) }
        private val events = ArrayList<String>()
        private val commits = ArrayList<Commit>()
        private val spelled by lazy { StandInSession.spelled(data) }
        private val words = TextWords(data.model, data.wordIndex)
        private val tableKind = Kinds.table(tableName)
        private var session: GlideSession? = null

        // as at @new
        private var userOn = true
        private var kind = Kinds.FULL

        // kept across sessions, as the app keeps its decoders
        private val pinyinGlide = PinyinGlide(data, user = ::glideUser)
        private val tableGlide = table?.let { t ->
            TableGlide(
                t, { text -> words.logProb(text) }, PinyinGlide.WEIGHTS,
                version = { if (userOn) model.changes.toLong() to log.state.tableBlocksVersion else null },
                learned = { text -> userOn && model.typed(text) },
                blocked = { code, text -> text in habits.blockedUnder(Code(tableKind, code)) },
            )
        }

        init {
            log.listener = { counts.apply(log.state, it) }
        }

        private fun glideUser(): PinyinGlide.User {
            if (!userOn) return PinyinGlide.User.NONE
            val scorer = UserScorer(data.model, model)
            val context = scorer.context(NO_WORD, NO_WORD)
            return PinyinGlide.User(model.changes, { word -> scorer.scoreAfter(context, word) }, model, { word -> model.count(word) > 0f }, model::blocked)
        }

        fun line(raw: String) {
            if (raw.isBlank()) return
            val f = raw.split('\t')
            when {
                raw.startsWith('@') -> {
                    out.append(raw).append('\n')
                    when (val name = f[0].substring(1)) {
                        "new" -> session = make()
                        "learning" -> session!!.learning = f[1] == "on"
                        "at" -> clock.at = f[1].toLong()
                        "undo" -> commits.removeLastOrNull()?.let { events += "undo\t${SessionDump.b(habits.undo(it))}" }
                        "block" -> WordLists.entry(SessionDump.unesc(f[1]), f[2])?.let { events += "block\t${SessionDump.b(model.block(it))}" }
                        else -> config.set(name, f)
                    }
                }
                raw.startsWith('?') -> {
                    out.append(raw).append('\n')
                    ask(f)
                }
                else -> {
                    out.append('>').append(raw).append('\n')
                    SessionDump.write(session!!.apply(action(f)), out)
                }
            }
            for (e in events) out.append("e\t").append(e).append('\n')
            events.clear()
        }

        private fun learned(input: String, text: String, reading: String, first: String) {
            val row = Row(Row.PICK or Row.WHOLE, Code(kind, input), "", Words.of(text, reading), 'A', Row.DICTIONARY, first)
            habits.record(listOf(row))?.let { commits += it }
        }

        private fun make(): GlideSession {
            val c = config
            userOn = c.user
            kind = when {
                c.table -> tableKind
                c.spelling != null -> Kinds.shuangpin(c.spelling!!)
                else -> Kinds.FULL
            }
            val options = StandInSession.Options(c.page, c.hints, c.labels, !c.total, c.predict)
            val words = HashMap(c.words)
            val coded = table.takeIf { c.table }
            val source = { input: String ->
                words[input]?.map { it to "" } ?: coded?.let { StandInSession.coded(it, input) } ?: spelled[input.replace("'", "")].orEmpty()
            }
            val inner = StandInSession(source, options, events, ::learned)
            val spelling = c.spelling?.let { PinyinGlide.Spelling.shuangpin(SessionDump.scheme(it)) } ?: PinyinGlide.Spelling.FULL
            val withheld = c.withheld
            val table = c.table
            val blockOther: ((org.fcitx.fcitx5.android.engine.glide.GlideReading) -> (() -> Unit)?)? = when {
                !c.blockOther -> null
                table -> { r -> { events += "blockunder\t${SessionDump.esc(r.keys)}\t${SessionDump.esc(r.word)}"; habits.blockUnder(Code(tableKind, r.keys), r.word, on = true) } }
                else -> { r -> WordLists.entry(r.word, r.pinyin)?.let { e -> { events += "blockother\t${SessionDump.esc(r.word)}\t${SessionDump.b(model.block(e))}" } } }
            }
            return GlideSession(
                inner,
                c.between ?: if (table) Action.Pick(0) else Action.Key(PinyinGlide.SEPARATOR),
                blocked = { it in withheld },
                typed = if (c.letters) { ch -> if (ch == PinyinGlide.SEPARATOR) Action.Key(ch, glided = true) else Action.Letter(ch, glided = true) } else { ch -> Action.Key(ch, glided = true) },
                readings = c.readings,
                heldBack = { r, first -> events += "held\t${SessionDump.esc(r.word)}\t${SessionDump.esc(r.pinyin)}\t${SessionDump.esc(first())}" },
                blockOther = blockOther,
            ) { g, n -> if (table) tableGlide!!.decode(g.path, g.layout, n) else pinyinGlide.decode(g.path, g.layout, n, spelling) }
        }

        private fun ask(f: List<String>) {
            val s = session!!
            if (f[0] == "?read") {
                val a = action(listOf("glide") + f.drop(1)) as Action.Glide
                for (r in s.read(a.glide!!).readings.orEmpty()) {
                    q(SessionDump.esc(r.keys), SessionDump.esc(r.word), "%08x".format(java.lang.Float.floatToRawIntBits(r.score)), SessionDump.esc(r.pinyin))
                }
                return
            }
            check(SessionQuestions.ask(s, f, out)) { "no question ${f[0]}" }
        }

        private fun q(vararg fields: Any?) {
            out.append("Q").append(fields.joinToString("") { "\t" + it }).append('\n')
        }
    }
}

/** The questions every wrapping session's dump answers, as [SessionDump] answers them. */
internal object SessionQuestions {
    fun ask(s: Session, f: List<String>, out: Appendable): Boolean {
        val act = ASKS[f[0]] ?: return false
        act(s, f, out)
        return true
    }

    private fun q(out: Appendable, vararg fields: Any?) {
        out.append("Q").append(fields.joinToString("") { "\t" + it }).append('\n')
    }

    private fun esc(s: String) = SessionDump.esc(s)

    private val ASKS: Map<String, (Session, List<String>, Appendable) -> Unit> = mapOf(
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
        "?last" to { s, _, out -> q(out, s.lastCommit?.let { SessionDump.hex(LearnRecords.encode(it)) } ?: "-") },
        "?reread" to { s, _, out -> s.reread().let { if (it == null) q(out, "-") else SessionDump.write(it, out) } },
        "?handback" to { s, _, out -> s.handBack().let { h -> q(out, esc(h.picked), esc(h.keys), h.record?.let { SessionDump.hex(LearnRecords.encode(it)) } ?: "-") } },
        "?passedon" to { s, _, _ -> s.passedOn() },
        "?reads" to { s, f, out -> q(out, SessionDump.b(s.reads(SessionDump.unesc(f[1])[0]))) },
        "?ends" to { s, f, out -> q(out, SessionDump.b(s.endsInput(SessionDump.unesc(f[1])[0]))) },
        "?typed" to { s, f, _ -> s.typed(SessionDump.unesc(f.getOrElse(1) { "" })) },
        "?props" to { s, _, out -> q(out, SessionDump.b(s.takesEveryCharacter), SessionDump.b(s.picksByDigit), SessionDump.b(s.rereads), SessionDump.b(s.learning)) },
    )
}
