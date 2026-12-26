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
import com.k2fsa.sherpa.onnx.OnlineStream
import com.k2fsa.sherpa.onnx.Vad
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.asExecutor
import kotlinx.coroutines.cancel
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeoutOrNull
import org.fcitx.fcitx5.android.BuildConfig
import org.fcitx.fcitx5.android.daemon.HostConnection
import org.fcitx.fcitx5.android.data.voice.VoiceWritingManager
import org.fcitx.fcitx5.android.engine.rs.ffi.RsCalibration
import org.fcitx.fcitx5.android.engine.rs.ffi.RsFailure
import org.fcitx.fcitx5.android.engine.rs.ffi.RsFunCall
import org.fcitx.fcitx5.android.engine.rs.ffi.RsFunCallKind
import org.fcitx.fcitx5.android.engine.rs.ffi.RsFunPace
import org.fcitx.fcitx5.android.engine.rs.ffi.RsFunResult
import org.fcitx.fcitx5.android.engine.rs.ffi.RsHeard
import org.fcitx.fcitx5.android.engine.rs.ffi.RsLabels
import org.fcitx.fcitx5.android.engine.rs.ffi.RsLoaded
import org.fcitx.fcitx5.android.engine.rs.ffi.RsSegment
import org.fcitx.fcitx5.android.engine.rs.ffi.RsTier
import org.fcitx.fcitx5.android.engine.rs.ffi.RsVadAnswer
import org.fcitx.fcitx5.android.engine.rs.ffi.RsVadAsk
import org.fcitx.fcitx5.android.engine.rs.ffi.RsVoiceEngine
import org.fcitx.fcitx5.android.engine.rs.ffi.RsVoiceEvent
import org.fcitx.fcitx5.android.engine.rs.ffi.RsVoiceSet
import org.fcitx.fcitx5.android.engine.rs.ffi.RsWritingRule
import org.fcitx.fcitx5.android.engine.rs.ffi.VoiceLanguage
import org.fcitx.fcitx5.android.input.voice.funasr.FunCalibration
import org.fcitx.fcitx5.android.input.voice.funasr.FunMarks
import org.fcitx.fcitx5.android.input.voice.funasr.FunPace
import org.fcitx.fcitx5.android.input.voice.funasr.FunRecognizer
import org.fcitx.fcitx5.android.input.voice.funasr.SlowedRecognizer
import org.fcitx.fcitx5.android.input.voice.funasr.Tier
import org.fcitx.fcitx5.android.utils.appContext
import timber.log.Timber
import java.util.Locale
import java.util.concurrent.Executor

/**
 * What a talk asks of the engine, as `youmo-voice` asks it: each answer in time or none, on the asking thread (the
 * talk's). [replacing]: the user's words the talk puts in, the run's own pick table the same ones.
 */
internal class VoiceRunLanguage(private val language: VoiceChoice.Language) : VoiceLanguage {
    @Volatile
    var replacing: VoiceHomophones = VoiceHomophones.NONE

    @Volatile
    var listener: VoiceListener? = null

    override fun boundaries(texts: List<String>): Map<String, List<Int>> =
        asked("voice word boundaries", emptyMap()) { language.boundaries(texts).mapValues { it.value.toList() } }

    override fun logProbs(texts: List<String>): List<Float>? = asked("voice log probs", null) { language.logProbs(texts)?.toList() }

    override fun pick(text: String, before: String, blocked: List<String>): String? {
        val at = SystemClock.uptimeMillis()
        return asked("voice user words", null) { language.pick(replacing, text, before, blocked) }
            .also { listener?.picked(SystemClock.uptimeMillis() - at) }
    }

    override fun stretches(texts: List<String>) = asked("voice stretches", Unit) { language.stretches(texts) }

    override fun alike(text: String): List<String> = asked("voice alike", emptyList()) { language.alike(text) }

    // nothing thrown back into Rust, an Error neither: a callback's throw would panic the run
    private fun <T> asked(tag: String, fallback: T, block: suspend () -> T): T = try {
        runBlocking { block() }
    } catch (@Suppress("TooGenericExceptionCaught") e: Throwable) {
        Timber.w(e, tag)
        fallback
    }
}

/**
 * The device's microphone and the voice pack's models for one talk: sherpa-onnx's stream and silero on the talk's
 * thread, Fun-ASR-Nano on [FunEngine.thread], the polish tagger. Loaded once a talk through [VoiceEngine]'s count.
 */
internal class DeviceVoiceModels(
    private val fcitx: HostConnection,
    private val language: VoiceRunLanguage,
    private val habits: Boolean,
    private val units: Boolean,
    // null: other apps' playback goes on (说话时暂停播放 off)
    audio: AudioManager?,
    // 灵敏度's, for the base detector
    private val threshold: Float,
) : VoiceModels {

    // an Error too is caught where it matters: on this scope it would end the process
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val main = Handler(Looper.getMainLooper())

    // [closed] set, and what close() lets go kept, under it: what a load makes after close() ran is let go by the load
    private val closing = Any()

    @Volatile
    private var closed = false

    // set once loaded, on the talk's thread after
    @Volatile
    private var models: VoiceEngine.Models? = null
    private var stream: XasrDecoding? = null
    private var funCalls: FunCalls? = null
    private var heatWatch: AutoCloseable? = null
    @Volatile
    private var heatRead: VoiceHeat.Reading? = null
    private val slow = if (BuildConfig.DEBUG) VoiceDebug.slow else 1.0

    // the talk's thread's: silero for the speech the base recognizer is fed, another for the enhanced voice's cuts
    private var detector: VoiceEngine.FlagVad? = null
    private var detectorTaken = false
    private var odds: Vad? = null
    private var oddsTaken = false
    private var vadWindows = 0
    private var vadNs = 0L
    private var vadMostNs = 0L

    @Volatile
    private var recording: AudioRecord? = null
    @Volatile
    private var micStopped = false
    // the run asks nothing more of its reads
    @Volatile
    private var micDone = false
    @Volatile
    private var sink: VoiceSink? = null
    private val focus = audio?.let { VoiceFocus(it) { sink?.interrupted() } }

    override val enhanced = VoiceEngine.engine() == VoiceEngine.FUN

    override fun load(sink: VoiceSink) {
        this.sink = sink
        scope.launch { VoiceEngine.prepareVad(odds = enhanced, threshold = threshold) { Timber.w(it, "voice vad") } }
        scope.launch {
            var toldLoading = false
            val tellLoading = {
                if (!toldLoading) {
                    toldLoading = true
                    sink.loading()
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
                VoiceEngine.letGoVadIfIdle()
                sink.failed(loadFailure(e, VoiceEngine.engine()))
                return@launch
            }
            // told outside: a throw there after the models are kept would let them go twice, here and in close()
            val made = try {
                val words = cancelledElsewhereAs(VoiceHotwords.Words.NONE) {
                    try {
                        VoiceEngine.userHotwords(fcitx, habits)
                    } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
                        Timber.w(e, "voice hotwords")
                        VoiceHotwords.Words.NONE
                    }
                }
                val rs = made(loaded, words)
                if (!keptUnlessClosed({}) { models = loaded }) {
                    main.post { VoiceEngine.release() }
                    return@launch
                }
                rs
            } catch (e: CancellationException) {
                main.post { VoiceEngine.release() }
                throw e
            } catch (@Suppress("TooGenericExceptionCaught") e: Throwable) {
                // an Error past the acquire: let go, told as the models' failure
                Timber.w(e, "voice load")
                main.post { VoiceEngine.release() }
                sink.failed(RsFailure.NO_MODEL)
                return@launch
            }
            sink.loaded(made)
        }
    }

    private suspend fun made(loaded: VoiceEngine.Models, words: VoiceHotwords.Words): RsLoaded {
        val isFun = loaded is VoiceEngine.Models.Fun
        // Fun-ASR is told the user's words and writes them itself; only those put in unasked are replaced after it
        language.replacing = if (isFun) words.homophones.alwaysOnly() else words.homophones
        val set: RsVoiceSet? = if (words.homophones.isEmpty) null else cancelledElsewhereAs(null) {
            try {
                withTimeoutOrNull(SET_MS) { fcitx.runOnReady { voiceSet(words.homophones) } }
            } catch (e: CancellationException) {
                throw e
            } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
                Timber.w(e, "voice homophones")
                null
            }
        }
        currentCoroutineContext().ensureActive()
        val calibration = when (loaded) {
            is VoiceEngine.Models.Fun -> {
                funCalls = FunEngine.Recognizer(loaded.asr, loaded.hints).let { FunCalls(if (slow > 1.0) SlowedRecognizer(it, slow) else it) }
                val power = appContext.getSystemService(PowerManager::class.java)
                val watch = VoiceHeat(power).watch {
                    heatRead = it
                    sink?.heat(if (BuildConfig.DEBUG && VoiceDebug.hot) RsTier.PART_BY_PART else it.tier.rs)
                }
                keptUnlessClosed(watch::close) { heatWatch = watch }
                VoiceFunCalibration.of(appContext).load(loaded.version).rs
            }
            is VoiceEngine.Models.Xasr -> {
                // may overlap the last talk's tail decoding on voice-run: CreateStream shares only the hotwords graph, under
                // last_hotwords_mutex_ (lib/sherpa-onnx's online-recognizer-transducer-impl.h)
                val made = XasrDecoding(loaded.recognizer, VoiceEngine.stream(loaded.recognizer, words))
                keptUnlessClosed(made.stream::release) { stream = made }
                RsCalibration(0.0, 0.0, 0.0, 0)
            }
        }
        // Fun-ASR writes its own marks, kept: written CER measured 13.98 kept against 14.34 with the polish's
        val strip = isFun && BuildConfig.DEBUG && VoiceDebug.marks == FunMarks.STRIP
        return RsLoaded(
            if (isFun) RsVoiceEngine.FUN else RsVoiceEngine.BASE,
            loaded.polisher?.tags,
            funMarksStrip = strip,
            units = units,
            writing = VoiceWritingManager.rules().map { RsWritingRule(it.said, it.written, it.afterNumber) },
            homophones = set,
            blocked = words.blockedWords,
            held = words.held.toList(),
            calibration = calibration,
        )
    }

    override fun startMicrophone(sink: VoiceSink) {
        this.sink = sink
        scope.launch {
            try {
                capture(sink)
            } catch (e: CancellationException) {
                throw e
            } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
                Timber.w(e, "voice microphone")
                sink.failed(RsFailure.MICROPHONE_LOST)
            }
        }
    }

    private fun capture(sink: VoiceSink) {
        val record = open()
        if (record == null) {
            sink.failed(RsFailure.NO_MICROPHONE)
            return
        }
        try {
            if (micStopped) return
            recording = record
            focus?.take()
            record.startRecording()
            listen(record, sink)
        } finally {
            recording = null
            try {
                record.stop()
            } catch (e: IllegalStateException) {
                Timber.w(e, "voice record stop")
            }
            focus?.giveBack()
            record.release()
        }
    }

    private fun listen(record: AudioRecord, sink: VoiceSink) {
        val shorts = if (record.audioFormat == AudioFormat.ENCODING_PCM_16BIT) ShortArray(VoiceEngine.WINDOW) else null
        val timestamp = AudioTimestamp()
        // the device UAT's clips in place of the microphone (VoiceClipMic); none in a release
        val clips = if (BuildConfig.DEBUG) VoiceClipMic.feed() else null
        try {
            while (!micStopped) {
                val buffer = FloatArray(VoiceEngine.WINDOW)
                val n = clips?.read(buffer) ?: read(record, buffer, shorts)
                val now = SystemClock.uptimeMillis()
                if (micStopped) return
                if (n < 0) {
                    sink.failed(RsFailure.MICROPHONE_LOST)
                    return
                }
                if (n == 0) {
                    Thread.sleep(EMPTY_READ_WAIT_MS)
                    continue
                }
                // the record's position on the monotonic clock (uptime's), so the tail counts from the finger
                val stamped = clips == null && record.getTimestamp(timestamp, AudioTimestamp.TIMEBASE_MONOTONIC) == AudioRecord.SUCCESS
                sink.pcm(if (n == buffer.size) buffer else buffer.copyOf(n), now, if (stamped) timestamp.framePosition else 0, if (stamped) timestamp.nanoTime else 0)
            }
        } finally {
            clips?.close()
        }
    }

    override fun stopMicrophone() {
        micDone = true
        stopRecording()
    }

    override fun closeMicrophone() {
        micStopped = true
        // the main thread not waiting for the audio service
        scope.launch { stopRecording() }
    }

    // from here, not only on the capture thread: its own stop comes after a read that may not return
    private fun stopRecording() {
        micStopped = true
        recording?.let {
            try {
                it.stop()
            } catch (e: IllegalStateException) {
                Timber.w(e, "voice record stop")
            }
        }
        focus?.giveBack()
    }

    // silero kept past the stop: the run asks for the last windows' scores in the push that stops the microphone
    override fun vad(asks: List<RsVadAsk>): List<RsVadAnswer> = asks.map { ask ->
        RsVadAnswer(ask.forSilero.let(::speech), ask.odds?.let(::odds))
    }.also { if (micDone) letGoVads() }

    // a detector failing on a window is dropped from there (all kept), logged
    private fun speech(window: FloatArray): Boolean? {
        if (!detectorTaken) {
            detectorTaken = true
            detector = try {
                VoiceEngine.takeVad(threshold)
            } catch (@Suppress("TooGenericExceptionCaught") e: Throwable) {
                Timber.w(e, "voice vad")
                null
            }
        }
        val vad = detector?.vad ?: return null
        val at = System.nanoTime()
        return try {
            vad.acceptWaveform(window)
            if (!vad.empty()) vad.clear()
            vad.isSpeechDetected().also {
                val ns = System.nanoTime() - at
                vadWindows++
                vadNs += ns
                vadMostNs = maxOf(vadMostNs, ns)
            }
        } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
            Timber.w(e, "voice vad")
            detector = null
            vad.release()
            null
        }
    }

    // sherpa's JNI says -1 when it failed rather than throwing
    private fun odds(window: FloatArray): Float? {
        if (!oddsTaken) {
            oddsTaken = true
            odds = try {
                VoiceEngine.takeOddsVad()
            } catch (@Suppress("TooGenericExceptionCaught") e: Throwable) {
                Timber.w(e, "voice vad odds")
                null
            }
        }
        val vad = odds ?: return null
        return try {
            vad.compute(window)
        } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
            Timber.w(e, "voice vad odds")
            -1f
        }
    }

    private fun letGoVads() {
        detector?.let(VoiceEngine::offerVad)
        detector = null
        odds?.let(VoiceEngine::offerOddsVad)
        odds = null
    }

    override fun feed(samples: FloatArray): List<RsVoiceEvent> =
        checkNotNull(stream) { "fed before the base model loaded" }.feed(samples)

    override fun finish(padding: Int): List<RsVoiceEvent> =
        checkNotNull(stream) { "finished before the base model loaded" }.finish(padding)

    override fun tag(text: IntArray): RsLabels? {
        val polisher = models?.polisher ?: return null
        return try {
            polisher.labels(text)
        } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
            Timber.w(e, "voice polish")
            null
        }
    }

    override fun decodeFun(call: RsFunCall, sink: VoiceSink) =
        checkNotNull(funCalls) { "a Fun call before the enhanced model loaded" }.decode(call, sink)

    override fun abortFun() {
        funCalls?.abort()
    }

    override fun vadLine(): String = String.format(
        Locale.ROOT, " vadMeanUs=%d vadMostUs=%d", if (vadWindows > 0) vadNs / vadWindows / NS_PER_US else 0L, vadMostNs / NS_PER_US,
    )

    override fun heatLine(): String {
        val heat = heatRead
        return String.format(
            Locale.ROOT, " thermal=%d headroom=%.2f powerSave=%d",
            heat?.status ?: -1, heat?.headroom ?: Float.NaN, if (heat?.powerSave == true) 1 else 0,
        )
    }

    // false, and [letGo] run, once closed
    private inline fun keptUnlessClosed(letGo: () -> Unit, keep: () -> Unit): Boolean = synchronized(closing) {
        if (closed) letGo() else keep()
        !closed
    }

    override fun close(calibration: RsCalibration?) {
        val loaded = synchronized(closing) {
            closed = true
            models
        }
        stopMicrophone()
        letGoVads()
        sink = null
        heatWatch?.close()
        stream?.stream?.release()
        stream = null
        // the debug slow-down is not this phone's speed
        if (loaded is VoiceEngine.Models.Fun && calibration != null && slow <= 1.0) {
            VoiceFunCalibration.of(appContext).save(loaded.version, calibration.kt)
        }
        scope.cancel()
        if (loaded != null) main.post { VoiceEngine.release() }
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

    private fun read(record: AudioRecord, buffer: FloatArray, shorts: ShortArray?): Int {
        if (shorts == null) return record.read(buffer, 0, buffer.size, AudioRecord.READ_BLOCKING)
        val n = record.read(shorts, 0, shorts.size, AudioRecord.READ_BLOCKING)
        for (i in 0 until n) buffer[i] = shorts[i] / PCM_16BIT_SCALE
        return n
    }

    private companion object {
        const val CHANNEL = AudioFormat.CHANNEL_IN_MONO
        // float as the VAD and recognizer take it, where the capture path has it; else 16-bit, which every device records in
        val ENCODINGS = listOf(
            AudioFormat.ENCODING_PCM_FLOAT to Float.SIZE_BYTES,
            AudioFormat.ENCODING_PCM_16BIT to Short.SIZE_BYTES,
        )
        const val PCM_16BIT_SCALE = 32768f
        const val NS_PER_US = 1_000L
        const val BUFFER_S = 2
        const val EMPTY_READ_WAIT_MS = 5L
        // the user's words crossed into the engine's set; the engine busy: none put in this talk
        const val SET_MS = 2000L
    }
}

private val Tier.rs get() = if (this == Tier.STREAM) RsTier.STREAM else RsTier.PART_BY_PART

private val RsFunPace.kt get() = when (this) {
    RsFunPace.NONE -> FunPace.NONE
    RsFunPace.DRAFT -> FunPace.DRAFT
    RsFunPace.FAST -> FunPace.FAST
}

private val FunCalibration.State.rs get() = RsCalibration(tickMs0, tickMsPerS, wholeMsPerS, samples)

private val RsCalibration.kt get() = FunCalibration.State(tickMs0, tickMsPerS, wholeMsPerS, samples)

/**
 * One talk's calls on the recognizer every talk shares, all on [on] one after another: a call that hangs holds the next
 * talk's back and never runs beside them.
 */
internal class FunCalls(private val recognizer: FunRecognizer, private val on: Executor = FunEngine.thread.asExecutor()) {
    private val lock = Any()
    private var issued = 0L
    private var abortedUpTo = 0L
    private var running = false

    fun decode(call: RsFunCall, sink: VoiceSink) {
        val id = synchronized(lock) { ++issued }
        on.execute {
            try {
                if (!begin(id, call)) {
                    sink.funText(null, false)
                    return@execute
                }
                val paced = recognizer.pace(call.pace.kt, call.targetMs)
                val n = call.samples.size
                val result = when (val kind = call.kind) {
                    is RsFunCallKind.Tick -> recognizer.tick(call.samples, 0, n, kind.isFinal)
                    is RsFunCallKind.Whole -> recognizer.whole(call.samples, 0, n, call.draft, call.banned, call.hotwords)
                    is RsFunCallKind.Seam -> recognizer.seam(call.samples, 0, n, kind.prefix, call.draft, call.banned, call.hotwords)
                }
                sink.funText(result?.let { RsFunResult(it.text, it.ms, it.hitCap) }, paced)
            } catch (@Suppress("TooGenericExceptionCaught") e: Throwable) {
                sink.funFailed(e)
            } finally {
                synchronized(lock) { running = false }
            }
        }
    }

    // under the lock, as the abort is: an abort meant for an earlier call never reaches this one
    private fun begin(id: Long, call: RsFunCall): Boolean {
        if (call.partEndFirst) recognizer.partEnd()
        return synchronized(lock) {
            recognizer.resetAbort()
            running = id > abortedUpTo
            running
        }
    }

    /** This talk's calls, the one under way too; another talk's under way goes on. */
    fun abort() = synchronized(lock) {
        abortedUpTo = issued
        if (running) recognizer.abort()
    }
}

/** The base recognizer's stream decoded as far as it is fed: a segment's end reset there, each answered as an event. */
internal class XasrDecoding(private val recognizer: OnlineRecognizer, val stream: OnlineStream) {
    fun feed(samples: FloatArray): List<RsVoiceEvent> {
        stream.acceptWaveform(samples, VoiceEngine.SAMPLE_RATE)
        return decoded()
    }

    fun finish(padding: Int): List<RsVoiceEvent> {
        stream.acceptWaveform(FloatArray(padding), VoiceEngine.SAMPLE_RATE)
        stream.inputFinished()
        val events = decoded()
        val (segment, heard) = result()
        return events + RsVoiceEvent.Final(segment, heard)
    }

    private fun decoded(): List<RsVoiceEvent> {
        val events = ArrayList<RsVoiceEvent>(1)
        while (recognizer.isReady(stream)) {
            recognizer.decode(stream)
            if (recognizer.isEndpoint(stream)) {
                val (segment, heard) = result()
                events += RsVoiceEvent.Endpoint(segment, heard)
                recognizer.reset(stream)
            } else {
                events += RsVoiceEvent.Partial(recognizer.getResult(stream).text)
            }
        }
        return events
    }

    private fun result(): Pair<RsSegment, RsHeard> {
        val result = recognizer.getResult(stream)
        return RsSegment(result.text, result.timestamps.firstOrNull()) to
            RsHeard(result.nbest.toList(), result.nbestScores.toList(), result.text)
    }
}
