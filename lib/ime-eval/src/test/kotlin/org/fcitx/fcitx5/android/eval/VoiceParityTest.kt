/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */

package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import org.fcitx.fcitx5.android.input.voice.ChineseNumbers
import org.fcitx.fcitx5.android.input.voice.VoiceBlocking
import org.fcitx.fcitx5.android.input.voice.VoiceCaptureEnd
import org.fcitx.fcitx5.android.input.voice.VoiceChoice
import org.fcitx.fcitx5.android.input.voice.VoiceEnd
import org.fcitx.fcitx5.android.input.voice.VoiceGain
import org.fcitx.fcitx5.android.input.voice.VoiceHomophones
import org.fcitx.fcitx5.android.input.voice.VoiceLive
import org.fcitx.fcitx5.android.input.voice.VoiceOdds
import org.fcitx.fcitx5.android.input.voice.VoiceOnset
import org.fcitx.fcitx5.android.input.voice.VoicePolishStream
import org.fcitx.fcitx5.android.input.voice.VoicePolishTags
import org.fcitx.fcitx5.android.input.voice.VoicePost
import org.fcitx.fcitx5.android.input.voice.VoiceQuiet
import org.fcitx.fcitx5.android.input.voice.VoiceRead
import org.fcitx.fcitx5.android.input.voice.VoiceRecognition
import org.fcitx.fcitx5.android.input.voice.VoiceSegments
import org.fcitx.fcitx5.android.input.voice.VoiceTalk
import org.fcitx.fcitx5.android.input.voice.VoiceText
import org.fcitx.fcitx5.android.input.voice.VoiceWriting
import org.fcitx.fcitx5.android.input.voice.funasr.Fix
import org.fcitx.fcitx5.android.input.voice.funasr.FunConfig
import org.fcitx.fcitx5.android.input.voice.funasr.FunCutter
import org.fcitx.fcitx5.android.input.voice.restored
import org.fcitx.fcitx5.android.input.voice.unseamed
import org.junit.Test
import java.io.File
import kotlin.coroutines.Continuation
import kotlin.coroutines.EmptyCoroutineContext
import kotlin.coroutines.startCoroutine
import kotlin.math.log10
import kotlin.math.pow
import kotlin.math.tan

/**
 * youmo-voice's golden files (lib/engine-rs/parity/voice): made-up sound, texts and talks through ime-core's voice
 * classes. Samples come from a generator both sides share ([samples]); a block of them is said as a hash of its bits.
 * contract: read by lib/engine-rs/voice/tests/parity.rs.
 */
class VoiceParityTest : KeyParity(73, "voice") {

    @Test
    fun theStrictMathTheSoundUses() = check("fdlibm", {
        when (random.nextInt(3)) {
            0 -> listOf("log10", hex(special() ?: 10.0.pow(random.nextDouble(-14.0, 8.0))), hex(0.0))
            1 -> listOf("pow", hex(if (random.nextBoolean()) 10.0 else random.nextDouble(0.0, 50.0)), hex(special() ?: random.nextDouble(-12.0, 12.0)))
            else -> listOf("tan", hex(random.nextDouble(-2.35, 2.35)), hex(0.0))
        }
    }, { f ->
        val a = unhex(f[1])
        val b = unhex(f[2])
        listOf(hex(when (f[0]) { "log10" -> log10(a); "pow" -> a.pow(b); else -> tan(a) }))
    }, cases = 3000)

    @Test
    fun theGainOnBlocksOfSound() = check("gain", { listOf("${random.nextInt(1_000_000)}", blocks(), amps()) }, { f ->
        val gain = VoiceGain(RATE)
        val all = ArrayList<Float>()
        for ((i, n) in sizes(f[1]).withIndex()) {
            val s = samples(f[0].toLong() + i, n, amp(f[2], i))
            gain.apply(s)
            all += s.toList()
        }
        listOf(hash(all.toFloatArray()), hex(gain.gain), gain.envPeak?.let(::hex) ?: "null", hex(gain.peakGain))
    }, cases = 200)

    @Test
    fun aReadGainedAndHighPassed() = check("read", { listOf("${random.nextInt(1_000_000)}", blocks(), amps()) }, { f ->
        val read = VoiceRead(RATE, 512, VoiceGain(RATE))
        sizes(f[1]).withIndex().map { (i, n) ->
            val buffer = samples(f[0].toLong() + i, n, amp(f[2], i), nan = true)
            var silero = FloatArray(0)
            read.next(buffer, n, { silero = it.copyOf(); null }, { 1f })
            "${hash(buffer)} ${hash(read.samples)} ${hash(silero)}"
        }
    }, cases = 150)

    @Test
    fun theOnsetAndTheCapturesEnd() = check("capture", {
        val steps = 1 + random.nextInt(60)
        val lift = random.nextInt(steps + 10)
        listOf("${random.nextInt(1_000_000)}", "$lift", "${random.nextInt(3)}", (0 until steps).joinToString(",") {
            "${pick(listOf(0, 160, 512, 512, 512, 1024))}:${pick(listOf("z", "z", "s"))}"
        })
    }, { f ->
        val onset = VoiceOnset(RATE, silentAfter = 4000)
        val end = VoiceCaptureEnd(RATE, 8000)
        val lift = f[1].toInt()
        var now = 1000L
        val said = f[3].split(',').withIndex().map { (i, step) ->
            val (n, kind) = step.split(':').let { it[0].toInt() to it[1] }
            now += 32
            val s = if (kind == "z") FloatArray(n) else samples(f[0].toLong() + i, n, 0.2f)
            val o = onset.window(s, n)
            val silent = onset.silent()
            val over = end.window(n, now, if (i >= lift) 1000L + 32 * lift else null) { at ->
                when (f[2]) {
                    "0" -> null
                    "1" -> VoiceCaptureEnd.Stamp(at / 4, end.read)
                    else -> VoiceCaptureEnd.Stamp(end.read + 4000, end.read + 9000)
                }
            }
            "$o $silent $over"
        }
        said + listOf("${end.stopAt} ${end.liftFrame} ${end.read} ${onset.before}")
    }, cases = 300)

    @Test
    fun theCutOddsScored() = check("odds", {
        listOf("${random.nextInt(1_000_000)}", blocks(), (0 until 20).joinToString(",") { pick(listOf("0.9", "0.1", "0.5", "-1", "0.3")) })
    }, { f ->
        val scores = f[2].split(',').map { it.toFloat() }
        var asked = 0
        val windows = ArrayList<String>()
        val odds = VoiceOdds(512, RATE) { w ->
            windows += hash(w)
            scores[asked++ % scores.size]
        }
        val said = sizes(f[1]).withIndex().map { (i, n) -> hex(odds.next(samples(f[0].toLong() + i, n, 0.3f)).toDouble()) }
        said + listOf(windows.joinToString(" "), "${odds.speech}")
    }, cases = 200)

    @Test
    fun theQuietJudgesWhatWasHeard() = check("quiet", {
        val windows = (0 until 10 + random.nextInt(200)).joinToString(",") {
            "${pick(listOf("0", "0.0005", "0.003", "0.02", "0.2", "0.6"))}:${pick(listOf("t", "f", "n"))}"
        }
        val queries = (0 until 1 + random.nextInt(6)).joinToString(",") {
            val from = random.nextInt(60_000)
            "${pick(QUIET_TEXTS)}|$from|${from + random.nextInt(40_000)}"
        }
        listOf("${random.nextInt(1_000_000)}", windows, queries)
    }, { f ->
        val quiet = VoiceQuiet()
        for ((i, w) in f[1].split(',').withIndex()) {
            val (amp, speech) = w.split(':')
            quiet.window(samples(f[0].toLong() + i, 512, amp.toFloat()), 512, when (speech) { "t" -> true; "f" -> false; else -> null })
        }
        f[2].split(',').map { q -> q.split('|').let { "${quiet.keeps(it[0], it[1].toLong(), it[2].toLong())}" } } + listOf(quiet.summary())
    }, cases = 300)

    @Test
    fun aTextCleanedMarkedAndEnded() = check("text", { listOf(text(1 + random.nextInt(30))) }, { f ->
        val t = f[0]
        listOf(
            VoiceText.clean(t) ?: "null", t.unseamed(), t.restored(), VoicePolishTags.unmarked(t),
            VoicePolishTags.norm(t).joinToString(","), VoiceEnd.unended(t),
        ) + VoiceEnd.Field.entries.flatMap { field ->
            VoiceEnd.Mode.entries.flatMap { mode -> listOf(true, false).map { VoiceEnd.apply(t, field, mode, it) } }
        }
    }, cases = 1500)

    @Test
    fun theWritingRulesReadWrittenAndUsed() = check("writing", {
        val lines = (0 until random.nextInt(8)).map {
            when (random.nextInt(9)) {
                0 -> "# ${text(5)}"
                1 -> ""
                2 -> "${text(3)}\t${text(3)}\t${pick(listOf("1", "0", "x"))}"
                3 -> "youmo-voice-writing ${pick(listOf("1", "2"))}"
                else -> "${pick(SAID)}\t${pick(WRITTEN)}${if (random.nextInt(4) == 0) "\t1" else ""}"
            }
        }
        listOf(lines.joinToString(pick(listOf("\n", "\r\n"))), "${random.nextBoolean()}", pick(SAID) + text(6) + pick(SAID), pick(listOf("", "3", "十", "a")))
    }, { f ->
        val read = VoiceWriting.parse(f[0])
        val rules = read.rules.joinToString(" ") { "${it.said}>${it.written}>${it.afterNumber}" }
        val skipped = read.skipped.joinToString(" ") { "${it.line}:${it.text}:${it.problem.ordinal}" }
        val written = VoiceWriting(f[1].toBoolean(), read.rules).written(f[2], f[3])
        val imported = VoiceWriting.importing(read.rules.take(2), read.rules.drop(1))
        listOf(
            rules, read.unread.joinToString("|"), skipped, "${read.newer}", VoiceWriting.format(read.rules, read.unread),
            written.first, "${written.second}", "${imported.added} ${imported.updated} ${imported.full.size}",
            "${VoiceWriting.problem(f[2], f[3])?.ordinal}",
        )
    }, cases = 700)

    @Test
    fun chineseNumbersWritten() = check("numbers", {
        listOf((0 until 1 + random.nextInt(9)).joinToString("") { pick(NUMBER_CHARS) }, "${random.nextInt(ChineseNumbers.Kind.entries.size)}")
    }, { f -> listOf(ChineseNumbers.written(f[0], ChineseNumbers.Kind.entries[f[1].toInt()])) }, cases = 1500)

    @Test
    fun aTalkLiveAndTyped() = check("live", {
        listOf("${random.nextBoolean()}", "${random.nextBoolean()}", "${random.nextBoolean()}") + liveScript()
    }, { f ->
        val polish = if (f[0].toBoolean()) VoicePolishStream(tags, ::fake, words = listOf("公园")) else null
        val live = VoiceLive(polish)
        val talk = VoiceTalk(f[1].toBoolean(), if (f[2].toBoolean()) VoiceWriting(true, emptyList()) else VoiceWriting.NONE)
        var heard: VoiceLive.Heard? = null
        f.drop(3).map { op ->
            val arg = op.drop(1)
            when (op[0]) {
                'h' -> said(live.heard(arg).also { heard = it }, talk)
                'c' -> said(live.closed(arg).also { heard = it }, talk)
                'C' -> said(live.closed(arg, held = true).also { heard = it }, talk)
                'r' -> {
                    live.restart(arg.toInt(), if (arg.toInt() % 2 == 0) live.mark() else heard?.upTo)
                    "${live.utterance}"
                }
                'k' -> talk.kept().let { "kept" }
                'x' -> talk.consumed().let { "consumed" }
                'R' -> "${talk.rest(arg.ifEmpty { null }, raw = arg.length % 2 == 1)}"
                'N' -> "${talk.restNow()}"
                'S' -> "${talk.restShown()}"
                else -> "${live.finished()}|${live.finish()}|${live.raw}"
            }
        }
    }, cases = 400)

    @Test
    fun aStretchChosenFromItsNBest() = check("choice", {
        val nbest = (0 until random.nextInt(5)).map { pick(CHOICE_TEXTS) }
        listOf(
            nbest.joinToString("/"), nbest.joinToString("/") { "${random.nextInt(-50, 5) / 10f}" }, pick(CHOICE_TEXTS),
            (0 until random.nextInt(3)).joinToString("/") { pick(BLOCKED) }, (0 until random.nextInt(2)).joinToString("/") { pick(listOf("龘", "兼", "赞")) },
        )
    }, { f ->
        val heard = heard(f[0], f[1], f[2])
        val held = f[4].split('/').filter { it.isNotEmpty() }
        val chosen = blocking {
            VoiceChoice.choose(heard, f[3].split('/').filter { it.isNotEmpty() }, Fake, { t -> held.any { it in t } }) {
                heard(f[0].split('/').reversed().joinToString("/"), f[1].split('/').reversed().joinToString("/"), f[2] + "再")
            }
        }
        listOf(chosen)
    }, cases = 1000)

    @Test
    fun aBlockedPhraseWrittenAnotherWay() = check("blocking", {
        listOf(
            (0 until 1 + random.nextInt(4)).joinToString("") { pick(CHOICE_TEXTS + BLOCKED + listOf(" ", "龘", "兼", "，")) },
            (0 until random.nextInt(3)).joinToString("/") { pick(BLOCKED + listOf("")) }, (0 until random.nextInt(3)).joinToString("/") { pick(listOf("龘", "兼", "赞")) },
        )
    }, { f ->
        val blocked = f[1].split('/').filter { it.isNotEmpty() || f[1].isNotEmpty() }
        val held = f[2].split('/').filter { it.isNotEmpty() }.toSet()
        blocking {
            val unheld = VoiceBlocking.unheld(f[0], held, Fake, Fake::alike)
            val fix = VoiceBlocking.fix(unheld, blocked, Fake, Fake::alike)
            listOf(
                unheld,
                when (fix) {
                    is Fix.Clean -> "clean ${fix.text}"
                    is Fix.Redecode -> "redecode ${fix.phrases.joinToString("/")} ${fix.text}"
                },
                VoiceBlocking.deleted(f[0], blocked.filter { it.isNotEmpty() }),
            )
        }
    }, cases = 1000)

    @Test
    fun segmentsClosedAtTheirEndpoints() = check("segments", {
        val steps = (0 until 1 + random.nextInt(25)).map {
            val decodes = (0 until random.nextInt(3)).joinToString(";") {
                if (random.nextInt(3) == 0) "e${pick(SEGMENT_TEXTS)}~${pick(listOf("", "0.4", "1.2"))}~${pick(SEGMENT_TEXTS)}" else "p${pick(SEGMENT_TEXTS)}"
            }
            "${pick(listOf(512, 1600, 3200))}:${pick(listOf("0", "0.003", "0.2"))}:${pick(listOf("t", "f", "n"))}:$decodes"
        }
        listOf("${random.nextInt(1_000_000)}", steps.joinToString(","), "e${pick(SEGMENT_TEXTS)}~0.2~${pick(SEGMENT_TEXTS)}")
    }, { f ->
        val told = ArrayList<String>()
        val recognition = Script()
        val quiet = VoiceQuiet()
        val segments = VoiceSegments(recognition, RATE, choose = { it.chosen }, live = { told += "L$it" }, closed = { told += "C$it" }, quiet)
        blocking {
            for ((i, step) in f[1].split(',').withIndex()) {
                val p = step.split(':', limit = 4)
                val s = samples(f[0].toLong() + i, p[0].toInt(), p[1].toFloat())
                quiet.window(s, s.size, when (p[2]) { "t" -> true; "f" -> false; else -> null })
                recognition.queue(p[3])
                segments.accept(s)
            }
            recognition.queue(f[2])
            segments.finish(FloatArray(100))
        }
        told + listOf("${segments.kept} ${segments.dropped} ${segments.speechStart}")
    }, cases = 500)

    @Test
    fun theEnhancedVoicesCuts() = check("cutter", {
        listOf((0 until 20 + random.nextInt(600)).joinToString(",") {
            "${pick(listOf(512, 512, 512, 160))}:${pick(listOf("0.95", "0.9", "0.6", "0.45", "0.3", "0.1", "0.02"))}"
        })
    }, { f ->
        val events = ArrayList<String>()
        lateinit var cutter: FunCutter
        val parts = { cutter.blocks.flatMap { it.parts } }
        cutter = FunCutter(FunConfig(), { p -> events += "P${parts().indexOf(p)}" }, { b -> events += "B${cutter.blocks.indexOf(b)}" })
        for (w in f[0].split(',')) {
            val (n, p) = w.split(':')
            cutter.window(n.toInt(), p.toFloat())
        }
        val beforeEnd = "${cutter.open?.let { parts().indexOf(it) }} ${cutter.speechFrom} ${cutter.paused}"
        cutter.end()
        listOf(
            events.joinToString(" "), beforeEnd,
            parts().joinToString(" ") { "${it.from}-${it.to}:${cutter.blocks.indexOf(it.block)}" },
            cutter.blocks.joinToString(" ") { "${it.from}-${it.to}:${it.parts.size}" },
        )
    }, cases = 400)

    @Test
    fun stretchesPostedAsTheEvalDoes() = check("post", {
        listOf((0 until random.nextInt(5)).joinToString("/") { pick(SEGMENT_TEXTS + CHOICE_TEXTS) }, "${random.nextBoolean()}")
    }, { f ->
        val stretches = f[0].split('/').filter { it.isNotEmpty() }.map { VoicePost.Stretch(it) }
        listOf(VoicePost.text(stretches, if (f[1].toBoolean()) VoicePolishStream(tags, ::fake) else null))
    }, cases = 400)

    /**
     * The streaming voice's filter, the oracle the app's call into Rust (RustVoiceRun.recognizerChars) is held to. The
     * second column is youmo-voice's on purpose: a token after the word-start mark ▁ is the same character, so it is held back too.
     */
    @Test
    fun theCharactersTheStreamingVoiceWrites() = check("chars", {
        listOf((0 until random.nextInt(12)).joinToString("") { "${pick(TOKENS)} $it${pick(listOf("\n", "\n", "\r\n", "\r"))}" })
    }, { f ->
        fun chars(tokens: List<String>) = tokens
            .filter { it.codePointCount(0, it.length) == 1 && Character.UnicodeScript.of(it.codePointAt(0)) == Character.UnicodeScript.HAN }
        val tokens = f[0].reader().readLines().map { it.substringBefore(' ') }
        listOf(chars(tokens).joinToString("/"), chars(tokens.map { it.removePrefix("▁") }).distinct().joinToString("/"))
    }, cases = 300)

    @Test
    fun theUserWordsFunAsrIsToldOf() = check("prompt", {
        val words = (0 until 1 + random.nextInt(6)).map {
            val n = 2 + random.nextInt(2)
            (0 until n).joinToString("") { pick(PROMPT_CHARS.keys.toList()) } + ":" + pick(listOf("5", "Infinity", "2"))
        }
        listOf(words.joinToString(","), (0 until random.nextInt(12)).joinToString("") { pick(PROMPT_CHARS.keys.toList() + listOf("，", "a")) }, "${1 + random.nextInt(5)}")
    }, { f ->
        val words = f[0].split(',').map { w ->
            val (text, bonus) = w.split(':')
            VoiceHomophones.Word(text, text.map { c -> readings(c) }, bonus.toFloat())
        }
        val h = VoiceHomophones.of(words, words.mapTo(HashSet()) { it.text }, { c -> readings(c).takeIf { it.isNotEmpty() } }, words.size / 2)
        listOf(h.promptWords(f[1], f[2].toInt()).joinToString("/"), h.alwaysOnly().words.joinToString("/") { it.text }, "${h.alwaysOnly().added}")
    }, cases = 600)

    /** The stream's decodes queued for the next accept: each `p<text>`, or `e<text>~<first time>~<chosen>` at an endpoint. */
    private class Script : VoiceRecognition<Script.R> {
        class R(val text: String, val first: Float?, val chosen: String)

        private val decodes = ArrayDeque<String>()
        private var current = R("", null, "")
        private var endpoint = false

        fun queue(spec: String) = spec.split(';').filter { it.isNotEmpty() }.forEach { decodes += it }

        override fun accept(samples: FloatArray) = Unit
        override fun inputFinished() = Unit
        override fun isReady() = decodes.isNotEmpty()
        override fun decode() {
            val d = decodes.removeFirst()
            endpoint = d[0] == 'e'
            current = if (endpoint) d.drop(1).split('~').let { R(it[0], it[1].toFloatOrNull(), it[2]) } else R(d.drop(1), null, d.drop(1))
        }
        override fun isEndpoint() = endpoint
        override fun reset() {
            current = R("", null, "")
        }
        override fun result() = current
        override fun text(result: R) = result.text
        override fun firstTime(result: R) = result.first
    }

    // likelier the fewer code units mod 97 a text sums to; 再见 likeliest, as in engine-rs's voice/tests/rules.rs
    private object Fake : VoiceChoice.Language {
        override suspend fun boundaries(texts: List<String>) = texts.associateWith { t -> (2..t.length step 2).toList().toIntArray() }
        override suspend fun logProbs(texts: List<String>) = FloatArray(texts.size) { i ->
            if ("再见" in texts[i]) 0f else -(texts[i].sumOf { it.code } % 97) / 10f
        }
        override suspend fun alike(text: String): List<String> = ALIKE[text].orEmpty()
    }

    // the fakes never suspend: a suspend call runs through at once
    private fun <T> blocking(block: suspend () -> T): T {
        var result: Result<T>? = null
        block.startCoroutine(Continuation(EmptyCoroutineContext) { result = it })
        return checkNotNull(result) { "suspended" }.getOrThrow()
    }

    private fun said(h: VoiceLive.Heard, talk: VoiceTalk): String {
        val step = talk.heard(h, typing = h.utterance % 2 == 0)
        val mark = h.upTo?.let { "${it.said}~${it.hearing}~${it.hearingRaw}~${it.closed}" }
        return "${h.whole}|${h.settled}|${h.fallback}|${h.utterance}|${h.text}|$mark|${step.type}|${step.composing}|${talk.shown(h)}"
    }

    private fun liveScript(): List<String> {
        var said = ""
        return (0 until 1 + random.nextInt(14)).map {
            when (random.nextInt(14)) {
                in 0..4 -> "h" + (said + text(random.nextInt(8))).also { said = it }
                in 5..6 -> "c" + (said + text(random.nextInt(6))).also { said = "" }
                7 -> "C" + (said + pick(listOf("。", "，", "吧。"))).also { said = "" }
                8 -> "r${random.nextInt(4)}"
                9 -> pick(listOf("k", "x"))
                10 -> "R" + pick(listOf("", "今天天气", "今天，天气很好。", "我们去公园"))
                11 -> "N"
                12 -> "S"
                else -> "f"
            }
        }
    }

    private fun heard(nbest: String, scores: String, text: String) = VoiceChoice.Heard(
        nbest.split('/').filter { it.isNotEmpty() },
        scores.split('/').filter { it.isNotEmpty() }.map { it.toFloat() }.toFloatArray(),
        text,
    )

    private fun special(): Double? = if (random.nextInt(12) > 0) null else pick(listOf(0.0, -1.0, Double.NaN, Double.POSITIVE_INFINITY, 4.9e-324, 1.0, -0.0))

    private fun blocks() = (0 until 1 + random.nextInt(12)).joinToString(",") { "${pick(listOf(512, 512, 160, 1600, 0, 1))}" }

    private fun amps() = (0 until 4).joinToString(",") { pick(listOf("0", "0.0001", "0.003", "0.05", "0.3", "1.5")) }

    private fun sizes(s: String) = s.split(',').map { it.toInt() }

    private fun amp(s: String, i: Int) = s.split(',').let { it[i % it.size] }.toFloat()

    private fun text(n: Int) = (0 until n).joinToString("") { pick(TEXT_PIECES) }

    private fun readings(c: Char): IntArray = PROMPT_CHARS[c.toString()].orEmpty().map { (s, tone) -> Syllables.id(s) * VoiceHomophones.TONE_STRIDE + tone }.toIntArray()

    private companion object {
        const val RATE = 16_000

        val tags: VoicePolishTags by lazy {
            val rows = File(System.getProperty("voice.polishGolden") ?: "../ime-core/src/test/resources/voice/polish-golden.tsv").readLines().map { it.split('\t') }
            fun row(k: String) = rows.first { it[0] == k }.drop(1)
            VoicePolishTags(row("ops"), row("afters"), listOf("none"))
        }

        // polish_golden.py's fake(), as youmo-voice's tests have it
        fun fake(w: IntArray): VoicePolishStream.Labels {
            val reps = tags.ops.size - 2
            val n = w.size
            val op = IntArray(n) { i ->
                val r = (w[i] * 31 + i * 7 + n * 3) % 11
                if (r < 7) 0 else if (r == 7) 1 else 2 + w[i] % reps
            }
            val after = IntArray(n) { i ->
                val r = (w[i] * 17 + i * 5 + n) % 9
                if (r < 6) 0 else 1 + (w[i] + i) % (tags.afters.size - 1)
            }
            return VoicePolishStream.Labels(op, after, IntArray(n))
        }

        /** Both sides' sound: a 64-bit LCG, now and then a NaN or an infinity where [nan]. */
        fun samples(seed: Long, n: Int, amp: Float, nan: Boolean = false): FloatArray {
            var state = seed * 2862933555777941757L + 3037000493L
            return FloatArray(n) {
                state = state * 6364136223846793005L + 1442695040888963407L
                val v = (state ushr 33) % 20001
                when {
                    nan && (state ushr 20) % 251 == 0L -> Float.NaN
                    nan && (state ushr 20) % 251 == 1L -> Float.POSITIVE_INFINITY
                    else -> (v - 10000).toFloat() / 10000f * amp
                }
            }
        }

        /** FNV-1a over the floats' bits, NaN canonical. */
        fun hash(s: FloatArray): String {
            var h = -0x340d631b7bdddcdbL
            for (f in s) {
                h = h xor (java.lang.Float.floatToIntBits(f).toLong() and 0xFFFFFFFFL)
                h *= 0x100000001b3L
            }
            return java.lang.Long.toHexString(h)
        }

        fun hex(d: Double): String = java.lang.Long.toHexString(java.lang.Double.doubleToLongBits(d))

        fun unhex(s: String): Double = java.lang.Double.longBitsToDouble(java.lang.Long.parseUnsignedLong(s, 16))

        val TEXT_PIECES = listOf(
            "今天", "天气", "很好", "我们", "去", "公园", "嗯", "啊", "，", "。", "？", "！", " ", "ok", "OK", "Hello", "world",
            "3", "100", "二十", "点", "…", "、", "⁣", "：", "\"", "“", "”", "ˉ", "a", "e", "呃", "吧", "了", "1.5", "%", "x",
        )
        val QUIET_TEXTS = listOf("", "嗯", "嗯。", "ok", "OK.", "you", "Thank you", "今天天气很好", "好", "a", "the end", "啊啊")
        val SAID = listOf("百分之", "度", "米", "块钱", "公斤", "斜杠", "点", "号")
        val WRITTEN = listOf("%", "°", "m", "元", "kg", "/", ".", "#", "")
        val NUMBER_CHARS = listOf("零", "一", "二", "两", "三", "四", "五", "六", "七", "八", "九", "十", "百", "千", "万", "亿", "点", "幺", "比", "分")
        val CHOICE_TEXTS = listOf("你好", "再见", "坏词", "今天天气", "怀瓷", "别的", "龘", "再兼", "天气很好", "公园")
        val BLOCKED = listOf("坏词", "别的", "再见", "天气")
        val ALIKE = mapOf("坏词" to listOf("怀瓷"), "龘" to listOf("达", "大"), "兼" to listOf("见"), "天气" to listOf("添妻"), "再见" to listOf("在建"))
        val SEGMENT_TEXTS = listOf("", "嗯", "你好", "今天天气很好", "ok", "you", "我们去公园吧", " ")
        // tokens.txt's tokens: a character alone, after the word-start mark, a Latin piece, an Extension B one, two
        val TOKENS = listOf("的", "▁的", "▁是", "是", "<blk>", "▁", "ab", "▁ab", "中国", "𠀀", "▁𠀀", "々", "〇", "a", "，", "▁，")

        val PROMPT_CHARS: Map<String, List<Pair<String, Int>>> = mapOf(
            "知" to listOf("zhi" to 1), "资" to listOf("zi" to 1), "吃" to listOf("chi" to 1), "词" to listOf("ci" to 2),
            "是" to listOf("shi" to 4), "四" to listOf("si" to 4), "林" to listOf("lin" to 2), "灵" to listOf("ling" to 2),
            "您" to listOf("nin" to 2), "宁" to listOf("ning" to 2, "ning" to 4), "门" to listOf("men" to 2), "梦" to listOf("meng" to 4),
            "李" to listOf("li" to 3), "你" to listOf("ni" to 3), "兰" to listOf("lan" to 2), "南" to listOf("nan" to 2), "行" to listOf("xing" to 2, "hang" to 2),
        )
    }
}
