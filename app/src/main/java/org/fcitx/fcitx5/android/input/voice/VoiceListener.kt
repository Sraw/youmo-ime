/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import android.annotation.SuppressLint
import android.media.AudioFormat
import android.media.AudioManager
import android.media.AudioRecord
import android.media.AudioTimestamp
import android.media.MediaRecorder
import android.os.Handler
import android.os.Looper
import android.os.PowerManager
import android.os.SystemClock
import com.k2fsa.sherpa.onnx.OnlineRecognizer
import com.k2fsa.sherpa.onnx.OnlineRecognizerResult
import com.k2fsa.sherpa.onnx.OnlineStream
import com.k2fsa.sherpa.onnx.Vad
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineExceptionHandler
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.async
import kotlinx.coroutines.cancel
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import org.fcitx.fcitx5.android.BuildConfig
import org.fcitx.fcitx5.android.core.CoreLog
import org.fcitx.fcitx5.android.input.voice.funasr.FunConfig
import org.fcitx.fcitx5.android.input.voice.funasr.FunMarks
import org.fcitx.fcitx5.android.input.voice.funasr.FunNotice
import org.fcitx.fcitx5.android.input.voice.funasr.FunTalk
import org.fcitx.fcitx5.android.input.voice.funasr.FunTiming
import org.fcitx.fcitx5.android.input.voice.funasr.SlowedRecognizer
import org.fcitx.fcitx5.android.input.voice.funasr.Tier
import org.fcitx.fcitx5.android.utils.appContext
import timber.log.Timber
import java.util.Locale
import kotlin.math.log10
import kotlin.math.sqrt

/**
 * One talk: reads the microphone and hands it to the voice pack's recognizer on its own thread: X-ASR's segments
 * close by its endpoint rules ([VoiceEngine.choose]), Fun-ASR's blocks by [FunTalk]'s; the text is polished as it
 * streams ([VoiceLive]). Tells [events] on the main thread until [close]d. Used from the main thread.
 */
class VoiceListener(
    private val events: Events,
    private val hotwords: suspend () -> VoiceHotwords.Words,
    private val language: VoiceChoice.Language,
    // null: other apps' playback goes on (语音输入时暂停播放 off)
    audio: AudioManager? = null,
) : VoiceSession.Listening {

    /** [FunUnavailable]: the enhanced pack's runtime not loading in this APK (none in an x86_64 build). */
    enum class Failure { NoModel, NoMicrophone, Recognition, FunUnavailable }

    interface Events {
        /** The models are read in first, which [loaded] ends. */
        fun loading() {}

        fun loaded()
        fun failed(why: Failure)
        fun ready()

        fun silent()

        fun heard(heard: VoiceLive.Heard)

        fun level(level: Float)

        /** another app took the audio focus while recording: a call ringing, an alarm */
        fun interrupted()

        /** The enhanced voice's status line, each at most once a talk. */
        fun notice(n: FunNotice) {}
    }

    // a native error is the session's to show, not the keyboard's to crash on; microphone and model
    // failures are told where they happen
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO + CoroutineExceptionHandler { _, e ->
        Timber.w(e, "voice")
        tell { failed(Failure.Recognition) }
    })

    // the stream, the hotwords and VoiceLive are this thread's alone. Shared by every listener: the last
    // talk's tail still decoding does not overlap the next one's stream
    private val decoder = VoiceEngine.decoder

    private val main = Handler(Looper.getMainLooper())

    // read before the models are in too: a hold may start talking at once, nothing of it is lost
    private val audio = Channel<Window>(Channel.UNLIMITED)

    /** [odds]: silero's that it is speech, for the enhanced voice's cuts. */
    private class Window(val samples: FloatArray, val odds: Float)

    // the enhanced voice's talk, cancelled by [close] from the main thread
    @Volatile
    private var funTalk: FunTalk? = null

    private val ready = CompletableDeferred<Pair<VoiceEngine.Models, VoiceHotwords.Words>>()

    // before the clean-up, once all of it is decoded; true: the raw text, the polish having failed
    private val said = CompletableDeferred<Pair<String, Boolean>?>()

    private class Restart(val to: Int, val upTo: VoiceLive.Mark?)

    @Volatile
    private var restarting: Restart? = null

    @Volatile
    private var liveUtterance = 0

    @Volatile
    override var utterance = 0
        private set

    // asked again before the recognizer took the last: none of the new utterance showed, so the
    // last one's mark still says what went
    @Synchronized
    override fun restart(to: Int, upTo: VoiceLive.Mark?) {
        val last = restarting
        restarting = Restart(to, upTo ?: last?.takeIf { it.to > liveUtterance }?.upTo)
    }

    @Synchronized
    private fun restartIn(live: VoiceLive) {
        restarting?.let { live.restart(it.to, it.upTo) }
        liveUtterance = live.utterance
    }

    @Volatile
    override var polishFailure: VoiceSession.PolishFailure? = null
        private set

    private var acquired = false
    private var decoding: Job? = null
    private var capture: Job? = null
    // [close] stops it so a read blocked in the HAL returns (VoiceCaptureEnd), not left recording
    @Volatile
    private var recording: AudioRecord? = null
    @Volatile
    private var closed = false
    @Volatile
    private var liftAt: Long? = null

    private val focus = audio?.let { VoiceFocus(it) { tell { interrupted() } } }

    private val quiet = VoiceQuiet()
    @Volatile
    private var startedAt = 0L
    @Volatile
    private var readyAt = 0L
    @Volatile
    private var shownAt = 0L
    @Volatile
    private var capturedAt = 0L

    // the user's words of the closed stretches, on the decoder: summed and the longest; of what showed, asked on the side
    private var pickMs = 0L
    private var pickMaxMs = 0L
    private var livePickMs = 0L
    private var livePicks = 0

    private fun tell(event: Events.() -> Unit) {
        main.post { if (!closed) events.event() }
    }

    private inline fun <T> orFallback(tag: String, fallback: T, block: () -> T): T = try {
        block()
    } catch (e: CancellationException) {
        throw e
    } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
        Timber.w(e, tag)
        fallback
    }

    override fun load() {
        // an Error too, not only an Exception: on this scope it would end the process
        scope.launch(Dispatchers.IO) { VoiceEngine.prepareVad(odds = VoiceEngine.engine() == VoiceEngine.FUN) { Timber.w(it, "voice vad") } }
        scope.launch {
            // asked while the models load: the engine may be busy a while. An Error is caught in here: thrown out
            // of the async it would cancel this launch and be told as recognizing's failure
            val user = async { caught { userHotwords() } }
            var toldLoading = false
            val tellLoading = {
                if (!toldLoading) {
                    toldLoading = true
                    tell { loading() }
                }
            }
            // told before the wait too: another talk's acquire may be reading them in, holding the lock
            if (!VoiceEngine.warm()) tellLoading()
            val loaded = try {
                VoiceEngine.acquire(tellLoading)
            } catch (e: CancellationException) {
                throw e
            } catch (@Suppress("TooGenericExceptionCaught") e: Throwable) {
                // an Error too (its library not loading, memory running out), or the pack gone
                Timber.w(e, "voice model")
                user.cancel()
                ready.cancel()
                VoiceEngine.letGoVadIfIdle()
                val why = loadFailure(e, VoiceEngine.engine())
                tell { failed(why) }
                return@launch
            }
            val words = try {
                user.await()
            } catch (e: CancellationException) {
                ready.cancel()
                main.post { VoiceEngine.release() }
                throw e
            }.getOrElse { e ->
                // an Error past the acquire (userHotwords falls back on exceptions only): let go, the decoder not left
                // waiting; told as the models' failure
                Timber.w(e, "voice hotwords")
                ready.cancel()
                main.post { VoiceEngine.release() }
                tell { failed(Failure.NoModel) }
                return@launch
            }
            main.post {
                if (closed) {
                    ready.cancel()
                    VoiceEngine.release()
                } else {
                    acquired = true
                    ready.complete(loaded to words)
                    events.loaded()
                }
            }
        }
        decoding = scope.launch(decoder) { decode() }
    }

    private val safeLanguage = object : VoiceChoice.Language {
        override suspend fun boundaries(texts: List<String>): Map<String, IntArray> =
            orFallback("voice word boundaries", emptyMap()) { language.boundaries(texts) }

        override suspend fun logProbs(texts: List<String>): FloatArray? =
            orFallback("voice log probs", null) { language.logProbs(texts) }

        override suspend fun pick(homophones: VoiceHomophones, text: String, before: String, blocked: List<String>): String? =
            orFallback("voice user words", null) { language.pick(homophones, text, before, blocked) }

        override suspend fun stretches(texts: List<String>) = orFallback("voice stretches", Unit) { language.stretches(texts) }

        override suspend fun alike(text: String): List<String> = orFallback("voice alike", emptyList()) { language.alike(text) }
    }

    private suspend fun <T> caught(block: suspend () -> T): Result<T> = try {
        Result.success(block())
    } catch (e: CancellationException) {
        throw e
    } catch (@Suppress("TooGenericExceptionCaught") e: Throwable) {
        Result.failure(e)
    }

    // a read cancelled from elsewhere (VoiceEngine's shared read, the host's scope) is not this listener closing
    private suspend fun userHotwords() = cancelledElsewhereAs(VoiceHotwords.Words.NONE) {
        orFallback("voice hotwords", VoiceHotwords.Words.NONE) { hotwords() }
    }

    override fun start() {
        if (closed || capture != null) return
        startedAt = SystemClock.uptimeMillis()
        // closed on completion, not in a finally: a launch cancelled before it ran never runs its finally, and
        // the decoder would wait on the microphone for good
        capture = scope.launch { record() }.also { it.invokeOnCompletion {
            capturedAt = SystemClock.uptimeMillis()
            audio.close()
        } }
    }

    /**
     * Closes the microphone a tail after [stoppedAt] (uptime ms), keeping the last word's sound still on
     * its way in; [done] once all is recognized (null: nothing came back). Not if closed meanwhile.
     */
    override fun finish(stoppedAt: Long, done: (said: String?, raw: Boolean) -> Unit) {
        liftAt = stoppedAt
        scope.launch {
            val text = runCatching { said.await() }.getOrNull()
            main.post { if (!closed) done(text?.first, text?.second == true) }
        }
    }

    override fun overdue(): Boolean? = funTalk?.let { funOverdue(funWorked, it.released, it::overdue) }

    override fun cut() {
        capture?.cancel()
        if (capture == null) audio.close()
    }

    override fun close() {
        if (closed) return
        closed = true
        cut()
        // from here, not only on the capture thread: its own stop comes after a read that may not return.
        // Also before the models are in: the microphone is open from the press
        recording?.let {
            try {
                it.stop()
            } catch (e: IllegalStateException) {
                Timber.w(e, "voice record stop on close")
            }
        }
        focus?.giveBack()
        // its recognizer thread waits on it, which every later talk's work queues behind
        funTalk?.cancel()
        if (!acquired) return
        acquired = false
        val last = decoding
        scope.launch {
            last?.join()
            main.post { VoiceEngine.release() }
            scope.cancel()
        }
    }

    private suspend fun polished(live: VoiceLive, step: () -> VoiceLive.Heard) {
        restartIn(live)
        val heard = orFallback<VoiceLive.Heard?>("voice polish", null) { step() }
            ?: VoiceLive.Heard(live.raw, 0, fallback = true, utterance = live.utterance, upTo = live.mark()).also { polishFailure = VoiceSession.PolishFailure.RUN }
        show(heard)
    }

    /** A talk's end as recognized: when its audio ran out, when its last text came. */
    private class Recognized(val drained: Long, val tailDecoded: Long, val acceptMax: Long)

    private suspend fun decode() {
        val (models, words) = try {
            ready.await()
        } catch (e: CancellationException) {
            said.cancel(e)
            return
        }
        // the talk line's end when it is not done: a closed or failed talk is the one a tester asks about
        var end = "failed"
        // all of it in the try: a throw before the recognizing left [said] unfinished and [finish] waiting for good
        try {
            // read by the polish as the talk puts them in, both on the decoder
            val putIn = LinkedHashSet<String>()
            // Fun-ASR writes its own marks, kept: written CER measured 13.98 kept against 14.34 with the polish's
            val marks = if (BuildConfig.DEBUG) VoiceDebug.marks else FunMarks.KEEP
            val live = VoiceLive(models.polisher?.stream(putIn, addMarks = models !is VoiceEngine.Models.Fun || marks == FunMarks.STRIP))
            if (models.polisher == null) polishFailure = VoiceSession.PolishFailure.LOAD
            // the user's words go in before the polish, each stretch read after the one before it; what shows meanwhile
            // asked beside the decoding, never waited for
            val timedLanguage = object : VoiceChoice.Language by safeLanguage {
                override suspend fun pick(homophones: VoiceHomophones, text: String, before: String, blocked: List<String>): String? {
                    val t = SystemClock.uptimeMillis()
                    return safeLanguage.pick(homophones, text, before, blocked).also {
                        livePickMs += SystemClock.uptimeMillis() - t
                        livePicks++
                    }
                }
            }
            // Fun-ASR is told the user's words and writes them itself; only those put in unasked are replaced after it
            val replacing = if (models is VoiceEngine.Models.Fun) words.homophones.alwaysOnly() else words.homophones
            val talk = VoiceChoice.Talk(
                replacing, words.blockedWords, safeLanguage,
                // a failed ask only leaves what shows as heard, not the talk failed
                launch = { block -> scope.launch(decoder) { orFallback("voice live pick", Unit) { block() } } },
                show = { said -> polished(live) { live.heard(said) } },
                liveLanguage = timedLanguage,
                putIn = putIn,
                told = words.homophones.takeIf { models is VoiceEngine.Models.Fun },
            )
            val recognized = when (models) {
                is VoiceEngine.Models.Xasr -> xasr(models, words, talk, live)
                is VoiceEngine.Models.Fun -> funAsr(models, words, talk, live, marks)
            } ?: run {
                end = "closed"
                return
            }
            restartIn(live)
            utterance = live.utterance
            val polished = orFallback<String?>("voice polish", null) { live.finished() }
            // a live step's failure only showed raw text for a moment: the whole is polished now, so 语音整理 applied
            if (polished == null) {
                polishFailure = VoiceSession.PolishFailure.RUN
            } else if (polishFailure == VoiceSession.PolishFailure.RUN) {
                polishFailure = null
            }
            val polishedAt = SystemClock.uptimeMillis()
            val result = if (polished != null) polished to false else live.raw to true
            // every build, verbose or not: what a tester's log needs to tell a deaf VAD from a dropped segment
            end = "done"
            Timber.i(talkLine(models, end, result.first.isNotEmpty()))
            if (timed) logTiming(models, recognized, polishedAt)
            if (talk.stretches.isNotEmpty()) safeLanguage.stretches(talk.stretches.toList())
            said.complete(result)
        } catch (e: CancellationException) {
            end = "cancelled"
            throw e
        } catch (@Suppress("TooGenericExceptionCaught") e: Throwable) {
            Timber.w(e, "voice decode")
            tell { failed(Failure.Recognition) }
        } finally {
            said.cancel()
            if (end != "done") Timber.i(talkLine(models, end, false))
        }
    }

    // null: closed meanwhile
    private suspend fun xasr(models: VoiceEngine.Models.Xasr, words: VoiceHotwords.Words, talk: VoiceChoice.Talk, live: VoiceLive): Recognized? {
        val recognizer = models.recognizer
        val stream = VoiceEngine.stream(recognizer, words)
        try {
            val segment = VoiceSegments(
                Recognition(recognizer, stream),
                VoiceEngine.SAMPLE_RATE,
                choose = { result ->
                    val chosen = orFallback("voice choice", result.text) { VoiceEngine.choose(result, words, safeLanguage) }
                    val t = SystemClock.uptimeMillis()
                    orFallback("voice user words", chosen) { talk.chosen(chosen) }.also {
                        val ms = SystemClock.uptimeMillis() - t
                        pickMs += ms
                        pickMaxMs = maxOf(pickMaxMs, ms)
                    }
                },
                live = { heard -> polished(live) { live.heard(talk.shows(heard)) } },
                closed = { text ->
                    talk.kept(text)
                    polished(live) { live.closed(text) }
                },
                quiet,
            )
            var acceptMax = 0L
            for (window in audio) {
                if (closed) return null
                val t = if (timed) SystemClock.uptimeMillis() else 0L
                segment.accept(window.samples)
                if (timed) acceptMax = maxOf(acceptMax, SystemClock.uptimeMillis() - t)
            }
            if (closed) return null
            talk.stop()
            val drained = SystemClock.uptimeMillis()
            segment.finish(FloatArray(VoiceEngine.TAIL_PADDING))
            val tailDecoded = SystemClock.uptimeMillis()
            // numbers only: UAT measures the lift against the speech's end
            if (timed) Timber.d("voice segments: speechStart=%s segments=%d dropped=%d", segment.speechStart, segment.kept, segment.dropped)
            segmentsKept = segment.kept
            segmentsDropped = segment.dropped
            return Recognized(drained, tailDecoded, acceptMax)
        } finally {
            stream.release()
        }
    }

    // read on the decoder once the talk's work is done
    @Volatile
    private var funTiming: FunTiming? = null
    @Volatile
    private var funWorked = false
    @Volatile
    private var funDrained = 0L
    @Volatile
    private var heatRead: VoiceHeat.Reading? = null

    /**
     * FunTalk recognizes on [FunEngine.thread] and tells there; what it tells is taken here, on the decoder, in order:
     * [VoiceLive] and the user's words are the decoder's alone. Null: closed meanwhile.
     */
    private suspend fun funAsr(models: VoiceEngine.Models.Fun, words: VoiceHotwords.Words, talk: VoiceChoice.Talk, live: VoiceLive, marks: FunMarks): Recognized? {
        val texts = Channel<FunText>(Channel.UNLIMITED)
        val calibration = VoiceFunCalibration.of(appContext)
        val asr = FunEngine.Recognizer(models.asr, models.hints)
        val slow = if (BuildConfig.DEBUG) VoiceDebug.slow else 1.0
        val recognizer = FunTalk(
            if (slow > 1.0) SlowedRecognizer(asr, slow) else asr, SystemClock::uptimeMillis, FunConfig(), calibration.load(models.version),
            FunBlocking(words.blockedWords, words.held, safeLanguage), quiet,
            object : FunTalk.Out {
                override fun live(text: String) {
                    texts.trySend(FunText(text, final = false))
                }

                override fun closed(text: String, held: Boolean) {
                    texts.trySend(FunText(text, final = true, held = held))
                }

                override fun notice(n: FunNotice) = tell { notice(n) }

                override fun timing(t: FunTiming) {
                    funTiming = t
                }
            },
            hotwords = words.homophones::promptWords,
        )
        funTalk = recognizer
        // closed before the talk was there for close() to cancel
        if (closed) recognizer.cancel()
        val power = appContext.getSystemService(PowerManager::class.java)
        val heat = VoiceHeat(power).watch {
            heatRead = it
            recognizer.heat(if (BuildConfig.DEBUG && VoiceDebug.hot) Tier.PART_BY_PART else it.tier)
        }
        scope.launch {
            for (window in audio) {
                recognizer.heard(window.samples, window.odds)
                recognizer.tell()
            }
            funDrained = SystemClock.uptimeMillis()
            recognizer.release()
        }
        val ok = try {
            // told once, by the decode's catch
            workingOn(scope, FunEngine.thread, recognizer, failed = { texts.close(it) }, ended = {
                funWorked = true
                texts.close()
            }) {
                for (text in texts) {
                    if (closed) return@workingOn null
                    val said = if (marks == FunMarks.STRIP) VoicePolishTags.unmarked(text.text) else text.text
                    if (text.final) {
                        val kept = if (said.isEmpty()) "" else orFallback("voice user words", said) { talk.chosen(said) }
                        talk.kept(kept)
                        polished(live) { live.closed(kept, held = text.held) }
                    } else {
                        polished(live) { live.heard(talk.shows(said)) }
                    }
                }
                if (closed) null else Unit
            }
        } finally {
            heat.close()
        }
        if (ok == null) return null
        talk.stop()
        // the debug slow-down is not this phone's speed
        if (slow <= 1.0) calibration.save(models.version, recognizer.calibrationAfter)
        return Recognized(funDrained, SystemClock.uptimeMillis(), 0L)
    }

    private class FunText(val text: String, val final: Boolean, val held: Boolean = false)

    // the test APK's too, with 详细记录日志 on: numbers only, never what was said
    private val timed get() = BuildConfig.DEBUG || CoreLog.verbose

    // the talk's log line's, each written by the thread that knows it before the decode reads it
    @Volatile
    private var captureLine = ""
    // the capture's, read live: a closed talk's line is written while the capture may still be ending
    @Volatile
    private var talkOdds: Odds? = null
    private var segmentsKept = -1
    private var segmentsDropped = -1

    /**
     * Numbers only: how the talk ended (done, closed, cancelled, failed), the capture's level and gain, the VAD's
     * windows, each segment's [VoiceQuiet.Why], the blocks.
     */
    private fun talkLine(models: VoiceEngine.Models, end: String, typed: Boolean): String {
        val engine = when (models) {
            is VoiceEngine.Models.Xasr -> "base kept=$segmentsKept dropped=$segmentsDropped"
            is VoiceEngine.Models.Fun -> {
                val t = funTiming
                "fun oddsSpeech=${talkOdds?.speech ?: -1} blocks=${t?.blocks ?: funTalk?.blocksSoFar ?: -1} wholes=${t?.wholes ?: -1} partEnds=${t?.partEnds ?: -1} " +
                    "cpu=[${FunEngine.cpu}]"
            }
        }
        return "voice talk: end=$end engine=$engine $captureLine ${quiet.summary()} typed=${if (typed) 1 else 0}"
    }

    private fun logTiming(models: VoiceEngine.Models, recognized: Recognized, polishedAt: Long) {
        val end = SystemClock.uptimeMillis()
        val stop = liftAt
        val captured = capturedAt.takeIf { it > 0 }
        val ticks = funTiming
        if (models is VoiceEngine.Models.Fun && ticks != null) {
            val heat = heatRead
            // FunTalk's numbers, then the app's: what the user saw and the phone's heat
            Timber.d(
                String.format(
                    Locale.ROOT,
                    "%s firstShownFromReadyMs=%d stopToClosedMs=%d polishMs=%d stopToSaidMs=%d thermal=%d headroom=%.2f powerSave=%d",
                    ticks.line(), if (shownAt > 0 && readyAt > 0) shownAt - readyAt else -1,
                    if (stop != null && captured != null) captured - stop else -1, polishedAt - recognized.tailDecoded,
                    stop?.let { end - it } ?: -1, heat?.status ?: -1, heat?.headroom ?: Float.NaN, if (heat?.powerSave == true) 1 else 0,
                ),
            )
            return
        }
        Timber.d(
            "voice timing: firstShownFromReadyMs=%d stopToClosedMs=%d closedToDrainedMs=%d tailDecodeMs=%d polishMs=%d pickMs=%d pickMaxMs=%d livePickMs=%d livePicks=%d stopToSaidMs=%d acceptMaxMs=%d",
            if (shownAt > 0 && readyAt > 0) shownAt - readyAt else -1, if (stop != null && captured != null) captured - stop else -1,
            captured?.let { recognized.drained - it } ?: -1, recognized.tailDecoded - recognized.drained, polishedAt - recognized.tailDecoded,
            pickMs, pickMaxMs, livePickMs, livePicks, stop?.let { end - it } ?: -1, recognized.acceptMax,
        )
    }

    internal class Recognition(private val recognizer: OnlineRecognizer, private val stream: OnlineStream) : VoiceRecognition<OnlineRecognizerResult> {
        override fun accept(samples: FloatArray) = stream.acceptWaveform(samples, VoiceEngine.SAMPLE_RATE)
        override fun inputFinished() = stream.inputFinished()
        override fun isReady() = recognizer.isReady(stream)
        override fun decode() = recognizer.decode(stream)
        override fun isEndpoint() = recognizer.isEndpoint(stream)
        override fun reset() = recognizer.reset(stream)
        override fun result() = recognizer.getResult(stream)
        override fun text(result: OnlineRecognizerResult) = result.text
        override fun firstTime(result: OnlineRecognizerResult) = result.timestamps.firstOrNull()
    }

    private fun show(shown: VoiceLive.Heard) {
        if (timed && shownAt == 0L && shown.text.isNotEmpty()) shownAt = SystemClock.uptimeMillis()
        tell { heard(shown) }
    }

    // a start or read failing is the microphone's failure, not recognizing's; once lifted, what was said is
    // in and typed
    private suspend fun record() {
        try {
            captureAudio()
        } catch (e: CancellationException) {
            throw e
        } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
            Timber.w(e, "voice microphone")
            if (liftAt == null) tell { failed(Failure.NoMicrophone) }
        }
    }

    private suspend fun captureAudio() {
        val record = open()
        if (record == null) {
            tell { failed(Failure.NoMicrophone) }
            return
        }
        recording = record
        val opening = Opening(record.bufferSizeInFrames)
        // VAD on the gained samples: silero missed soft speech at -50 to -60 dBFS before the gain. The 2 s buffer
        // holds the first words meanwhile; no model: all kept
        VoiceOpening.run(
            start = {
                focus?.take()
                record.startRecording()
            },
            load = { VoiceEngine.takeVad() },
            use = { listen(record, opening, it) },
            stop = {
                try {
                    record.stop()
                } catch (e: IllegalStateException) {
                    Timber.w(e, "voice record stop")
                } finally {
                    focus?.giveBack()
                    recording = null
                    record.release()
                    captureLine = opening.line()
                    // numbers only: UAT checks the tail's timing and the level
                    if (BuildConfig.DEBUG) opening.log()
                }
            },
            unload = VoiceEngine::offerVad,
            failed = { Timber.w(it, "voice vad") },
        )
    }

    private class Opening(bufferFrames: Int) {
        val gain = VoiceGain(VoiceEngine.SAMPLE_RATE)
        val end = VoiceCaptureEnd(VoiceEngine.SAMPLE_RATE, bufferFrames)
        val onset = VoiceOnset(VoiceEngine.SAMPLE_RATE)
        private var vadWindows = 0
        private var vadNs = 0L
        private var vadMostNs = 0L

        fun vadTook(ns: Long) {
            vadWindows++
            vadNs += ns
            vadMostNs = maxOf(vadMostNs, ns)
        }

        fun line() = String.format(
            Locale.ROOT, "envPeak=%s peakGainDb=%.1f vadWindows=%d",
            gain.envPeak?.let { String.format(Locale.ROOT, "%.1f", it) }, 20 * log10(gain.peakGain), vadWindows,
        )

        // Locale.ROOT: uat/scripts/12-voice.py parses it, a decimal comma would not
        fun log() = Timber.d(
            String.format(
                Locale.ROOT,
                "voice capture: liftFrame=%s stopAt=%s read=%d envPeak=%s peakGainDb=%.1f vadWindows=%d vadMeanUs=%d vadMostUs=%d",
                end.liftFrame, end.stopAt, end.read,
                gain.envPeak?.let { String.format(Locale.ROOT, "%.1f", it) }, 20 * log10(gain.peakGain),
                vadWindows, if (vadWindows > 0) vadNs / vadWindows / NS_PER_US else 0L, vadMostNs / NS_PER_US,
            )
        )
    }

    private fun open(): AudioRecord? {
        for ((encoding, bytes) in ENCODINGS) {
            val min = AudioRecord.getMinBufferSize(VoiceEngine.SAMPLE_RATE, CHANNEL, encoding)
            // two seconds' room, should the reading fall behind; a HAL refusing that still records with its least
            for (size in listOf(maxOf(min, VoiceEngine.SAMPLE_RATE * bytes * BUFFER_S), min).distinct()) {
                if (size <= 0) continue
                val record = try {
                    record(encoding, size)
                } catch (e: SecurityException) {
                    Timber.w(e, "microphone")
                    return null
                }
                if (record != null) return record
            }
        }
        return null
    }

    @SuppressLint("MissingPermission")
    private fun record(encoding: Int, size: Int): AudioRecord? {
        val record = try {
            AudioRecord(MediaRecorder.AudioSource.VOICE_RECOGNITION, VoiceEngine.SAMPLE_RATE, CHANNEL, encoding, size)
        } catch (e: IllegalArgumentException) {
            Timber.w(e, "microphone")
            return null
        }
        if (record.state == AudioRecord.STATE_INITIALIZED) return record
        record.release()
        return null
    }

    private suspend fun listen(record: AudioRecord, opening: Opening, vad: Vad?) {
        val buffer = FloatArray(VoiceEngine.WINDOW)
        val shorts = if (record.audioFormat == AudioFormat.ENCODING_PCM_16BIT) ShortArray(VoiceEngine.WINDOW) else null
        val timestamp = AudioTimestamp()
        // the device UAT's clips in place of the microphone (VoiceClipMic); none in a release
        val clips = if (BuildConfig.DEBUG) VoiceClipMic.feed() else null
        var windows = 0
        // a detector failing on a window is dropped from there (all kept), logged; not told as the microphone's failure
        var detector = vad
        // the enhanced voice's; taken after the start, so the first words wait in the record's buffer
        val odds = Odds(if (VoiceEngine.engine() == VoiceEngine.FUN) oddsVad() else null).also { talkOdds = it }
        try {
            while (currentCoroutineContext().isActive) {
                val n = clips?.read(buffer) ?: read(record, buffer, shorts)
                if (n < 0) {
                    // lifted already, in the tail: what was said is typed; a failure is told only while still spoken into
                    if (liftAt == null) tell { failed(Failure.NoMicrophone) }
                    return
                }
                val over = opening.end.window(n, SystemClock.uptimeMillis(), liftAt) {
                    if (clips == null) stamp(record, timestamp, it) else null
                }
                if (n == 0) {
                    if (over) return
                    delay(EMPTY_READ_WAIT_MS)
                    continue
                }
                val onset = opening.onset.window(buffer, n)
                if (opening.onset.silent()) tell { silent() }
                if (onset) {
                    tell { ready() }
                    if (timed) {
                        readyAt = SystemClock.uptimeMillis()
                        Timber.d("voice ready: fromStartMs=%d", readyAt - startedAt)
                    }
                }
                val samples = buffer.copyOf(n)
                opening.gain.apply(samples)
                val speech = detector?.let {
                    @Suppress("TooGenericExceptionCaught")
                    try {
                        speech(it, samples, opening)
                    } catch (e: Exception) {
                        Timber.w(e, "voice vad")
                        detector = null
                        null
                    }
                }
                quiet.window(buffer, n, speech)
                audio.trySend(Window(samples, odds.next(samples)))
                if (++windows % LEVEL_EVERY == 0) {
                    val level = rms(samples)
                    tell { level(level) }
                }
                if (over) return
            }
        } finally {
            clips?.close()
            odds.close()
        }
    }

    /** silero's odds for FunTalk's cuts ([VoiceOdds]); the detector goes back to VoiceEngine for the next talk. */
    private class Odds(vad: Vad?) {
        private val taken = vad
        private val odds = VoiceOdds(VoiceEngine.WINDOW, VoiceEngine.SAMPLE_RATE, vad?.let { v -> { w: FloatArray -> score(v, w) } })

        val speech get() = odds.speech

        fun next(samples: FloatArray) = odds.next(samples)

        fun close() {
            taken?.let(VoiceEngine::offerOddsVad)
        }

        private companion object {
            // sherpa's JNI says -1 when it failed rather than throwing
            fun score(vad: Vad, window: FloatArray) = try {
                vad.compute(window)
            } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
                Timber.w(e, "voice vad odds")
                -1f
            }
        }
    }

    private fun oddsVad(): Vad? = try {
        VoiceEngine.takeOddsVad()
    } catch (@Suppress("TooGenericExceptionCaught") e: Throwable) {
        Timber.w(e, "voice vad odds")
        null
    }

    private fun speech(vad: Vad, samples: FloatArray, opening: Opening): Boolean {
        val at = System.nanoTime()
        vad.acceptWaveform(samples)
        if (!vad.empty()) vad.clear()
        val speech = vad.isSpeechDetected()
        opening.vadTook(System.nanoTime() - at)
        return speech
    }

    /**
     * From the record's timestamp (CLOCK_MONOTONIC, as uptime), so the tail counts from the finger, not
     * from the capture path's latency; without one, from what is read.
     */
    private fun stamp(record: AudioRecord, timestamp: AudioTimestamp, at: Long): VoiceCaptureEnd.Stamp? {
        if (record.getTimestamp(timestamp, AudioTimestamp.TIMEBASE_MONOTONIC) != AudioRecord.SUCCESS) return null
        val frame = VoiceCaptureEnd.frameAt(timestamp.framePosition, timestamp.nanoTime, at * NS_PER_MS, VoiceEngine.SAMPLE_RATE)
        return frame?.let { VoiceCaptureEnd.Stamp(it, timestamp.framePosition) }
    }

    private fun read(record: AudioRecord, buffer: FloatArray, shorts: ShortArray?): Int {
        if (shorts == null) return record.read(buffer, 0, buffer.size, AudioRecord.READ_BLOCKING)
        val n = record.read(shorts, 0, shorts.size, AudioRecord.READ_BLOCKING)
        for (i in 0 until n) buffer[i] = shorts[i] / PCM_16BIT_SCALE
        return n
    }

    private fun rms(samples: FloatArray): Float {
        var sum = 0f
        for (s in samples) sum += s * s
        // speech at a phone's distance is some 0.05 to 0.2: scaled so that reads as most of the way
        return (sqrt(sum / samples.size) * LEVEL_SCALE).coerceIn(0f, 1f)
    }

    companion object {
        private const val CHANNEL = AudioFormat.CHANNEL_IN_MONO
        // float as the VAD and recognizer take it, where the capture path has it; else 16-bit, which every device records in
        private val ENCODINGS = listOf(
            AudioFormat.ENCODING_PCM_FLOAT to Float.SIZE_BYTES,
            AudioFormat.ENCODING_PCM_16BIT to Short.SIZE_BYTES,
        )
        private const val PCM_16BIT_SCALE = 32768f
        private const val LEVEL_EVERY = 3
        private const val LEVEL_SCALE = 5f
        private const val NS_PER_MS = 1_000_000L
        private const val NS_PER_US = 1_000L
        private const val BUFFER_S = 2
        private const val EMPTY_READ_WAIT_MS = 5L
    }
}

internal suspend fun <T> cancelledElsewhereAs(fallback: T, block: suspend () -> T): T = try {
    block()
} catch (e: CancellationException) {
    if (!currentCoroutineContext().isActive) throw e
    Timber.w(e, "cancelled elsewhere")
    fallback
}

/** A model load's failure as told: a library not loading for the enhanced pack is its runtime missing, not a model. */
// a microphone read that never returns leaves the talk unreleased, its own clock never started: the session's then
internal fun funOverdue(worked: Boolean, released: Boolean, overdue: () -> Boolean): Boolean? =
    if (worked) true else if (!released) null else overdue()

internal fun loadFailure(e: Throwable, engine: String?): VoiceListener.Failure =
    if (e is LinkageError && engine == VoiceEngine.FUN) VoiceListener.Failure.FunUnavailable else VoiceListener.Failure.NoModel
