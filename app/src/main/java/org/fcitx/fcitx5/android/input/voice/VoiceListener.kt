/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import androidx.annotation.VisibleForTesting
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.isActive
import org.fcitx.fcitx5.android.engine.rs.ffi.RsFailure
import org.fcitx.fcitx5.android.engine.rs.ffi.RsFunResult
import org.fcitx.fcitx5.android.engine.rs.ffi.RsHint
import org.fcitx.fcitx5.android.engine.rs.ffi.RsLoaded
import org.fcitx.fcitx5.android.engine.rs.ffi.RsMessage
import org.fcitx.fcitx5.android.engine.rs.ffi.RsTaken
import org.fcitx.fcitx5.android.engine.rs.ffi.RsTier
import org.fcitx.fcitx5.android.engine.rs.ffi.RsVoiceEvent
import org.fcitx.fcitx5.android.engine.rs.ffi.RsVoiceOp
import org.fcitx.fcitx5.android.engine.rs.RustVoiceRun
import timber.log.Timber
import java.util.Locale
import java.util.concurrent.ConcurrentLinkedQueue
import java.util.concurrent.Executor
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicInteger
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
    private val thread: Executor = executor,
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

    /**
     * What to do as the field goes, and what of the talk it would have typed but may not. [late]: not known yet, the run
     * busy; it comes as the Compose and Commit applied after the talk ended.
     */
    class Leave(val ops: List<RsVoiceOp>, val untyped: String? = null, val late: Boolean = false)

    // the run's pushes and what they answer for the main thread, taken together so [leave] sees all answered before it
    private val pushLock = ReentrantLock()
    private val uiLock = Any()
    private val ui = ArrayDeque<RsVoiceOp>()

    // under [uiLock] with [ui]: what leaving would type after the ops in it, for a leave that cannot wait for the run
    private var leaving: String? = null

    // under [uiLock]: what the app did with the text, the run not told yet, and the Shows since dropped undone for it
    private val takes = ArrayDeque<RsTaken>()
    private var unseen = 0
    private val unseenTyped = StringBuilder()

    /** The talk's Commit was answered before the run heard that the app took what composed: it holds that too. Main thread. */
    @Volatile
    var overtaken = false
        private set

    private val tasks = ConcurrentLinkedQueue<() -> Unit>()
    private val draining = AtomicBoolean()

    // [thread]'s, but [closed] (under [pushLock])
    private var closed = false
    @Volatile
    private var stopped = false
    private var funCalls = 0

    // under [pushLock]: a panicked run answers each push alike till closed, said once
    private var panicked = false

    // the main thread's: the user, the system or the field's leaving ended the talk; [gone]: nothing of it is typed any more
    private var ended = false
    private var gone = false

    // looks at the run since it last got on
    private val waited = AtomicInteger()
    private val closeMicrophone = Runnable { models.closeMicrophone() }

    // a run given up is told nothing more, should it come back, and asks nothing of the models, the next talk's by then
    @Volatile
    private var givenUp = false

    // this one's own and not the session's ticks, which end with it while the next talk would wait behind the hung call
    private val look = object : Runnable {
        override fun run() {
            when {
                draining.get() -> if (waited.incrementAndGet() >= HUNG_LOOKS) return giveUp()
                stopped -> return
                // nothing to do, not hung
                else -> waited.set(0)
            }
            main.postDelayed(this, LOOK_MS)
        }
    }

    private val stats = Stats()

    /** The models load and the microphone opens; uptime ms of the press, [startedAt], for the log. */
    fun start(startedAt: Long) {
        stats.startedAt = startedAt
        models.load(this)
        models.startMicrophone(this)
    }

    /** The user's and the field's events from the main thread. */
    fun push(event: RsVoiceEvent) {
        when (event) {
            is RsVoiceEvent.UserStop, is RsVoiceEvent.UserTypeShown -> {
                ended()
                // its tail is over by then, however far behind the run is
                main.postDelayed(closeMicrophone, MIC_MS)
            }
            is RsVoiceEvent.Interrupted, is RsVoiceEvent.UserCancel -> {
                ended()
                gone = gone || event is RsVoiceEvent.UserCancel
                models.closeMicrophone()
            }
            else -> Unit
        }
        // after: a run that answers at once has its StopMic take the closing back
        serial { pushNow(event) }
    }

    private fun ended() {
        if (ended) return
        ended = true
        waited.set(0)
        main.postDelayed(look, LOOK_MS)
    }

    // a model's call never coming back holds the run, its own give-up with it: what was heard typed without it
    private fun giveUp() {
        givenUp = true
        letGoOf(thread)
        Timber.w("voice: the run hung, the talk ended without it")
        serial { if (!stopped) for (op in LET_GO) runOp(op, ArrayDeque()) }
        if (gone) return
        val (before, kept) = synchronized(uiLock) { (ui.toList() to keptNow(false)).also { ui.clear() } }
        val message = if (kept == null) RsMessage.RecognitionFailed else RsMessage.CutShort
        for (op in before + listOfNotNull(kept) + RsVoiceOp.Stop(message)) out.apply(op)
    }

    // under [uiLock]: what leaving would type after the ops in [ui], the run not asked; [refused]: another field, or a password
    private fun keptNow(refused: Boolean): RsVoiceOp.Commit? = when {
        takes.all { it == RsTaken.AWAY } -> leaving?.let { RsVoiceOp.Commit(it) }
        // settled and not shown: another field is handed them late, by the run
        !refused && unseenTyped.isNotEmpty() -> overtaken(leaving.orEmpty())
        // it may still hold what the app took
        else -> null
    }

    /**
     * The app did [how] with what composes. Left or gone, what was answered before the run hears of it is not done: it
     * would put the old text back, or count as text the field was left with. Main thread.
     */
    fun taken(how: RsTaken) {
        synchronized(uiLock) {
            takes += how
            val waiting = ui.toList()
            ui.clear()
            ui.addAll(seen(waiting))
        }
        serial { pushNow(::nextTaken) }
    }

    // under [uiLock]
    private fun seen(ops: List<RsVoiceOp>): List<RsVoiceOp> {
        if (takes.none { it != RsTaken.AWAY }) return ops
        val seen = mutableListOf<RsVoiceOp>()
        for (op in ops) {
            when (op) {
                is RsVoiceOp.Show -> unseen++
                is RsVoiceOp.Compose -> unseenTyped.append(op.typed)
                is RsVoiceOp.Commit -> seen += overtaken(op.text)
                is RsVoiceOp.Stop -> {
                    // with no Commit of its own where a cough was all that followed what is typed as said
                    if (unseenTyped.isNotEmpty()) seen += overtaken("")
                    seen += op
                }
                else -> seen += op
            }
        }
        return seen
    }

    // under [uiLock]; the talk's end, the run giving nothing out again: what was dropped goes with [text], once
    private fun overtaken(text: String): RsVoiceOp.Commit {
        overtaken = true
        return RsVoiceOp.Commit(unseenTyped.toString() + text).also { unseenTyped.setLength(0) }
    }

    // under [pushLock], so a [leave] finds it either waiting or told; null: a leave told it
    private fun nextTaken(): RsVoiceEvent? = synchronized(uiLock) {
        val how = takes.removeFirstOrNull() ?: return null
        if (how != RsTaken.AWAY) unseenTyped.setLength(0)
        RsVoiceEvent.Taken(how, if (how == RsTaken.AWAY) 0 else unseen.also { unseen = 0 })
    }

    /**
     * The field is being left, its connection about to go: the run told now, on this thread, and what it answers
     * (with what was answered before it and not yet shown) handed back to do at once. When a push under way holds the
     * run too long (asking the engine), what was answered so far is handed back with a Commit of what leaving would
     * have typed after it; the run is told later, and what it answers then comes after the talk ended. [field]: the one
     * now, told first: another one already, or a password, gets none of it, and what would have been typed is [Leave.untyped],
     * or comes [Leave.late].
     */
    fun leave(field: RsVoiceEvent.FieldInfo): Leave {
        val refused = !field.sameField || field.password
        ended()
        gone = true
        models.closeMicrophone()
        if (!pushLock.tryLock(LEAVE_WAIT_MS, TimeUnit.MILLISECONDS)) {
            Timber.w("voice leave: the run busy, told later")
            val (before, kept) = synchronized(uiLock) {
                val kept = keptNow(refused)
                (ui.toList() to kept).also { ui.clear() }
            }
            // read before the run is told of the field, for which it has none
            if (refused) serial(::untypedLate)
            push(field)
            push(RsVoiceEvent.Leaving)
            return if (refused) Leave(before, late = true) else Leave(before + listOfNotNull(kept))
        }
        try {
            val before = synchronized(uiLock) { ui.toList().also { ui.clear() } }
            if (closed) return Leave(before)
            val taken = buildList { while (true) addAll(pushed(nextTaken() ?: break)) }
            val untyped = if (refused) leavingNow() else null
            val ops = taken + pushed(field) + pushed(RsVoiceEvent.Leaving)
            // handed back to be done now: showUi, posted by pushed(), must not do them again
            synchronized(uiLock) { ui.clear() }
            serial { for (op in ops) runOp(op, ArrayDeque()) }
            return Leave(before + ops.filter(::forMain), untyped)
        } finally {
            pushLock.unlock()
        }
    }

    private fun untypedLate() {
        pushLock.withLock {
            val untyped = (if (closed) null else leavingNow()) ?: return
            synchronized(uiLock) { ui += RsVoiceOp.Commit(untyped) }
            main.post(showUi)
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

    @Suppress("TooGenericExceptionCaught")
    private fun drain() {
        try {
            while (true) {
                val task = tasks.poll() ?: break
                waited.set(0)
                try {
                    task()
                } catch (e: Throwable) {
                    // the executor's own bug, or an Error a model threw: the talk ends saying so, not the keyboard's process
                    Timber.w(e, "voice")
                    try {
                        pushNow(RsVoiceEvent.Failed(RsFailure.RECOGNITION))
                    } catch (again: Throwable) {
                        Timber.w(again, "voice")
                    }
                }
            }
        } finally {
            draining.set(false)
            if (tasks.isNotEmpty()) schedule()
        }
    }

    // as the reference executor (youmo-voice's tests/run.rs): every op of a push done, then the events they made, in order
    private fun pushNow(first: RsVoiceEvent) = pushNow { first }

    private fun pushNow(first: () -> RsVoiceEvent?) {
        val pending = ArrayDeque<RsVoiceEvent>()
        var next = first
        while (true) {
            val ops = pushLock.withLock { if (closed || givenUp) null else next()?.let(::pushed) } ?: return
            for (op in ops) {
                if (givenUp) return
                runOp(op, pending)
                waited.set(0)
            }
            next = { pending.removeFirstOrNull() }
        }
    }

    // under [pushLock]; a run that throws (its panic, the door's or the bindings' own error) is recognizing's failure
    private fun pushed(event: RsVoiceEvent): List<RsVoiceOp> {
        stats.event(event, clock())
        val at = System.nanoTime()
        val ops = try {
            stats.closing = event is RsVoiceEvent.Endpoint || event is RsVoiceEvent.Final
            run.push(event)
        } catch (@Suppress("TooGenericExceptionCaught") e: Throwable) {
            if (!panicked) Timber.w(e, "voice run")
            panicked = true
            // what was heard typed as leaving would have, not erased with what composed
            val kept = synchronized(uiLock) { leaving.also { leaving = null } }
            // a Fun call under way would hold the models' release till it returned on its own
            listOfNotNull(RsVoiceOp.StopMic, RsVoiceOp.AbortFun, kept?.let { RsVoiceOp.Commit(it) }, RsVoiceOp.Stop(RsMessage.RecognitionFailed))
        }
        val shown = if (givenUp) emptyList() else ops.filter(::forMain)
        // the sound's pushes change what leaving would type only through what they answer; the app taking the text
        // (Taken) and the field (FieldInfo) change it with nothing answered
        val changed = (event !is RsVoiceEvent.Pcm && event !is RsVoiceEvent.Vad) ||
            shown.any { it !is RsVoiceOp.Level && it !is RsVoiceOp.Hint }
        val after = if (changed && !panicked) leavingNow() else null
        stats.pushed(event, System.nanoTime() - at)
        if (changed || shown.isNotEmpty()) {
            synchronized(uiLock) {
                ui.addAll(seen(shown))
                if (changed) leaving = after
            }
            if (shown.isNotEmpty()) main.post(showUi)
        }
        return ops
    }

    private fun leavingNow(): String? = try {
        run.leavingText()
    } catch (@Suppress("TooGenericExceptionCaught") e: Throwable) {
        Timber.w(e, "voice leaving text")
        null
    }

    // one at a time: a [leave] or [taken] from within [Out.apply] finds the rest still here
    private val showUi = Runnable {
        while (true) out.apply(synchronized(uiLock) { ui.removeFirstOrNull() } ?: break)
    }

    private fun forMain(op: RsVoiceOp) = when (op) {
        is RsVoiceOp.Show, is RsVoiceOp.Compose, is RsVoiceOp.Commit, is RsVoiceOp.Level, is RsVoiceOp.Hint, is RsVoiceOp.Stop -> true
        else -> false
    }

    private fun runOp(op: RsVoiceOp, pending: ArrayDeque<RsVoiceEvent>) {
        try {
            if (!modelOp(op, pending)) noteOp(op)
        } catch (@Suppress("TooGenericExceptionCaught") e: Throwable) {
            // a model's native error (an Error too: out of memory, a link failing) is the talk's to show, not the keyboard's to crash on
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
                models.decodeFun(op.call, this)
                // counted once dispatched: a call that threw is never answered, and would keep the models from closing
                funCalls++
            }
            is RsVoiceOp.AbortFun -> models.abortFun()
            is RsVoiceOp.RunTagger -> pending += RsVoiceEvent.Tagged(models.tag(op.text.toIntArray()))
            is RsVoiceOp.StopMic -> {
                main.removeCallbacks(closeMicrophone)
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
        // an Error too: thrown on, it would leave the models unclosed
        val calibration = try {
            run.calibrationAfter()
        } catch (@Suppress("TooGenericExceptionCaught") e: Throwable) {
            Timber.w(e, "voice calibration")
            null
        }
        try {
            models.close(calibration)
        } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
            Timber.w(e, "voice models close")
        } finally {
            run.close()
        }
    }

    /** The talk's numbers for the log; [thread]'s but [startedAt], and what [pushed] writes, which [leave] may on the main thread under [pushLock]. */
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
            return "voice push: n=$hots kept=${kept.size} medianUs=${at(MEDIAN)} p99Us=${at(P99)} maxUs=${hotMost / NS_PER_US}"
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
         * Every talk's pushes and its base models' decoding, one at a time: the last talk's tail still decoding does not
         * overlap the next one's feeding. The enhanced voice's calls run on FunEngine.thread.
         */
        @Volatile
        var executor: Executor = voiceRun()
            private set

        private fun voiceRun(): Executor = Executors.newSingleThreadExecutor { Thread(it, "voice-run").apply { isDaemon = true } }

        // what is left to do of a talk given up
        private val LET_GO = listOf(RsVoiceOp.StopMic, RsVoiceOp.AbortFun, RsVoiceOp.Stop(null))

        // The talks after one that hangs run on another thread. The models are the same ones: a second set would be another
        // 400 to 700 MB for as long as the hung call lasts, while a recognizer decodes several streams at once. The hung
        // talk counts as their user till it comes back, so they are not freed under it; its microphone is its own.
        private fun letGoOf(hung: Executor) {
            if (hung === executor) executor = voiceRun()
        }

        private const val LEAVE_WAIT_MS = 250L

        /** After a lift: the 0.3 s tail, read behind by all the record's buffer holds (DeviceVoiceModels' BUFFER_S). */
        @VisibleForTesting
        internal const val MIC_MS = 2300L

        /** 15 s, as the run's give-up. Each look sets the next, so a process stopped a while makes one of it. */
        @VisibleForTesting
        internal const val HUNG_LOOKS = 15
        @VisibleForTesting
        internal const val LOOK_MS = 1000L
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
