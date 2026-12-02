/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.data.PinyinData
import org.fcitx.fcitx5.android.engine.handwriting.HandwritingDecoder
import org.fcitx.fcitx5.android.engine.handwriting.HandwritingSession
import org.fcitx.fcitx5.android.engine.handwriting.InkOver
import org.fcitx.fcitx5.android.engine.handwriting.InkReading
import org.fcitx.fcitx5.android.engine.lattice.CoarseWords
import org.fcitx.fcitx5.android.engine.lattice.Predictor
import org.fcitx.fcitx5.android.engine.lattice.TextWords
import org.fcitx.fcitx5.android.engine.lattice.WordScorer
import org.fcitx.fcitx5.android.engine.learn.LearnClock
import org.fcitx.fcitx5.android.engine.learn.LearnLog
import org.fcitx.fcitx5.android.engine.learn.LogHabits
import org.fcitx.fcitx5.android.engine.rerank.SentencePicker
import org.fcitx.fcitx5.android.engine.session.Action
import org.fcitx.fcitx5.android.engine.session.Session
import org.fcitx.fcitx5.android.engine.user.HabitCounts
import org.fcitx.fcitx5.android.engine.user.UserModel
import org.fcitx.fcitx5.android.engine.user.UserScorer
import org.fcitx.fcitx5.android.engine.user.WordLists

/**
 * A [HandwritingSession], alone or under an [InkOver] over a [StandInSession], driven by a script in [SessionDump]'s
 * format: lib/engine-rs's `youmo-engine handwriting-session-dump` writes the same for the Rust one. The recognizer's
 * readings come in the Ink actions (`ink piece text score ...`, `ink piece -` an empty reading).
 *
 * Settings, echoed, for the next `@new`: `@over on|off` (under an InkOver), `@decoder`, `@prediction`, `@user`,
 * `@block` `on|off`, `@page n`, `@held` and `@coarse` words or `-`, `@picker n|-` (a sentence picker putting the
 * nth first), `@ended n`, and the stand-in's `@predict` and `@words code` words or `-`; at once: `@new`,
 * `@learning on|off`, `@at` ms, `@undo` (the learning record's last commit), `@unblock word pinyin`. `?hold piece
 * [text score]...` hands a reading over without an action, `?pieces` answers the handwriting's ended and latest
 * piece, `?inking` InkOver's state, `?end` its endInput; the other questions are [SessionDump]'s. The action `field n
 * flags` is the host's context: the field's text so far (each snapshot's commit put in) with its last n characters
 * deleted, [SessionDump]'s context flags and `h`. What the stand-in, the picker and the hooks were told follows each
 * step as `e` lines.
 */
internal object HandwritingSessionDump {
    fun run(data: PinyinData, script: Sequence<String>, out: Appendable) {
        val r = Runner(data, out)
        for (line in script) r.line(line)
    }

    fun action(f: List<String>): Action = if (f[0] == "ink" && f.getOrNull(2) == "-") Action.Ink(f[1].toInt(), InkReading.NONE) else SessionDump.action(f)

    private class Config {
        val flags = hashMapOf("over" to false, "decoder" to true, "prediction" to true, "user" to true, "block" to true)
        var page = HandwritingSession.DEFAULT_PAGE_SIZE
        var held: Set<String> = emptySet()
        var coarse: List<String> = emptyList()
        var picker: Int? = null
        var ended = HandwritingSession.NO_PIECE
        var predict: List<String> = emptyList()
        val words = HashMap<String, List<String>>()

        fun on(name: String) = flags.getValue(name)

        // as at @new: an InkOver makes its handwriting later
        fun copy() = Config().also { c ->
            c.flags.putAll(flags)
            c.page = page
            c.held = held
            c.coarse = coarse
            c.picker = picker
            c.ended = ended
            c.predict = predict
            c.words.putAll(words)
        }

        fun set(name: String, f: List<String>) {
            val arg = f.getOrElse(1) { "" }
            fun list(s: String) = if (s == "-" || s.isEmpty()) emptyList() else s.split(',').map(SessionDump::unesc)
            when (name) {
                "page" -> page = arg.toInt()
                "held" -> held = list(arg).toSet()
                "coarse" -> coarse = list(arg)
                "picker" -> picker = arg.takeIf { it != "-" }?.toInt()
                "ended" -> ended = arg.toInt()
                "predict" -> predict = list(arg)
                "words" -> words[SessionDump.unesc(arg)] = list(f.getOrElse(2) { "-" })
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

    private class Runner(private val data: PinyinData, private val out: Appendable) {
        private val config = Config()
        private val clock = Clock()
        private val model = UserModel(data.dictionary, data.vocabulary, index = data.wordIndex)
        private val log = LearnLog(null, clock).apply { open() }
        private val habits = LogHabits({ log })
        private val counts = HabitCounts(model).also { it.attach(log.state) }
        private val events = ArrayList<String>()
        private val readings = Predictor.charReadingsOf(data.dictionary, data.vocabulary)
        private val spelled by lazy { StandInSession.spelled(data) }
        private var session: Session? = null
        private var field = ""

        init {
            log.listener = { counts.apply(log.state, it) }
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
                        "undo" -> events += "undo\t${SessionDump.b(log.undo(log.state.nextSeq - 1))}"
                        "unblock" -> WordLists.entry(SessionDump.unesc(f[1]), f[2])?.let { model.unblock(it); events += "unblocked" }
                        else -> config.set(name, f)
                    }
                }
                raw.startsWith('?') -> {
                    out.append(raw).append('\n')
                    ask(f)
                }
                else -> {
                    out.append('>').append(raw).append('\n')
                    val s = session!!.apply(if (f[0] == "field") host(f) else action(f))
                    field = field.dropLast(minOf(field.length, s.deleteBefore)) + s.commit
                    SessionDump.write(s, out)
                }
            }
            for (e in events) out.append("e\t").append(e).append('\n')
            events.clear()
        }

        private fun host(f: List<String>): Action {
            val n = minOf(f[1].toInt(), field.codePointCount(0, field.length))
            field = field.substring(0, field.offsetByCodePoints(field.length, -n))
            return SessionDump.action(listOf("context", SessionDump.esc(field), "h" + f.getOrElse(2) { "" }.replace("-", "")))
        }

        private fun handwriting(c: Config): HandwritingSession {
            val user = model.takeIf { c.on("user") }
            val held = c.held
            val coarse = CoarseWords.of({ data.wordIndex.find(it) }, c.coarse)
            val scorer = if (user != null) UserScorer(data.model, user) else WordScorer.of(data.model)
            val decoder = if (c.on("decoder")) HandwritingDecoder(data.dictionary, data.vocabulary, data.wordIndex, scorer, { readings }, user, coarse, held = { it in held }) else null
            val predictor = if (c.on("prediction")) Predictor(data.model, data.vocabulary, data.dictionary, user, coarse = coarse, charReadings = { readings }) else null
            val picker = c.picker?.let { n ->
                SentencePicker { context, read, _ -> n.also { events += "picker\t${SessionDump.esc(context)}\t${read.size}" } }
            }
            return HandwritingSession(
                decoder, TextWords(data.model, data.wordIndex), c.page, user, predictor, picker,
                block = if (c.on("block")) { e -> events += "block\t${SessionDump.esc(e.text)}\t${SessionDump.b(model.block(e))}" } else null,
                forgotten = { events += "forgot\t${SessionDump.esc(it)}"; habits.forget(it) },
                ended = c.ended,
                habits = habits,
            )
        }

        private fun make(): Session {
            val c = config.copy()
            if (!c.on("over")) return handwriting(c)
            val options = StandInSession.Options(c.page, predict = c.predict)
            val source = { input: String -> c.words[input]?.map { it to "" } ?: spelled[input.replace("'", "")].orEmpty() }
            return InkOver(StandInSession(source, options, events) { _, _, _, _ -> }) { handwriting(c) }
        }

        private fun written(): HandwritingSession? = when (val s = session) {
            is HandwritingSession -> s
            is InkOver -> s.handwritingMade
            else -> null
        }

        private fun ask(f: List<String>) {
            val s = session!!
            fun q(vararg fields: Any?) {
                out.append("Q").append(fields.joinToString("") { "\t" + it }).append('\n')
            }
            when (f[0]) {
                "?hold" -> written()?.hold(action(listOf("ink") + f.drop(1)) as Action.Ink)
                "?pieces" -> written().let { q(it?.ended ?: "-", it?.latestPiece ?: "-") }
                "?inking" -> q(SessionDump.b((s as InkOver).inking))
                "?end" -> SessionDump.write((s as InkOver).endInput(), out)
                else -> check(SessionQuestions.ask(s, f, out)) { "no question ${f[0]}" }
            }
        }
    }
}
