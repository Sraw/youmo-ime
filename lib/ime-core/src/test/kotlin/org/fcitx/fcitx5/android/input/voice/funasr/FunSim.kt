/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice.funasr

import org.fcitx.fcitx5.android.input.voice.VoiceQuiet

/**
 * A talk under a fake clock on one thread: the recognizer's calls take their cost in fake time, and while they run the
 * script's 32 ms windows are heard as they fall due, so a tick due or the release aborts them as on the phone.
 */
internal class FunSim(
    val config: FunConfig = FunConfig(),
    calibration: FunCalibration.State = FunCalibration.State.NONE,
    blocked: FunBlocked = FunBlocked { Fix.Clean(it) },
    /** ms for a tick (or a part's end) of a part this many seconds long. */
    var tickCost: (Double, Boolean) -> Long = { s, _ -> mac(s).toLong() },
    /** ms for a whole block this many seconds long; [banned] non-empty on a second try. */
    var wholeCost: (Double) -> Long = { (MAC_WHOLE_MS_PER_S * it).toLong() },
) : FunRecognizer, FunTalk.Out {

    class Call(val kind: Char, val at: Long, val from: Int, val n: Int, val ms: Long, var done: Boolean = false, val banned: List<String> = emptyList(), val draft: String? = null)

    private val windowMs = 32L
    private val window = (config.sampleRate * windowMs / 1000).toInt()
    private val zeros = FloatArray(window)
    private val probs = ArrayList<Float>()

    var now = 0L
    var releaseAt = -1L
    var released = false
    private var fed = 0
    private var aborted = false
    var aborts = 0
    var partEnds = 0

    /** On each call over time after the release, as the app's 15 s timer. */
    var watchGiveUp = false

    val calls = ArrayList<Call>()
    val lives = ArrayList<String>()
    val closed = ArrayList<String>()
    val notices = ArrayList<FunNotice>()
    var timing: FunTiming? = null

    /** What a call writes: its kind (听 a tick, 片 a part's end, 整 a whole block) and the audio's span in tenths of a second. */
    var say: (Char, Int, Int, List<String>) -> String = { kind, from, n, _ -> "${HAN.getValue(kind)}${tenths(from)}-${tenths(from + n)}|" }

    val talk = FunTalk(this, { now }, config, calibration, blocked, VoiceQuiet(), this)

    fun tenths(samples: Int) = samples * 10 / config.sampleRate

    fun speech(seconds: Double, prob: Float = 0.9f) = apply { repeat(windows(seconds)) { probs += prob } }
    fun silence(seconds: Double) = speech(seconds, 0.05f)
    fun odds(vararg p: Float) = apply { p.forEach { probs += it } }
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
        while (fed < probs.size && (fed + 1) * windowMs <= now && !(released)) {
            talk.heard(zeros, probs[fed])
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
        while (now < end) {
            val nextWindow = (now / windowMs + 1) * windowMs
            now = minOf(end, nextWindow)
            feed()
            if (aborted) {
                aborted = false
                aborts++
                return false
            }
        }
        return true
    }

    override fun tick(audio: FloatArray, from: Int, n: Int, final: Boolean): FunResult? {
        aborted = false
        val ms = tickCost(n.toDouble() / config.sampleRate, final)
        val call = Call(if (final) 'P' else 't', now, from, n, ms).also { calls += it }
        if (!spend(ms)) return null
        call.done = true
        return FunResult(say(call.kind, from, n, emptyList()), ms, false)
    }

    override fun partEnd() {
        partEnds++
    }

    override fun whole(audio: FloatArray, from: Int, n: Int, draft: String?, banned: List<String>): FunResult? {
        aborted = false
        val ms = wholeCost(n.toDouble() / config.sampleRate)
        val call = Call('W', now, from, n, ms, banned = banned, draft = draft).also { calls += it }
        if (!spend(ms)) return null
        call.done = true
        return FunResult(say('W', from, n, banned), ms, false)
    }

    override fun abort() {
        aborted = true
    }

    override fun live(text: String) {
        lives += text
    }

    override fun closed(text: String) {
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

        // Han, or the room's filter takes the text for a short English phrase
        private val HAN = mapOf('t' to "听", 'P' to "片", 'W' to "整")
    }
}
