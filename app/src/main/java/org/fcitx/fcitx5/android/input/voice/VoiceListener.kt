/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.isActive
import org.fcitx.fcitx5.android.engine.rs.EngineException
import org.fcitx.fcitx5.android.engine.rs.RsFailure
import org.fcitx.fcitx5.android.engine.rs.RsFunResult
import org.fcitx.fcitx5.android.engine.rs.RsHint
import org.fcitx.fcitx5.android.engine.rs.RsLoaded
import org.fcitx.fcitx5.android.engine.rs.RsMessage
import org.fcitx.fcitx5.android.engine.rs.RsTier
import org.fcitx.fcitx5.android.engine.rs.RsVoiceEvent
import org.fcitx.fcitx5.android.engine.rs.RsVoiceOp
import org.fcitx.fcitx5.android.engine.rs.RustVoiceRun
import timber.log.Timber
import java.util.Locale
import java.util.concurrent.ConcurrentLinkedQueue
import java.util.concurrent.Executor
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.locks.ReentrantLock
import kotlin.concurrent.withLock

/**
 * One talk's executor: `youmo-voice`'s [run] decides, this does what it answers. The microphone and the models
 * ([models]) on [thread], one push at a time and each model's answer pushed back before the next event; what the
 * user sees ([Out]) on the main thread, in order. Pushed from any thread; [leave] from the main thread only.
 */
class VoiceListener(
    private val run: RustVoiceRun,
    private val models: VoiceModels,
    private val out: Out,
    private val timed: Boolean,
    private val thread: Executor = THREAD,
    private val main: Handler = Handler(Looper.getMainLooper()),
    private val clock: () -> Long = SystemClock::uptimeMillis,
) : VoiceSink {

    /** On the main thread. */
    interface Out {
        /** Show, Compose, Commit, Level, Hint and Stop, as the run answered them; Stop the last. */
        fun apply(op: RsVoiceOp)

        /** Another app took the sound. */
        fun interrupted()
    }

    // the run's pushes and what they answer for the main thread, taken together so [leave] sees all answered before it
    private val pushLock = ReentrantLock()
    private val uiLock = Any()
    private val ui = ArrayDeque<RsVoiceOp>()
    private val tasks = ConcurrentLinkedQueue<() -> Unit>()
    private val draining = AtomicBoolean()

    // [thread]'s, but [closed] (under [pushLock])
    private var closed = false
    private var stopped = false
    private var funCalls = 0

    private val stats = Stats()

    /** The models load and the microphone opens; uptime ms of the press, [startedAt], for the log. */
    fun start(startedAt: Long) {
        stats.startedAt = startedAt
        models.load(this)
        models.startMicrophone(this)
    }

    fun push(event: RsVoiceEvent) = serial { pushNow(event) }

    /**
     * The field is being left, its connection about to go: the run told now, on this thread, and what it answers
     * (with what was answered before it and not yet shown) handed back to do at once. Null when a push under way
     * held the run too long (asking the engine): it is told as any event then.
     */
    fun leave(): List<RsVoiceOp>? {
        if (!pushLock.tryLock(LEAVE_WAIT_MS, TimeUnit.MILLISECONDS)) {
            Timber.w("voice leave: the run busy, told later")
            push(RsVoiceEvent.Leaving)
            return null
        }
        try {
            val before = synchronized(uiLock) { ui.toList().also { ui.clear() } }
            if (closed) return before
            val ops = pushed(RsVoiceEvent.Leaving) ?: return before
            serial { for (op in ops) runOp(op, ArrayDeque()) }
            return before + ops.filter(::forMain)
        } finally {
            pushLock.unlock()
        }
    }

    override fun loading() = push(RsVoiceEvent.Loading)

    override fun loaded(loaded: RsLoaded) = push(RsVoiceEvent.Loaded(loaded))

    override fun failed(why: RsFailure) = push(RsVoiceEvent.Failed(why))

    override fun pcm(samples: FloatArray, now: Long, framePosition: Long, nanoTime: Long) =
        push(RsVoiceEvent.Pcm(samples, now, framePosition, nanoTime))

    // at once where told on the main thread (the focus's listener): a lift right after must see it
    override fun interrupted() {
        if (Looper.myLooper() == main.looper) out.interrupted() else main.post { out.interrupted() }
    }

    override fun heat(tier: RsTier) = push(RsVoiceEvent.Heat(tier))

    override fun funText(result: RsFunResult?, paced: Boolean) = serial {
        funCalls--
        pushNow(RsVoiceEvent.FunText(result, paced, clock()))
        closeIfDone()
    }

    override fun funFailed(e: Throwable) = serial {
        funCalls--
        Timber.w(e, "voice fun")
        pushNow(RsVoiceEvent.Failed(RsFailure.RECOGNITION))
        closeIfDone()
    }

    private fun serial(task: () -> Unit) {
        tasks += task
        schedule()
    }

    private fun schedule() {
        if (draining.compareAndSet(false, true)) thread.execute(::drain)
    }

    private fun drain() {
        while (true) {
            val task = tasks.poll() ?: break
            try {
                task()
            } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
                // the executor's own bug: the talk ends saying so, not the keyboard
                Timber.w(e, "voice")
                pushNow(RsVoiceEvent.Failed(RsFailure.RECOGNITION))
            }
        }
        draining.set(false)
        if (tasks.isNotEmpty()) schedule()
    }

    // as the reference executor (youmo-voice's tests/run.rs): every op of a push done, then the events they made, in order
    private fun pushNow(first: RsVoiceEvent) {
        val pending = ArrayDeque<RsVoiceEvent>().apply { add(first) }
        while (pending.isNotEmpty()) {
            val ops = pushLock.withLock { if (closed) null else pushed(pending.removeFirst()) } ?: return
            for (op in ops) runOp(op, pending)
        }
    }

    // under [pushLock]; null once the run panicked, told as recognizing's failure
    private fun pushed(event: RsVoiceEvent): List<RsVoiceOp>? {
        stats.event(event, clock())
        val at = System.nanoTime()
        val ops = try {
            stats.closing = event is RsVoiceEvent.Endpoint || event is RsVoiceEvent.Final
            run.push(event)
        } catch (e: EngineException) {
            Timber.w(e, "voice run")
            listOf(RsVoiceOp.StopMic, RsVoiceOp.Stop(RsMessage.RecognitionFailed))
        }
        stats.pushed(event, System.nanoTime() - at)
        val shown = ops.filter(::forMain)
        if (shown.isNotEmpty()) {
            synchronized(uiLock) { ui.addAll(shown) }
            main.post(showUi)
        }
        return ops
    }

    private val showUi = Runnable {
        val ops = synchronized(uiLock) { ui.toList().also { ui.clear() } }
        for (op in ops) out.apply(op)
    }

    private fun forMain(op: RsVoiceOp) = when (op) {
        is RsVoiceOp.Show, is RsVoiceOp.Compose, is RsVoiceOp.Commit, is RsVoiceOp.Level, is RsVoiceOp.Hint, is RsVoiceOp.Stop -> true
        else -> false
    }

    private fun runOp(op: RsVoiceOp, pending: ArrayDeque<RsVoiceEvent>) {
        try {
            if (!modelOp(op, pending)) noteOp(op)
        } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
            // a model's native error is the talk's to show, not the keyboard's to crash on
            Timber.w(e, "voice model")
            pending.clear()
            pending += RsVoiceEvent.Failed(RsFailure.RECOGNITION)
        }
    }

    // false: not the models' to do
    private fun modelOp(op: RsVoiceOp, pending: ArrayDeque<RsVoiceEvent>): Boolean {
        when (op) {
            is RsVoiceOp.RunVad -> pending += RsVoiceEvent.Vad(models.vad(op.asks))
            is RsVoiceOp.FeedStream -> {
                val at = clock()
                pending.addAll(models.feed(op.samples))
                stats.acceptMax = maxOf(stats.acceptMax, clock() - at)
            }
            is RsVoiceOp.FinishStream -> {
                stats.drainedAt = clock()
                pending.addAll(models.finish(op.padding.toInt()))
                stats.tailDecodedAt = clock()
            }
            is RsVoiceOp.DecodeFun -> {
                funCalls++
                models.decodeFun(op.call, this)
            }
            is RsVoiceOp.AbortFun -> models.abortFun()
            is RsVoiceOp.RunTagger -> pending += RsVoiceEvent.Tagged(models.tag(op.text.toIntArray()))
            is RsVoiceOp.StopMic -> {
                models.stopMicrophone()
                if (stats.capturedAt == 0L) stats.capturedAt = clock()
            }
            else -> return false
        }
        return true
    }

    private fun noteOp(op: RsVoiceOp) {
        when (op) {
            is RsVoiceOp.Log -> log(op.line)
            is RsVoiceOp.Hint -> if (op.hint == RsHint.READY) stats.ready(clock())?.let { if (timed) Timber.d(it) }
            is RsVoiceOp.Show -> if (stats.shownAt == 0L && op.text.isNotEmpty()) stats.shownAt = clock()
            is RsVoiceOp.Stop -> {
                stopped = true
                if (timed) stats.timingLine(models.heatLine(), clock())?.let { Timber.d(it) }
                closeIfDone()
            }
            else -> Unit
        }
    }

    private fun log(line: String) {
        when {
            // every build: what a tester's log needs to tell a deaf VAD from a dropped segment
            line.startsWith("voice talk:") -> {
                if (line.contains("end=done")) stats.saidAt = clock()
                Timber.i(line)
            }
            // the app's numbers go after the enhanced voice's, once the text is in
            line.startsWith("voice timing: engine=fun") -> {
                stats.funLine = line
                stats.tailDecodedAt = clock()
            }
            line.startsWith("voice capture:") -> if (timed) Timber.d(line + models.vadLine())
            else -> if (timed) Timber.d(line)
        }
    }

    // the models let go only once no Fun call runs on them: freeing the native context under one crashes
    private fun closeIfDone() {
        if (!stopped || funCalls > 0) return
        val first = pushLock.withLock { (!closed).also { closed = true } }
        if (!first) return
        if (timed) Timber.d(stats.pushLine())
        val calibration = try {
            run.calibrationAfter()
        } catch (e: EngineException) {
            Timber.w(e, "voice calibration")
            null
        }
        models.close(calibration)
        run.close()
    }

    /** The talk's numbers for the log; [thread]'s but [startedAt]. */
    private inner class Stats {
        @Volatile
        var startedAt = 0L
        var readyAt = 0L
        var shownAt = 0L
        var liftAt = 0L
        var capturedAt = 0L
        var drainedAt = 0L
        var tailDecodedAt = 0L
        var saidAt = 0L
        var acceptMax = 0L
        var funLine: String? = null

        // the user's words of the closed stretches (an Endpoint's or the Final's push), and of what showed
        var closing = false
        var pickMs = 0L
        var pickMaxMs = 0L
        var livePickMs = 0L
        var livePicks = 0

        // the pushes the microphone makes 30 times a second: the reads and silero's answers, with no engine asked
        private val hot = LongArray(HOT_KEPT)
        private var hots = 0
        private var hotMost = 0L

        fun event(event: RsVoiceEvent, now: Long) {
            if (liftAt == 0L && (event is RsVoiceEvent.UserStop || event is RsVoiceEvent.Interrupted)) liftAt = now
        }

        fun pushed(event: RsVoiceEvent, ns: Long) {
            if (event !is RsVoiceEvent.Pcm && event !is RsVoiceEvent.Vad) return
            hot[hots % HOT_KEPT] = ns
            hots++
            hotMost = maxOf(hotMost, ns)
        }

        fun picked(ms: Long) {
            if (closing) {
                pickMs += ms
                pickMaxMs = maxOf(pickMaxMs, ms)
            } else {
                livePickMs += ms
                livePicks++
            }
        }

        fun ready(now: Long): String? {
            if (readyAt != 0L) return null
            readyAt = now
            return "voice ready: fromStartMs=${now - startedAt}"
        }

        fun pushLine(): String {
            val kept = hot.copyOf(minOf(hots, HOT_KEPT)).also { it.sort() }
            fun at(q: Double) = if (kept.isEmpty()) 0L else kept[((kept.size - 1) * q).toInt()] / NS_PER_US
            return "voice push: n=$hots medianUs=${at(MEDIAN)} p99Us=${at(P99)} maxUs=${hotMost / NS_PER_US}"
        }

        // null for a talk that ended before its text came: a closed or failed talk's timing is no one's question
        fun timingLine(heat: String, now: Long): String? {
            if (saidAt == 0L) return null
            val firstShown = if (shownAt > 0 && readyAt > 0) shownAt - readyAt else -1
            val stopToClosed = if (liftAt > 0 && capturedAt > 0) capturedAt - liftAt else -1
            val stopToSaid = if (liftAt > 0) now - liftAt else -1
            val polish = if (tailDecodedAt > 0) saidAt - tailDecodedAt else -1
            funLine?.let {
                return String.format(
                    Locale.ROOT, "%s firstShownFromReadyMs=%d stopToClosedMs=%d polishMs=%d stopToSaidMs=%d%s",
                    it, firstShown, stopToClosed, polish, stopToSaid, heat,
                )
            }
            return String.format(
                Locale.ROOT,
                "voice timing: firstShownFromReadyMs=%d stopToClosedMs=%d closedToDrainedMs=%d tailDecodeMs=%d polishMs=%d pickMs=%d pickMaxMs=%d livePickMs=%d livePicks=%d stopToSaidMs=%d acceptMaxMs=%d",
                firstShown, stopToClosed, if (capturedAt > 0 && drainedAt > 0) drainedAt - capturedAt else -1,
                if (drainedAt > 0) tailDecodedAt - drainedAt else -1, polish,
                pickMs, pickMaxMs, livePickMs, livePicks, stopToSaid, acceptMax,
            )
        }
    }

    /** What the run asks of the engine, timed: [VoiceRunLanguage] tells each pick here. */
    internal fun picked(ms: Long) = stats.picked(ms)

    companion object {
        /**
         * Every talk's pushes and its base models, one at a time: the last talk's tail still decoding does not
         * overlap the next one's stream. The enhanced voice's calls run on FunEngine.thread.
         */
        val THREAD: Executor = Executors.newSingleThreadExecutor { Thread(it, "voice-run").apply { isDaemon = true } }

        private const val LEAVE_WAIT_MS = 250L
        private const val HOT_KEPT = 4096
        private const val NS_PER_US = 1_000L
        private const val MEDIAN = 0.5
        private const val P99 = 0.99
    }
}

/** A model load's failure as told: a library not loading for the enhanced pack is its runtime missing, not a model. */
internal fun loadFailure(e: Throwable, engine: String?): RsFailure =
    if (e is LinkageError && engine == VoiceEngine.FUN) RsFailure.FUN_UNAVAILABLE else RsFailure.NO_MODEL

internal suspend fun <T> cancelledElsewhereAs(fallback: T, block: suspend () -> T): T = try {
    block()
} catch (e: CancellationException) {
    if (!currentCoroutineContext().isActive) throw e
    Timber.w(e, "cancelled elsewhere")
    fallback
}
