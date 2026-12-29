/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.rs.ffi.RsCalibration
import org.fcitx.fcitx5.android.engine.rs.ffi.RsEndMark
import org.fcitx.fcitx5.android.engine.rs.ffi.RsFailure
import org.fcitx.fcitx5.android.engine.rs.ffi.RsFunCall
import org.fcitx.fcitx5.android.engine.rs.ffi.RsHeard
import org.fcitx.fcitx5.android.engine.rs.ffi.RsLabels
import org.fcitx.fcitx5.android.engine.rs.ffi.RsLoaded
import org.fcitx.fcitx5.android.engine.rs.ffi.RsMessage
import org.fcitx.fcitx5.android.engine.rs.ffi.RsRunConfig
import org.fcitx.fcitx5.android.engine.rs.ffi.RsSensitivity
import org.fcitx.fcitx5.android.engine.rs.ffi.RsSegment
import org.fcitx.fcitx5.android.engine.rs.ffi.RsTaken
import org.fcitx.fcitx5.android.engine.rs.ffi.RsVadAnswer
import org.fcitx.fcitx5.android.engine.rs.ffi.RsVadAsk
import org.fcitx.fcitx5.android.engine.rs.ffi.RsVoiceEngine
import org.fcitx.fcitx5.android.engine.rs.ffi.RsVoiceEvent
import org.fcitx.fcitx5.android.engine.rs.ffi.RsVoiceOp
import org.fcitx.fcitx5.android.engine.rs.RustVoiceRun
import org.fcitx.fcitx5.android.engine.rs.ffi.VoiceLanguage
import org.fcitx.fcitx5.android.input.voice.funasr.FunRecognizer
import org.fcitx.fcitx5.android.input.voice.funasr.FunResult
import org.fcitx.fcitx5.android.uat.FakeRecognizer
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executor
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger
import kotlin.math.sin

/** The executor where the run or the models throw: the talk ends saying so, the microphone stopped, the run let go. */
@RunWith(RobolectricTestRunner::class)
class VoiceListenerTest {

    private object Language : VoiceLanguage {
        override fun boundaries(texts: List<String>): Map<String, List<Int>> = emptyMap()
        override fun logProbs(texts: List<String>): List<Float>? = null
        override fun pick(text: String, before: String, blocked: List<String>): String? = null
        override fun stretches(texts: List<String>) = Unit
        override fun alike(text: String): List<String> = emptyList()
    }

    private class Models(val closeFails: Boolean = false, val vadThrows: Throwable? = null, val funCalls: FunCalls? = null) : VoiceModels {
        var micStops = 0
        var closes = 0
        var aborts = 0
        override val enhanced = funCalls != null
        override fun load(sink: VoiceSink) = Unit
        override fun startMicrophone(sink: VoiceSink) = Unit
        override fun stopMicrophone() {
            micStops++
        }
        var micCloses = 0
        override fun closeMicrophone() {
            micCloses++
        }
        // what the recognizer decodes next, on the next sound fed
        val decoded = ArrayDeque<RsVoiceEvent>()
        override fun vad(asks: List<RsVadAsk>) = asks.map { ask ->
            vadThrows?.let { throw it }
            onVad()
            val loud = ask.forSilero.any { it != 0f }
            RsVadAnswer(loud, ask.odds?.let { if (loud) SPEECH_ODDS else 0f })
        }
        @Volatile
        var onFeed = {}
        @Volatile
        var onVad = {}
        override fun feed(samples: FloatArray): List<RsVoiceEvent> {
            onFeed()
            return decoded.toList().also { decoded.clear() }
        }
        override fun finish(padding: Int) = emptyList<RsVoiceEvent>()
        override fun tag(text: IntArray): RsLabels? = null
        val decodes = AtomicInteger()
        override fun decodeFun(call: RsFunCall, sink: VoiceSink) {
            decodes.incrementAndGet()
            funCalls?.decode(call, sink)
        }
        override fun abortFun() {
            aborts++
            funCalls?.abort()
        }
        override fun close(calibration: RsCalibration?) {
            closes++
            if (closeFails) error("the calibration's file not written")
        }
    }

    private val config = RsRunConfig(asItGoes = false, composes = true, endMark = RsEndMark.AUTO, field = null, polishHinted = emptyList(), enhanced = false, sensitivity = RsSensitivity.NORMAL, marksAsSpaces = false)
    private val run = RustVoiceRun(config, Language, jni = false)
    private val shown = mutableListOf<RsVoiceOp>()
    private val out = object : VoiceListener.Out {
        override fun apply(op: RsVoiceOp) {
            shown += op
        }
        override fun interrupted() = Unit
    }

    // inline, counting each time the listener asks to drain
    private var drains = 0
    private val thread = Executor {
        drains++
        it.run()
    }

    private fun listener(models: Models) = VoiceListener(run, models, out, timed = false, thread, Handler(Looper.getMainLooper())) { 0L }

    @After
    fun letGo() = run.close()

    // speech fed, the recognizer answering [event] for it
    private fun heard(models: Models, listener: VoiceListener, event: RsVoiceEvent) {
        models.decoded += event
        repeat(SPEECH_BLOCKS) { listener.pcm(FloatArray(BLOCK) { SPEECH * sin(it * WAVE) }, 0L, 0L, 0L) }
    }

    private val composed get() = shown.filterIsInstance<RsVoiceOp.Compose>().map { it.composing }

    @Test
    fun whatWasAnsweredBeforeTheAppTookTheTextIsNotShownAfterIt() {
        for (how in listOf(RsTaken.GONE, RsTaken.LEFT)) {
            RustVoiceRun(config, Language, jni = false).use { run ->
                val models = Models()
                val listener = VoiceListener(run, models, out, timed = false, thread, Handler(Looper.getMainLooper())) { 0L }
                listener.push(FIELD)
                listener.push(RsVoiceEvent.Loaded(baseLoaded))
                heard(models, listener, RsVoiceEvent.Partial("明天"))
                shadowOf(Looper.getMainLooper()).idle()
                heard(models, listener, RsVoiceEvent.Partial("明天下午"))
                shown.clear()
                listener.taken(how)
                shadowOf(Looper.getMainLooper()).idle()
                assertEquals("$how: the new words alone", listOf("下午"), composed)
            }
        }
    }

    // the run's thread decoding: the leave comes ahead of what the app did
    @Test
    fun aLeaveTellsFirstWhatTheAppDidWithTheText() {
        for ((how, field) in listOf(RsTaken.GONE to FIELD, RsTaken.LEFT to FIELD, RsTaken.GONE to ANOTHER, RsTaken.LEFT to ANOTHER)) {
            RustVoiceRun(config, Language, jni = false).use { run ->
                val queue = ArrayDeque<Runnable>()
                var decoding = false
                val thread = Executor { if (decoding) queue.addLast(it) else it.run() }
                val models = Models()
                val listener = VoiceListener(run, models, out, timed = false, thread, Handler(Looper.getMainLooper())) { 0L }
                listener.push(FIELD)
                listener.push(RsVoiceEvent.Loaded(baseLoaded))
                heard(models, listener, RsVoiceEvent.Partial("明天"))
                shadowOf(Looper.getMainLooper()).idle()
                decoding = true
                listener.taken(how)
                val left = listener.leave(field)
                val typed = left.ops.filterIsInstance<RsVoiceOp.Commit>().map { it.text } + listOfNotNull(left.untyped)
                assertEquals("$how", emptyList<String>(), typed)
                shown.clear()
                while (queue.isNotEmpty()) queue.removeFirst().run()
                shadowOf(Looper.getMainLooper()).idle()
                assertEquals("$how: nor later", emptyList<RsVoiceOp>(), shown)
            }
        }
    }

    private fun endpoint(text: String, vararg also: String) =
        RsVoiceEvent.Endpoint(RsSegment(text, null), RsHeard(listOf(text) + also, List(also.size + 1) { 0f }, text))

    private val commits get() = shown.filterIsInstance<RsVoiceOp.Commit>().map { it.text }

    // the enhanced voice's last block a cough: what was said before it typed as said, nothing left to commit
    @Test
    fun whatSettledAsTheAppTookTheTextIsGivenThoughTheTalkEndsWithNoCommit() {
        RustVoiceRun(config.copy(asItGoes = true, enhanced = true), Language, jni = false).use { run ->
            val fake = FakeRecognizer().apply { enhanced = true }
            val listener = VoiceListener(run, fake, out, timed = false, thread, Handler(Looper.getMainLooper()))
            listener.push(FIELD)
            listener.start(0L)
            shadowOf(Looper.getMainLooper()).idle()
            fake.heard("今天天气。")
            shadowOf(Looper.getMainLooper()).idle()
            assertEquals("今天天气。", composed.last())
            fake.hearing("今天天气。很好。")
            fake.said += "嗯，"
            val stop = RsVoiceEvent.UserStop(SystemClock.uptimeMillis())
            listener.push(stop)
            fake.told(stop)
            shown.clear()
            listener.taken(RsTaken.GONE)
            shadowOf(Looper.getMainLooper()).idle()
            assertEquals("${shown.filter { it !is RsVoiceOp.Level }}", listOf("今天天气。很好。"), commits)
            assertTrue("cut by what the app took", listener.overtaken)
            assertTrue("$shown", shown.last() is RsVoiceOp.Stop)
        }
    }

    private fun settled(thread: Executor) = CountDownLatch(1).let {
        thread.execute(it::countDown)
        assertTrue("the thread goes on", it.await(WAIT_S, TimeUnit.SECONDS))
        shadowOf(Looper.getMainLooper()).idle()
    }

    // so long that a run doing nothing meanwhile is given up
    private fun hangs() = shadowOf(Looper.getMainLooper()).idleFor(VoiceListener.HUNG_LOOKS * VoiceListener.LOOK_MS, TimeUnit.MILLISECONDS)

    /** A talk whose recognizer's next call does not return till [body] is done, [heard] shown before it. */
    private fun stuck(heard: String?, body: (VoiceListener, Models, () -> Unit) -> Unit) {
        val called = CountDownLatch(1)
        val back = CountDownLatch(1)
        val pushes = Executors.newSingleThreadExecutor()
        val models = Models()
        val listener = VoiceListener(run, models, out, timed = false, pushes, Handler(Looper.getMainLooper())) { 0L }
        try {
            listener.push(FIELD)
            listener.push(RsVoiceEvent.Loaded(baseLoaded))
            heard?.let { heard(models, listener, RsVoiceEvent.Partial(it)) }
            pushes.submit {}.get(WAIT_S, TimeUnit.SECONDS)
            shadowOf(Looper.getMainLooper()).idle()
            models.onFeed = {
                called.countDown()
                back.await(WAIT_S, TimeUnit.SECONDS)
            }
            listener.pcm(FloatArray(BLOCK), 0L, 0L, 0L)
            assertTrue("the recognizer asked", called.await(WAIT_S, TimeUnit.SECONDS))
            body(listener, models) {
                back.countDown()
                repeat(3) { pushes.submit {}.get(WAIT_S, TimeUnit.SECONDS) }
                shadowOf(Looper.getMainLooper()).idle()
            }
        } finally {
            back.countDown()
            pushes.shutdown()
            pushes.awaitTermination(WAIT_S, TimeUnit.SECONDS)
        }
    }

    @Uat("VO-161")
    @Test
    fun theMicrophoneClosesWithoutTheRunSoonAfterTheLift() = stuck("明天") { listener, models, _ ->
        listener.push(RsVoiceEvent.UserStop(0L))
        shadowOf(Looper.getMainLooper()).idleFor(VoiceListener.MIC_MS - 1, TimeUnit.MILLISECONDS)
        assertEquals("the tail is heard", 0, models.micCloses)
        shadowOf(Looper.getMainLooper()).idleFor(1, TimeUnit.MILLISECONDS)
        assertEquals(1, models.micCloses)
        assertEquals("the run has not come to it", 0, models.micStops)
    }

    @Uat("VO-161")
    @Test
    fun theMicrophoneClosesAtOnceWhereNoTailIsHeard() {
        val ends = listOf<(VoiceListener) -> Unit>(
            { it.push(RsVoiceEvent.UserCancel) }, { it.push(RsVoiceEvent.Interrupted(0L)) }, { it.leave(FIELD) },
        )
        for (end in ends) RustVoiceRun(config, Language, jni = false).use { run ->
            val models = Models()
            // a thread that never comes to it
            val listener = VoiceListener(run, models, out, timed = false, {}, Handler(Looper.getMainLooper())) { 0L }
            end(listener)
            assertEquals(1, models.micCloses)
        }
    }

    @Uat("VO-161")
    @Test
    fun aRunThatHangsAfterTheStopIsGivenUpWithWhatWasHeardTypedOnce() = stuck("明天") { listener, _, comesBack ->
        // hung while listened to: the user has not ended it
        hangs()
        assertTrue("$shown", shown.none { it is RsVoiceOp.Commit || it is RsVoiceOp.Stop })
        listener.push(RsVoiceEvent.UserTypeShown(0L))
        hangs()
        fun ended() = shown.filter { it is RsVoiceOp.Commit || it is RsVoiceOp.Stop }
        val given = listOf(RsVoiceOp.Commit("明天"), RsVoiceOp.Stop(RsMessage.CutShort))
        assertEquals(given, ended())
        hangs()
        assertEquals("once", given, ended())
        shown.clear()
        comesBack()
        assertEquals("what it answers is no one's", emptyList<RsVoiceOp>(), shown)
    }

    // on the talks' own thread, as the session's
    @Uat("VO-161")
    @Test
    fun aTalkAfterOneThatHungRunsWhileItHangsAndIsNotTouchedByItComingBack() {
        val hung = VoiceListener.executor
        val called = CountDownLatch(1)
        val back = CountDownLatch(1)
        val main = Handler(Looper.getMainLooper())
        val first = Models()
        val next = Models()
        val nextRun = RustVoiceRun(config, Language, jni = false)
        try {
            val listener = VoiceListener(run, first, out, timed = false, main = main) { 0L }
            listener.push(FIELD)
            listener.push(RsVoiceEvent.Loaded(baseLoaded))
            heard(first, listener, RsVoiceEvent.Partial("明天"))
            settled(hung)
            first.onFeed = {
                called.countDown()
                back.await(WAIT_S, TimeUnit.SECONDS)
            }
            listener.pcm(FloatArray(BLOCK), 0L, 0L, 0L)
            assertTrue("the recognizer asked", called.await(WAIT_S, TimeUnit.SECONDS))
            listener.push(RsVoiceEvent.UserStop(0L))
            hangs()
            assertEquals(listOf("明天"), commits)
            assertEquals("its models let go under its call", 0, first.closes)

            shown.clear()
            val after = VoiceListener(nextRun, next, out, timed = false, main = main) { 0L }
            after.push(FIELD)
            after.push(RsVoiceEvent.Loaded(baseLoaded))
            heard(next, after, RsVoiceEvent.Partial("后天"))
            settled(VoiceListener.executor)
            assertEquals("后天", composed.last())

            val before = shown.size
            back.countDown()
            settled(hung)
            settled(hung)
            assertEquals("the models let go once it is back", 1, first.closes)
            assertEquals("typed by the talk given up", before, shown.size)
            assertEquals("the next talk's microphone", 0, next.micStops + next.micCloses)
        } finally {
            back.countDown()
            nextRun.close()
        }
    }

    /** The one native context every talk's Fun calls run on, as it keeps a part's text and an abort till the next call. */
    private class SharedFun : FunRecognizer {
        val calls = AtomicInteger()
        private val under = AtomicInteger()
        @Volatile
        var together = false
        @Volatile
        var aborted = false
        @Volatile
        var says = ""
        @Volatile
        var onCall = {}
        private var shown = ""

        private fun call(prefix: String): FunResult? {
            calls.incrementAndGet()
            if (under.incrementAndGet() > 1) together = true
            onCall()
            under.decrementAndGet()
            return if (aborted) null else FunResult(prefix + says, 1L, false)
        }

        override fun tick(audio: FloatArray, from: Int, n: Int, final: Boolean) =
            call(shown).also { if (it != null) shown = if (final) "" else it.text }
        override fun partEnd() {
            shown = ""
        }
        override fun whole(audio: FloatArray, from: Int, n: Int, draft: String?, banned: List<String>, hotwords: List<String>) = call("")
        override fun seam(audio: FloatArray, from: Int, n: Int, prefix: String, draft: String?, banned: List<String>, hotwords: List<String>) = call("")
        override fun abort() {
            aborted = true
        }
        override fun resetAbort() {
            aborted = false
        }
    }

    // the enhanced voice: what the old talk had queued goes nowhere near the context, nor does its abort
    @Uat("VO-161")
    @Test
    fun anEnhancedTalkIsNotTouchedByTheHungOneComingBackDuringItsCall() {
        val hung = VoiceListener.executor
        val called = CountDownLatch(1)
        val back = CountDownLatch(1)
        val recognizing = CountDownLatch(1)
        val answers = CountDownLatch(1)
        val voiceFun = Executors.newSingleThreadExecutor()
        val asr = SharedFun()
        val first = Models(funCalls = FunCalls(asr, voiceFun))
        val next = Models(funCalls = FunCalls(asr, voiceFun))
        val enhanced = config.copy(enhanced = true)
        val main = Handler(Looper.getMainLooper())
        val runs = List(2) { RustVoiceRun(enhanced, Language, jni = false) }
        var at = 0L
        fun talk(listener: VoiceListener) = repeat(FUN_BLOCKS) {
            at += BLOCK_MS
            listener.pcm(FloatArray(BLOCK) { SPEECH * sin(it * WAVE) }, at, 0L, 0L)
        }
        fun through(thread: Executor) = repeat(2) {
            settled(voiceFun)
            settled(thread)
        }
        try {
            val listener = VoiceListener(runs[0], first, out, timed = false, main = main) { at }
            listener.push(FIELD)
            listener.push(RsVoiceEvent.Loaded(funLoaded))
            asr.says = "明天"
            talk(listener)
            through(hung)
            assertTrue("heard: $shown", asr.calls.get() > 0 && composed.last().startsWith("明天"))
            first.onVad = {
                called.countDown()
                back.await(WAIT_S, TimeUnit.SECONDS)
            }
            repeat(3) { talk(listener) }
            assertTrue("hung", called.await(WAIT_S, TimeUnit.SECONDS))
            listener.push(RsVoiceEvent.UserStop(at))
            hangs()
            assertEquals(1, commits.size)

            shown.clear()
            val after = VoiceListener(runs[1], next, out, timed = false, main = main) { at }
            after.push(FIELD)
            after.push(RsVoiceEvent.Loaded(funLoaded))
            asr.says = "后天"
            asr.onCall = {
                recognizing.countDown()
                answers.await(WAIT_S, TimeUnit.SECONDS)
            }
            talk(after)
            assertTrue("the next talk's call", recognizing.await(WAIT_S, TimeUnit.SECONDS))
            val asked = first.decodes.get()
            back.countDown()
            repeat(2) { settled(hung) }
            assertTrue("the next talk's call cut off", !asr.aborted)
            asr.onCall = {}
            answers.countDown()
            through(VoiceListener.executor)
            through(hung)
            assertEquals("the old talk's sound asked about", asked, first.decodes.get())
            assertEquals("后天", composed.last())
            assertEquals("the models let go once it is back", 1, first.closes)
            assertTrue("two calls at once", !asr.together)
        } finally {
            back.countDown()
            answers.countDown()
            runs[1].close()
            voiceFun.shutdown()
        }
    }

    // nothing of the session's comes after either
    @Uat("VO-161")
    @Test
    fun aTalkCancelledOrLeftWhileItHangsDoesNotKeepTheThreadFromTheNext() {
        val ends = listOf<(VoiceListener) -> Unit>({ it.push(RsVoiceEvent.UserCancel) }, { it.leave(FIELD) })
        for (end in ends) {
            val hung = VoiceListener.executor
            val called = CountDownLatch(1)
            val back = CountDownLatch(1)
            val main = Handler(Looper.getMainLooper())
            val first = Models()
            val next = Models()
            val runs = List(2) { RustVoiceRun(config, Language, jni = false) }
            try {
                shown.clear()
                val listener = VoiceListener(runs[0], first, out, timed = false, main = main) { 0L }
                listener.push(FIELD)
                listener.push(RsVoiceEvent.Loaded(baseLoaded))
                heard(first, listener, RsVoiceEvent.Partial("明天"))
                settled(hung)
                first.onFeed = {
                    called.countDown()
                    back.await(WAIT_S, TimeUnit.SECONDS)
                }
                listener.pcm(FloatArray(BLOCK), 0L, 0L, 0L)
                assertTrue("the recognizer asked", called.await(WAIT_S, TimeUnit.SECONDS))
                end(listener)
                shadowOf(Looper.getMainLooper()).idle()
                shown.clear()
                hangs()
                assertEquals("typed after the session's end", emptyList<RsVoiceOp>(), shown)

                val after = VoiceListener(runs[1], next, out, timed = false, main = main) { 0L }
                after.push(FIELD)
                after.push(RsVoiceEvent.Loaded(baseLoaded))
                heard(next, after, RsVoiceEvent.Partial("后天"))
                assertTrue("still behind the hung call", VoiceListener.executor !== hung)
                settled(VoiceListener.executor)
                assertEquals("后天", composed.last())
                back.countDown()
                repeat(2) { settled(hung) }
                assertEquals("the models let go once it is back", 1, first.closes)
            } finally {
                back.countDown()
                runs[1].close()
            }
        }
    }

    @Uat("VO-161")
    @Test
    fun aRunHungWithNothingHeardSaysRecognizingFailed() = stuck(null) { listener, _, _ ->
        listener.push(RsVoiceEvent.UserStop(0L))
        hangs()
        assertEquals(listOf(RsVoiceOp.Stop(RsMessage.RecognitionFailed)), shown.filter { it is RsVoiceOp.Commit || it is RsVoiceOp.Stop })
    }

    @Uat("VO-161")
    @Test
    fun aRunThatGetsOnIsNotGivenUpHoweverLong() {
        val listener = listener(Models())
        listener.push(FIELD)
        listener.push(RsVoiceEvent.UserStop(0L))
        repeat(2) { hangs() }
        assertTrue("$shown", shown.none { it is RsVoiceOp.Stop })
    }

    // the run busy past the leave's wait, not told of either: once, not again as it answers
    @Test
    fun aLeaveThatCannotWaitGivesWhatSettledAsTheAppTookTheText() {
        val asking = CountDownLatch(1)
        val answer = CountDownLatch(1)
        val busy = object : VoiceLanguage by Language {
            override fun logProbs(texts: List<String>): List<Float>? {
                asking.countDown()
                answer.await(WAIT_S, TimeUnit.SECONDS)
                return null
            }
        }
        val run = RustVoiceRun(config.copy(asItGoes = true), busy, jni = false)
        val pushes = Executors.newSingleThreadExecutor()
        try {
            val models = Models()
            val listener = VoiceListener(run, models, out, timed = false, pushes, Handler(Looper.getMainLooper())) { 0L }
            fun settled() = pushes.submit {}.get(WAIT_S, TimeUnit.SECONDS)
            listener.push(FIELD)
            listener.push(RsVoiceEvent.Loaded(baseLoaded))
            heard(models, listener, RsVoiceEvent.Partial("今天"))
            settled()
            shadowOf(Looper.getMainLooper()).idle()
            heard(models, listener, endpoint("今天天气，"))
            settled()
            heard(models, listener, endpoint("很好，"))
            settled()
            heard(models, listener, RsVoiceEvent.Partial("我们走"))
            settled()
            listener.push(endpoint("我们走吧", "我们走把"))
            assertTrue("the run asks the engine", asking.await(WAIT_S, TimeUnit.SECONDS))
            listener.taken(RsTaken.GONE)
            val left = listener.leave(FIELD).ops.filterIsInstance<RsVoiceOp.Commit>().map { it.text }
            assertEquals(listOf("今天天气，很好，我们走"), left)
            assertTrue("cut by what the app took", listener.overtaken)
            shown.clear()
            answer.countDown()
            repeat(3) { settled() }
            shadowOf(Looper.getMainLooper()).idle()
            assertTrue("$shown", commits.none { "今天" in it })
        } finally {
            answer.countDown()
            pushes.shutdown()
            pushes.awaitTermination(WAIT_S, TimeUnit.SECONDS)
            run.close()
        }
    }

    // another field already: none of it known yet, it comes once the engine answers
    @Test
    fun aLeaveThatCannotWaitForAnotherFieldHandsTheTextBackLate() {
        val asking = CountDownLatch(1)
        val answer = CountDownLatch(1)
        val busy = object : VoiceLanguage by Language {
            override fun logProbs(texts: List<String>): List<Float>? {
                asking.countDown()
                answer.await(WAIT_S, TimeUnit.SECONDS)
                return null
            }
        }
        val run = RustVoiceRun(config, busy, jni = false)
        val pushes = Executors.newSingleThreadExecutor()
        try {
            val models = Models()
            val listener = VoiceListener(run, models, out, timed = false, pushes, Handler(Looper.getMainLooper())) { 0L }
            listener.push(FIELD)
            listener.push(RsVoiceEvent.Loaded(baseLoaded))
            heard(models, listener, RsVoiceEvent.Partial(""))
            val text = "明天下午三点开会"
            listener.push(RsVoiceEvent.Endpoint(RsSegment(text, null), RsHeard(listOf(text, "明天下午三点开灰"), listOf(0f, 0f), text)))
            assertTrue("the run asks the engine", asking.await(WAIT_S, TimeUnit.SECONDS))
            val left = listener.leave(ANOTHER)
            assertTrue("late", left.late)
            assertEquals(null, left.untyped)
            assertTrue(left.ops.none { it is RsVoiceOp.Commit })
            answer.countDown()
            repeat(3) { pushes.submit {}.get(WAIT_S, TimeUnit.SECONDS) }
            shown.clear()
            shadowOf(Looper.getMainLooper()).idle()
            val late = shown.filterIsInstance<RsVoiceOp.Commit>().single().text
            assertTrue(late, late.startsWith("明天下午三点开"))
            assertTrue("$shown", shown.last() is RsVoiceOp.Stop)
        } finally {
            answer.countDown()
            pushes.shutdown()
            pushes.awaitTermination(WAIT_S, TimeUnit.SECONDS)
            run.close()
        }
    }

    @Test
    fun aLeaveThatCannotWaitDoesNotTypeAgainWhatTheAppTook() {
        val asking = CountDownLatch(1)
        val answer = CountDownLatch(1)
        // the closing segment's hypotheses scored while the engine is busy: the run held past the leave's wait
        val busy = object : VoiceLanguage by Language {
            override fun logProbs(texts: List<String>): List<Float>? {
                asking.countDown()
                answer.await(WAIT_S, TimeUnit.SECONDS)
                return null
            }
        }
        val run = RustVoiceRun(config, busy, jni = false)
        val pushes = Executors.newSingleThreadExecutor()
        try {
            val models = Models()
            val listener = VoiceListener(run, models, out, timed = false, pushes, Handler(Looper.getMainLooper())) { 0L }
            fun settled() = pushes.submit {}.get(WAIT_S, TimeUnit.SECONDS)
            listener.push(RsVoiceEvent.FieldInfo(sameField = true, password = false, ownsComposing = true))
            listener.push(RsVoiceEvent.Loaded(baseLoaded))
            heard(models, listener, RsVoiceEvent.Partial("明天下午"))
            settled()
            shadowOf(Looper.getMainLooper()).idle()
            assertTrue("composed: $shown", shown.any { it is RsVoiceOp.Compose })
            // the app sends what composed: nothing shown for it, yet leaving now types nothing
            listener.taken(RsTaken.GONE)
            settled()
            val segment = RsSegment("明天下午三点开会", null)
            // in the tail: no sound's push (and its level) between the app taking it and the leave
            listener.push(RsVoiceEvent.Endpoint(segment, RsHeard(listOf(segment.text, "明天下午三点开灰"), listOf(0f, 0f), segment.text)))
            assertTrue("the run asks the engine", asking.await(WAIT_S, TimeUnit.SECONDS))
            val ops = listener.leave(FIELD).ops
            assertEquals("nothing typed again", emptyList<RsVoiceOp>(), ops.filterIsInstance<RsVoiceOp.Commit>())
        } finally {
            answer.countDown()
            pushes.shutdown()
            pushes.awaitTermination(WAIT_S, TimeUnit.SECONDS)
            run.close()
        }
    }

    @Test
    fun aPushThrowingOtherThanTheEnginesErrorEndsTheTalkAndTheExecutorGoesOn() {
        val models = Models()
        val listener = listener(models)
        // a push on a run let go throws IllegalStateException, as the JNI door's checks do
        run.close()
        listener.push(RsVoiceEvent.Tick(1))
        shadowOf(Looper.getMainLooper()).idle()
        assertEquals("the microphone stopped", 1, models.micStops)
        assertEquals(listOf<RsVoiceOp>(RsVoiceOp.Stop(RsMessage.RecognitionFailed)), shown)
        assertEquals(1, models.closes)
        assertEquals("a Fun call under way told to stop", 1, models.aborts)
        val before = drains
        listener.push(RsVoiceEvent.Tick(2))
        assertEquals("later pushes still drained", before + 1, drains)
    }

    @Test
    fun aModelThrowingAnErrorEndsTheTalkNotTheProcess() {
        val models = Models(vadThrows = OutOfMemoryError("silero"))
        val listener = listener(models)
        listener.push(RsVoiceEvent.Loaded(baseLoaded))
        listener.pcm(FloatArray(BLOCK) { SPEECH * sin(it * WAVE) }, 0L, 0L, 0L)
        shadowOf(Looper.getMainLooper()).idle()
        assertEquals(RsVoiceOp.Stop(RsMessage.RecognitionFailed), shown.last())
        assertEquals(1, models.closes)
    }

    @Test
    fun whatLeavingAnswersIsHandedBackNotShownAgain() {
        val models = Models()
        val listener = listener(models)
        listener.push(RsVoiceEvent.FieldInfo(sameField = true, password = false, ownsComposing = true))
        listener.push(RsVoiceEvent.Loaded(baseLoaded))
        heard(models, listener, RsVoiceEvent.Partial("明天下午"))
        shadowOf(Looper.getMainLooper()).idle()
        val before = shown.toList()
        val ops = listener.leave(FIELD).ops
        assertTrue("the talk ends: $ops", ops.any { it is RsVoiceOp.Stop })
        shadowOf(Looper.getMainLooper()).idle()
        assertEquals("done by the caller only", before, shown)
    }

    @Test
    fun theModelsFailingToCloseStillLetTheRunGo() {
        val models = Models(closeFails = true)
        val listener = listener(models)
        listener.push(RsVoiceEvent.Failed(RsFailure.NO_MODEL))
        shadowOf(Looper.getMainLooper()).idle()
        assertEquals(1, models.closes)
        assertEquals(RsVoiceOp.Stop(RsMessage.NoModel), shown.last())
        assertThrows("the run let go", IllegalStateException::class.java) { run.over }
    }

    private companion object {
        const val WAIT_S = 10L
        const val BLOCK = 1600
        const val BLOCK_MS = 100L
        const val SPEECH_BLOCKS = 3
        // past the 2 s a tick is due after
        const val FUN_BLOCKS = 25
        const val SPEECH = 0.1f
        const val WAVE = 0.3f
        const val SPEECH_ODDS = 0.9f
        val baseLoaded = RsLoaded(
            RsVoiceEngine.BASE, null, funMarksStrip = false, units = false, writing = emptyList(), homophones = null,
            blocked = emptyList(), held = emptyList(), calibration = RsCalibration(0.0, 0.0, 0.0, 0),
        )
        val funLoaded = baseLoaded.copy(engine = RsVoiceEngine.FUN)
    }
}

// the talk's own, still
private val FIELD = RsVoiceEvent.FieldInfo(sameField = true, password = false, ownsComposing = true)

private val ANOTHER = RsVoiceEvent.FieldInfo(sameField = false, password = false, ownsComposing = true)
