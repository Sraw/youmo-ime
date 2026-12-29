/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import org.fcitx.fcitx5.android.engine.rs.ffi.RsCalibration
import org.fcitx.fcitx5.android.engine.rs.ffi.RsFailure
import org.fcitx.fcitx5.android.engine.rs.ffi.RsFunCall
import org.fcitx.fcitx5.android.engine.rs.ffi.RsFunCallKind
import org.fcitx.fcitx5.android.engine.rs.ffi.RsFunResult
import org.fcitx.fcitx5.android.engine.rs.ffi.RsHeard
import org.fcitx.fcitx5.android.engine.rs.ffi.RsLabels
import org.fcitx.fcitx5.android.engine.rs.ffi.RsLoaded
import org.fcitx.fcitx5.android.engine.rs.ffi.RsPolishTags
import org.fcitx.fcitx5.android.engine.rs.ffi.RsSegment
import org.fcitx.fcitx5.android.engine.rs.ffi.RsTier
import org.fcitx.fcitx5.android.engine.rs.ffi.RsVadAnswer
import org.fcitx.fcitx5.android.engine.rs.ffi.RsVadAsk
import org.fcitx.fcitx5.android.engine.rs.ffi.RsVoiceEngine
import org.fcitx.fcitx5.android.engine.rs.ffi.RsVoiceEvent
import org.fcitx.fcitx5.android.engine.rs.ffi.RsWritingRule
import org.fcitx.fcitx5.android.input.voice.VoiceListener
import org.fcitx.fcitx5.android.input.voice.VoiceModels
import org.fcitx.fcitx5.android.input.voice.VoiceSession
import org.fcitx.fcitx5.android.input.voice.VoiceSink
import org.fcitx.fcitx5.android.input.voice.VoiceWriting
import java.util.concurrent.Executor
import kotlin.math.sin

/**
 * The microphone and the models behind the real talk (`youmo-voice`'s, every decision after them the app's own): what
 * [heard] and [hearing] give is what the recognizer decodes from the next sound, [said] what it decodes as the talk's
 * tail ends, [held] keeping that tail recording till [release] or a cut (or the capture's own give-up, a second with
 * no sound). The base recognizer unless [enhanced]; no tagger unless [polish] gives one.
 */
class FakeRecognizer : VoiceModels {
    lateinit var sink: VoiceSink
    val said = mutableListOf<String>()

    /** The tagger's tags and labels; null: none, the text as recognized. */
    var polish: Pair<RsPolishTags, (IntArray) -> RsLabels>? = null

    var opened = 0
    var held = false
    var cuts = 0
    var finishes = 0
    var closes = 0
    var stoppedAt: Long? = null

    /** a recognizer that never comes back, even cut: the session's 15 s give-up ends it */
    var stuck = false

    /** the enhanced voice's call still running as the native one does when aborted: answered only by [answerHeld] */
    var slowFun = false

    /** the enhanced voice's call throwing as it is made, a native error never answered */
    var funThrows = false
    var aborts = 0
    val funHeld get() = heldCall != null

    /** "funText" and "close" as they came: the models let go under a running Fun call crash */
    val order = mutableListOf<String>()

    /** the tagger failing once the talk is stopped: what is typed is the raw text */
    var finishRaw = false

    /** the tagger failing on everything */
    var tagFails = false

    var polishNotLoaded = false

    /** 语音写法's rules as the models are handed over with them. */
    var writing: List<VoiceWriting.Rule> = emptyList()

    /** false: the first sample not zero only when [on] says so */
    var warm = true

    /** false: the models' read told only by [loading] and [loaded] */
    var modelsIn = true

    /** Fun-ASR-Nano's talk (FunTalk in Rust): blocks closed at pauses, recognized whole. */
    override var enhanced = false

    private val main = Handler(Looper.getMainLooper())
    private val decoded = ArrayDeque<RsVoiceEvent>()
    // the segment under way's text, the end's if nothing more was said
    private var partial = ""
    private var stopped = false
    private var micOpen = false
    private var closed = false

    // the enhanced voice's: the text its next calls answer, the call held while [stuck]
    private var funText = ""
    private var heldCall: Pair<RsFunCall, VoiceSink>? = null

    /** The platform detector's threshold the last session asked for (灵敏度). */
    var threshold: Float? = null

    // the causes said already are the process's
    init {
        VoiceSession.polishHinted.clear()
    }

    /** Behind the next sessions, every push on the test's thread at once. */
    fun install(audio: (android.media.AudioManager?) -> Unit = {}) {
        VoiceSession.models = { _, given, threshold ->
            audio(given)
            this.threshold = threshold
            hintAsBefore()
            this
        }
        VoiceSession.thread = Executor { it.run() }
        VoiceSession.told = ::told
    }

    // no tagger and nothing said of it, as a recognizer without one; a test that wants it said sets [polishNotLoaded]
    private var hintedLoad = false

    private fun hintAsBefore() {
        if (polish == null && !polishNotLoaded) {
            if (VoiceSession.polishHinted.add(VoiceSession.PolishFailure.LOAD)) hintedLoad = true
        } else if (hintedLoad) {
            VoiceSession.polishHinted.remove(VoiceSession.PolishFailure.LOAD)
            hintedLoad = false
        }
    }

    /** What the user did, after the talk was told of it; [install] has the session tell it. */
    fun told(event: RsVoiceEvent) {
        when (event) {
            is RsVoiceEvent.UserStop -> stoppedAt(event.now)
            // the talk goes on only for what its models' load held up
            is RsVoiceEvent.UserTypeShown -> if (micOpen) stoppedAt(event.now)
            is RsVoiceEvent.Interrupted -> if (stopped) cuts++
            else -> Unit
        }
    }

    private fun stoppedAt(now: Long) {
        if (stopped) return
        stopped = true
        finishes++
        stoppedAt = now
        if (!held) tail()
    }

    override fun load(sink: VoiceSink) {
        this.sink = sink
        if (modelsIn) main.post { loaded() }
    }

    override fun startMicrophone(sink: VoiceSink) {
        this.sink = sink
        opened++
        micOpen = true
        stopped = false
        closed = false
        finalOwed = false
        partial = ""
        decoded.clear()
        funText = ""
        if (warm) main.post { on() }
    }

    override fun closeMicrophone() = stopMicrophone()

    override fun stopMicrophone() {
        micOpen = false
    }

    /** The first sound not zero; the enhanced voice's a second of it, as it cuts no block from less. */
    fun on() = if (enhanced) sound(loud = true, blocks = SPEECH_BLOCKS) else sound(loud = true, amplitude = FAINT)

    fun loading() = sink.loading()

    fun loaded() = sink.loaded(
        RsLoaded(
            if (enhanced) RsVoiceEngine.FUN else RsVoiceEngine.BASE,
            if (polishNotLoaded) null else polish?.first,
            funMarksStrip = false, units = false, writing = writing.map { RsWritingRule(it.said, it.written, it.afterNumber) }, homophones = null, blocked = emptyList(), held = emptyList(),
            calibration = RsCalibration(0.0, 0.0, 0.0, 0),
        )
    )

    /** 2 s of zeroes. */
    fun silent() = repeat(SILENT_BLOCKS) { sound(loud = false) }

    fun fail(why: RsFailure) = sink.failed(why)

    /** Another app took the sound. */
    fun interrupted() = sink.interrupted()

    /** The phone hot: the enhanced voice part by part from here, which it says. */
    fun hot() = sink.heat(RsTier.PART_BY_PART)

    /** A segment closed as [raw], [also] below it in the n-best (the enhanced voice: a block, its pause after it). */
    fun heard(raw: String, also: List<String> = emptyList()) {
        if (enhanced) {
            funText += raw
            sound(loud = true, blocks = SPEECH_BLOCKS)
            sound(loud = false, blocks = PAUSE_BLOCKS)
        } else {
            partial = ""
            decoded += RsVoiceEvent.Endpoint(RsSegment(raw, null), RsHeard(listOf(raw) + also, List(also.size + 1) { 0f }, raw))
            sound(loud = true)
        }
    }

    /** What is decoded so far of the segment under way. */
    fun hearing(raw: String) {
        if (enhanced) {
            funText = raw
            sound(loud = true, blocks = SPEECH_BLOCKS)
        } else {
            partial = raw
            decoded += RsVoiceEvent.Partial(raw)
            sound(loud = true)
        }
    }

    /** [seconds] of speech, its blocks closed at pauses: the enhanced voice falling behind while [stuck]. */
    fun talkFor(seconds: Int) = repeat(seconds) {
        sound(loud = true, blocks = SPEECH_BLOCKS)
        sound(loud = false, blocks = PAUSE_BLOCKS)
    }

    /** The Fun call held while [stuck] answered now; the next held too while it still is. */
    fun answerHeld() {
        heldCall?.let { (call, sink) ->
            heldCall = null
            answer(call, sink)
        }
    }

    /** The tail recorded to its end: what was [said] is decoded; a held Fun call answered. */
    fun release() {
        held = false
        if (finalOwed && !stuck) {
            finalOwed = false
            decodedToTheEnd().forEach((sink as VoiceListener)::push)
        }
        heldCall?.let { (call, sink) ->
            heldCall = null
            answer(call, sink)
        }
        if (stopped && micOpen && !closed) tail()
    }

    // past the tail's 0.3 s at once: the capture ends
    private fun tail() {
        if (enhanced) funText += said.joinToString("").also { said.clear() }
        sound(loud = false, blocks = TAIL_BLOCKS)
    }

    // [amplitude]: speech's at a phone's distance, or the faint first sound of a microphone that is on
    private fun sound(loud: Boolean, blocks: Int = 1, amplitude: Float = SPEECH) {
        repeat(blocks) {
            if (!micOpen) return
            val samples = FloatArray(BLOCK) { if (loud) amplitude * sin(it * 0.3f) else 0f }
            sink.pcm(samples, SystemClock.uptimeMillis())
        }
    }

    override fun vad(asks: List<RsVadAsk>): List<RsVadAnswer> = asks.map { ask ->
        val loud = ask.forSilero.any { it != 0f }
        RsVadAnswer(loud, ask.odds?.let { if (loud) SPEECH_ODDS else QUIET_ODDS })
    }

    override fun feed(samples: FloatArray): List<RsVoiceEvent> = decoded.toList().also { decoded.clear() }

    override fun finish(padding: Int): List<RsVoiceEvent> {
        if (stuck) {
            finalOwed = true
            return emptyList()
        }
        return decodedToTheEnd()
    }

    // what a stuck recognizer owes, told once it is not
    private var finalOwed = false

    private fun decodedToTheEnd(): List<RsVoiceEvent> {
        val out = decoded.toList().toMutableList()
        decoded.clear()
        val last = said.removeLastOrNull() ?: partial
        partial = ""
        said.forEach { out += RsVoiceEvent.Endpoint(RsSegment(it, null), RsHeard(listOf(it), listOf(0f), it)) }
        said.clear()
        out += RsVoiceEvent.Final(RsSegment(last, null), RsHeard(listOf(last), listOf(0f), last))
        return out
    }

    override fun tag(text: IntArray): RsLabels? {
        if (tagFails || finishRaw && stopped) return null
        return polish?.second?.invoke(text)
    }

    override fun decodeFun(call: RsFunCall, sink: VoiceSink) {
        if (funThrows) error("fun call failed")
        if (stuck || slowFun) {
            heldCall = call to sink
            return
        }
        answer(call, sink)
    }

    private fun answer(call: RsFunCall, sink: VoiceSink) {
        val final = call.kind !is RsFunCallKind.Tick || (call.kind as RsFunCallKind.Tick).isFinal
        val text = funText
        if (final) funText = ""
        order += "funText"
        sink.funText(RsFunResult(text, FUN_MS, false), false)
    }

    override fun abortFun() {
        aborts++
        if (slowFun) return
        heldCall?.let { (_, sink) ->
            heldCall = null
            order += "funText"
            sink.funText(null, false)
        }
    }

    override fun close(calibration: RsCalibration?) {
        closes++
        order += "close"
        closed = true
        micOpen = false
    }

    companion object {
        /** A tagger that keeps every character as it is, and fails as any does. */
        val KEEPING = polishTags(listOf(""), listOf("none")) to { w: IntArray -> labels(IntArray(w.size), IntArray(w.size)) }

        // the tagger's ops: polish.rs reads the first two as these
        const val KEEP = 0
        const val DEL = 1

        fun polishTags(afters: List<String>, nums: List<String>) = RsPolishTags(listOf("keep", "del"), afters, nums, guard = true)

        fun labels(op: IntArray, after: IntArray, num: IntArray = IntArray(op.size)) = RsLabels(op.asList(), after.asList(), num.asList())

        private const val BLOCK = 1600
        private const val SPEECH = 0.1f
        private const val FAINT = 0.0005f
        private const val SILENT_BLOCKS = 21
        private const val TAIL_BLOCKS = 4
        private const val SPEECH_BLOCKS = 10
        private const val PAUSE_BLOCKS = 13
        private const val SPEECH_ODDS = 0.9f
        private const val QUIET_ODDS = 0.05f
        private const val FUN_MS = 100L

        /** After each test: the sessions' microphone the device's again. */
        fun uninstall() {
            VoiceSession.models = null
            VoiceSession.thread = null
            VoiceSession.told = null
        }
    }
}
