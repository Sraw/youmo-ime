/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice.funasr

import org.fcitx.fcitx5.android.input.voice.VoiceQuiet

/**
 * A talk under a fake clock on one thread: the recognizer's calls take their cost in fake time, and while they run the
 * script's 32 ms windows are heard as they fall due, so a tick due or the release aborts them as on the phone. As the
 * runtime does, an abort holds till [resetAbort], and a tick keeps its result as the part's prefix till the part ends.
 */
internal class FunSim(
    // no seams but in the tests of them: each block's text closes it whole
    val config: FunConfig = FunConfig(seamPauseMs = 0),
    calibration: FunCalibration.State = FunCalibration.State.NONE,
    blocked: FunBlocked = FunBlocked { Fix.Clean(it) },
    /** ms for a tick (or a part's end) of a part this many seconds long. */
    var tickCost: (Double, Boolean) -> Long = { s, _ -> mac(s).toLong() },
    /** ms for a whole block this many seconds long (a seam's too, from the block before's start), a second try's as the first's. */
    var wholeCost: (Double) -> Long = { (MAC_WHOLE_MS_PER_S * it).toLong() },
    hotwords: (String) -> List<String> = { emptyList() },
    /** Whether the base VAD hears the odds' speech; false: a noise only the cuts' odds took for speech. */
    private val voiced: Boolean = true,
) : FunRecognizer, FunTalk.Out {

    /** [prefixTo]: where the prefix the call started from ends, -1 for none. */
    class Call(
        val kind: Char, val at: Long, val from: Int, val n: Int, val ms: Long, var done: Boolean = false,
        val banned: List<String> = emptyList(), val draft: String? = null, val prefixTo: Int = -1,
        val hotwords: List<String> = emptyList(), val prefix: String? = null,
    ) {
        /** What [pace] said just before it, null if nothing. */
        var pace: Pair<FunPace, Long>? = null
    }

    private val windowMs = 32L
    private val window = (config.sampleRate * windowMs / 1000).toInt()
    private val probs = ArrayList<Float>()
    private val heard = ArrayList<Boolean>()

    var now = 0L
    var releaseAt = -1L
    var released = false
    private var fed = 0
    private var aborted = false
    private var prefixTo = -1
    var aborts = 0
    var partEnds = 0

    /** Whether [pace] says the phone was told, as an app's where ADPF works. */
    var adpf = false
    private var paced: Pair<FunPace, Long>? = null

    /** Called as the scheduler drops a part's prefix, before the call that follows. */
    var onPartEnd: () -> Unit = {}

    /** On each call over time after the release, as the app's 15 s timer. */
    var watchGiveUp = false

    /** Whole calls fail outright, no cut: the runtime's error. */
    var wholeFails = false

    val calls = ArrayList<Call>()
    val lives = ArrayList<String>()
    val closed = ArrayList<String>()
    val notices = ArrayList<FunNotice>()
    var timing: FunTiming? = null

    /** What a call writes: its kind (听 a tick, 片 a part's end, 整 a whole block, 缝 a seam) and the audio's span in tenths of a second. */
    var say: (Char, Int, Int, List<String>) -> String = { kind, from, n, _ -> "${HAN.getValue(kind)}${tenths(from)}-${tenths(from + n)}|" }

    // fed as the capture thread feeds it: voiced where the odds are speech (VoiceQuiet's min speech aside)
    private val quiet = VoiceQuiet()

    val talk = FunTalk(this, { now }, config, calibration, blocked, quiet, this, hotwords)

    fun tenths(samples: Int) = samples * 10 / config.sampleRate

    fun speech(seconds: Double, prob: Float = 0.9f, voiced: Boolean = this.voiced) = apply {
        repeat(windows(seconds)) {
            probs += prob
            heard += voiced
        }
    }
    fun silence(seconds: Double) = speech(seconds, 0.05f)

    /** Speech to the cuts' odds that the base VAD hears none in. */
    fun noise(seconds: Double) = speech(seconds, voiced = false)
    fun odds(vararg p: Float) = apply {
        p.forEach {
            probs += it
            heard += voiced
        }
    }
    fun windows(seconds: Double) = Math.round(seconds * 1000 / windowMs).toInt()
    val scriptMs get() = probs.size * windowMs

    /** Runs the talk to its end, released at [releaseAt] (the script's end if not set). */
    fun run(): FunSim {
        if (releaseAt < 0) releaseAt = scriptMs
        while (true) {
            feed()
            when (talk.step()) {
                false -> return this
                null -> now = minOf(if (fed < probs.size) (fed + 1) * windowMs else Long.MAX_VALUE, if (released) Long.MAX_VALUE else releaseAt)
                    .also { check(it != Long.MAX_VALUE) { "idle with nothing to come" } }
                true -> Unit
            }
        }
    }

    private fun feed() {
        while (fed < probs.size && (fed + 1) * windowMs <= now && !released) {
            // each sample its own index in the talk: a call reads back where its audio is, rebased or not
            val samples = FloatArray(window) { (fed * window + it).toFloat() }
            quiet.window(samples, speech = heard[fed] && probs[fed] >= config.threshold)
            talk.heard(samples, probs[fed])
            fed++
        }
        if (!released && now >= releaseAt) {
            released = true
            talk.release()
        }
        if (released && watchGiveUp) talk.overdue()
    }

    private fun spend(ms: Long): Boolean {
        val end = now + ms
        // an abort before the call started holds: the call returns at once
        var cut = aborted
        while (!cut && now < end) {
            val nextWindow = (now / windowMs + 1) * windowMs
            now = minOf(end, nextWindow)
            feed()
            cut = aborted
        }
        if (cut) aborts++
        return !cut
    }

    // the talk's sample index of audio[from], checked to run on unbroken for n samples
    private fun inTalk(audio: FloatArray, from: Int, n: Int): Int {
        if (n == 0) return from
        val at = audio[from].toInt()
        check(audio[from + n - 1].toInt() == at + n - 1) { "audio broken at $from+$n" }
        return at
    }

    override fun tick(audio: FloatArray, from: Int, n: Int, final: Boolean): FunResult? {
        val at = inTalk(audio, from, n)
        val ms = tickCost(n.toDouble() / config.sampleRate, final)
        val call = Call(if (final) 'P' else 't', now, at, n, ms, prefixTo = prefixTo).let(::record)
        if (!spend(ms)) return null
        call.done = true
        prefixTo = if (final) -1 else at + n
        return FunResult(say(call.kind, at, n, emptyList()), ms, false)
    }

    override fun partEnd() {
        partEnds++
        prefixTo = -1
        onPartEnd()
    }

    override fun whole(audio: FloatArray, from: Int, n: Int, draft: String?, banned: List<String>, hotwords: List<String>): FunResult? {
        val at = inTalk(audio, from, n)
        val ms = wholeCost(n.toDouble() / config.sampleRate)
        val call = Call('W', now, at, n, ms, banned = banned, draft = draft, hotwords = hotwords).let(::record)
        if (!spend(ms) || wholeFails) return null
        call.done = true
        return FunResult(say('W', at, n, banned), ms, false)
    }

    override fun seam(audio: FloatArray, from: Int, n: Int, prefix: String, draft: String?, banned: List<String>, hotwords: List<String>): FunResult? {
        val at = inTalk(audio, from, n)
        val ms = wholeCost(n.toDouble() / config.sampleRate)
        val call = Call('S', now, at, n, ms, banned = banned, draft = draft, hotwords = hotwords, prefix = prefix).let(::record)
        if (!spend(ms)) return null
        call.done = true
        return FunResult(say('S', at, n, banned), ms, false)
    }

    private fun record(call: Call) = call.also {
        it.pace = paced
        paced = null
        calls += it
    }

    override fun pace(pace: FunPace, draftMs: Long): Boolean {
        check(paced == null) { "paced twice before a call" }
        paced = pace to draftMs
        return adpf && pace != FunPace.NONE
    }

    override fun abort() {
        aborted = true
    }

    override fun resetAbort() {
        aborted = false
    }

    override fun live(text: String) {
        lives += text
    }

    override fun closed(text: String, held: Boolean) {
        closed += text
    }

    override fun notice(n: FunNotice) {
        notices += n
    }

    override fun timing(t: FunTiming) {
        timing = t
    }

    fun kinds(kind: Char) = calls.filter { it.kind == kind }

    companion object {
        /** A Mac's tick by part length (1/2/4/6/8 s: 55/90/157/218/289 ms), straight between and beyond. */
        fun mac(seconds: Double): Double {
            val xs = doubleArrayOf(0.0, 1.0, 2.0, 4.0, 6.0, 8.0)
            val ys = doubleArrayOf(20.0, 55.0, 90.0, 157.0, 218.0, 289.0)
            val i = (1 until xs.size).firstOrNull { seconds <= xs[it] } ?: (xs.size - 1)
            return ys[i - 1] + (ys[i] - ys[i - 1]) * (seconds - xs[i - 1]) / (xs[i] - xs[i - 1])
        }

        const val MAC_WHOLE_MS_PER_S = 25.0

        /** A block of one part recognized whole after its part's end, as before part ends were taken whole: for the tests of the whole pass. */
        val APART = FunConfig(seamPauseMs = 0, wholeAtPartEnd = false)

        // Han, or the room's filter takes the text for a short English phrase
        private val HAN = mapOf('t' to "听", 'P' to "片", 'W' to "整", 'S' to "缝")
    }
}
