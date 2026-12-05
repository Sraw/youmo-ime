/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.english.EnglishBlocks
import org.fcitx.fcitx5.android.engine.english.EnglishData
import org.fcitx.fcitx5.android.engine.english.EnglishPhrases
import org.fcitx.fcitx5.android.engine.english.EnglishSession
import org.fcitx.fcitx5.android.engine.english.EnglishUser
import org.fcitx.fcitx5.android.engine.learn.LearnClock
import org.fcitx.fcitx5.android.engine.learn.LearnLog
import org.fcitx.fcitx5.android.engine.phrase.CustomPhrases
import org.fcitx.fcitx5.android.engine.phrase.PhraseBook
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.eval.SessionDump.action
import org.fcitx.fcitx5.android.eval.SessionDump.esc
import org.fcitx.fcitx5.android.eval.SessionDump.unesc
import org.fcitx.fcitx5.android.eval.SessionDump.write
import java.util.Calendar
import java.util.TimeZone

/**
 * An English session driven by a script, in [SessionDump]'s format: lib/engine-rs's `youmo-engine
 * english-session-dump` writes the same for the Rust session, held to this byte for byte.
 *
 * Settings for the next `@new`: `@keys` (`-`, `nine`, `nine:<groups>`), `@page` a number, `@coarse` a comma list or
 * `-`, `@phrases` the file's text, `@correction` the most a correction may cost, `@data`, `@user`, `@block` with
 * `on`/`off`. The session's words, over the same learning record and blocked list across sessions: `@add word`,
 * `@restore`, `@forget`, `@blockwords`, `@unblock` with a comma list, `@clearblocks`. Clocks: `@at` the learning's
 * milliseconds, `@now y,m,d,h,mi,s` the phrases'. Questions besides the shared ones: `?user word` (its count and
 * whether never corrected), `?words` the counted words, `?blocked` the blocked ones.
 */
internal object EnglishSessionDump {
    fun run(data: EnglishData, script: Sequence<String>, out: Appendable) {
        val r = Runner(data, out)
        for (line in script) r.line(line)
    }

    private class Config {
        var keys: NineKeyLetters = NineKeyLetters.STANDARD
        var page = EnglishSession.DEFAULT_PAGE_SIZE
        var coarse: List<String> = emptyList()
        var phrases = ""
        var correction = EnglishSession.MAX_CORRECTION
        var data = true
        var user = true
        var block = true

        fun set(name: String, arg: String) {
            when (name) {
                "keys" -> keys = when {
                    arg == "-" || arg == "nine" -> NineKeyLetters.STANDARD
                    arg.startsWith("nine:") -> NineKeyLetters.of(arg.substring(5).split(','))
                    else -> error("no keyboard $arg")
                }
                "page" -> page = arg.toInt()
                "coarse" -> coarse = list(arg)
                "phrases" -> phrases = unesc(arg)
                "correction" -> correction = arg.toFloat()
                "data" -> data = arg == "on"
                "user" -> user = arg == "on"
                "block" -> block = arg == "on"
                else -> error("no setting @$name")
            }
        }
    }

    private fun list(arg: String) = if (arg == "-" || arg.isEmpty()) emptyList() else arg.split(',').map(::unesc)

    private class Clock : LearnClock {
        var at = 1_765_000_000_000L
        override fun now() = at
        override fun offset(at: Long) = 8 * 3_600_000
    }

    private class Runner(private val data: EnglishData, private val out: Appendable) {
        private val config = Config()
        private val clock = Clock()
        private val log = LearnLog(null, clock).apply { open() }
        private val user = EnglishUser { log }
        private val blocks = EnglishBlocks(null)
        private var now = intArrayOf(2026, 1, 1, 0, 0, 0)
        private var session: EnglishSession? = null

        fun line(raw: String) {
            if (raw.isBlank()) return
            val f = raw.split('\t')
            val arg = f.getOrElse(1) { "" }
            when {
                raw.startsWith('@') -> {
                    out.append(raw).append('\n')
                    when (val name = f[0].substring(1)) {
                        "new" -> session = make()
                        "learning" -> session!!.learning = arg == "on"
                        "now" -> now = arg.split(',').map(String::toInt).toIntArray()
                        "at" -> clock.at = arg.toLong()
                        "add" -> user.add(unesc(arg))
                        "restore" -> user.restoreCorrection(list(arg))
                        "forget" -> user.forgetAll(list(arg))
                        "blockwords" -> blocks.block(list(arg))
                        "unblock" -> blocks.unblock(list(arg))
                        "clearblocks" -> blocks.clear()
                        else -> config.set(name, arg)
                    }
                }
                raw.startsWith('?') -> {
                    out.append(raw).append('\n')
                    ask(f)
                }
                else -> {
                    out.append('>').append(raw).append('\n')
                    write(session!!.apply(action(f)), out)
                }
            }
        }

        private fun make(): EnglishSession {
            val c = config
            return EnglishSession(
                data.takeIf { c.data },
                pageSize = c.page,
                maxCorrection = c.correction,
                user = if (c.user) user else EnglishUser.OFF,
                coarseWords = c.coarse,
                nineKeys = c.keys,
                phrases = EnglishPhrases(PhraseBook(CustomPhrases.parse(c.phrases)), ::calendar),
                blocks = blocks.takeIf { c.block },
            )
        }

        private fun calendar(): Calendar = Calendar.getInstance(TimeZone.getTimeZone("UTC")).apply {
            clear()
            set(now[0], now[1] - 1, now[2], now[3], now[4], now[5])
        }

        private fun q(vararg fields: Any?) {
            out.append("Q").append(fields.joinToString("") { "\t" + it }).append('\n')
        }

        private fun ask(f: List<String>) {
            val s = session!!
            (asks[f[0]] ?: error("no question ${f[0]}"))(s, f)
        }

        private val asks: Map<String, (EnglishSession, List<String>) -> Unit> = mapOf(
            "?cand" to { s, f -> s.candidates(f[1].toInt(), f[2].toInt()).forEach { q(esc(it.text), esc(it.hint), it.readings.joinToString(",", transform = ::esc)) } },
            "?offers" to { s, f -> q(s.offers(f[1].toInt()).sortedBy { it.bit }.joinToString(",") { it.name }) },
            "?reread" to { s, _ -> s.reread().let { if (it == null) q("-") else write(it, out) } },
            "?handback" to { s, _ -> s.handBack().let { h -> q(esc(h.picked), esc(h.keys), if (h.record == null) "-" else "+") } },
            "?passedon" to { s, _ -> s.passedOn() },
            "?reads" to { s, f -> q(b(s.reads(unesc(f[1])[0]))) },
            "?ends" to { s, f -> q(b(s.endsInput(unesc(f[1])[0]))) },
            "?typed" to { s, f -> s.typed(unesc(f.getOrElse(1) { "" })) },
            "?props" to { s, _ -> q(b(s.takesEveryCharacter), b(s.picksByDigit), b(s.rereads), b(s.learning)) },
            "?user" to { _, f -> unesc(f[1]).let { w -> q(user.count(w).toInt(), b(user.neverCorrected(w))) } },
            "?words" to { _, _ -> q(user.words.sorted().joinToString(",") { "${esc(it)}=${user.count(it).toInt()}" }) },
            "?blocked" to { _, _ -> q(blocks.blocked.joinToString(",", transform = ::esc)) },
        )

        private fun b(v: Boolean) = if (v) "1" else "0"
    }
}
