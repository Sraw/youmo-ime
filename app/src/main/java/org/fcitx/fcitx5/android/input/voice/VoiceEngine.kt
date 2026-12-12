/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import android.content.ComponentCallbacks2
import android.content.res.Configuration
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import androidx.annotation.VisibleForTesting
import com.k2fsa.sherpa.onnx.EndpointConfig
import com.k2fsa.sherpa.onnx.EndpointRule
import com.k2fsa.sherpa.onnx.FeatureConfig
import com.k2fsa.sherpa.onnx.OnlineModelConfig
import com.k2fsa.sherpa.onnx.OnlineRecognizer
import com.k2fsa.sherpa.onnx.OnlineRecognizerConfig
import com.k2fsa.sherpa.onnx.OnlineRecognizerResult
import com.k2fsa.sherpa.onnx.OnlineStream
import com.k2fsa.sherpa.onnx.OnlineTransducerModelConfig
import com.k2fsa.sherpa.onnx.SileroVadModelConfig
import com.k2fsa.sherpa.onnx.Vad
import com.k2fsa.sherpa.onnx.VadModelConfig
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.asExecutor
import kotlinx.coroutines.async
import kotlinx.coroutines.job
import kotlinx.coroutines.joinAll
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull
import org.fcitx.fcitx5.android.daemon.HostConnection
import org.fcitx.fcitx5.android.data.pack.AppData
import org.fcitx.fcitx5.android.data.pack.DataSource
import org.fcitx.fcitx5.android.data.pack.PackStore
import org.fcitx.fcitx5.android.funasr.FunAsr
import org.fcitx.fcitx5.android.pack.PackKind
import org.fcitx.fcitx5.android.pack.PackStatus
import org.fcitx.fcitx5.android.pack.manifest
import org.fcitx.fcitx5.android.utils.appContext
import timber.log.Timber
import java.io.File
import java.io.IOException

/**
 * The voice pack's recognizer (X-ASR streaming, or Fun-ASR-Nano for the enhanced pack, by its manifest's engine) and
 * the polish tagger ([VoicePolisher]): read once (a second or two, 400 to 700 MB) and kept while voice is in use; let
 * go a while after the talk ends, so coming back soon is instant without holding the memory all day.
 */
object VoiceEngine {

    const val SAMPLE_RATE = 16000

    // the microphone read 32 ms at a time
    const val WINDOW = 512

    /**
     * Zeros after the speech so the last chunk (1.92 s) is decoded, plus half a second; shorter lost the
     * last character more often. Changing it requires raising voice.minVersion (app/packs.properties): it
     * holds only for the pack's encoder chunk, and an older pack would still be Ready.
     */
    const val TAIL_PADDING = SAMPLE_RATE * 242 / 100

    private const val DIR = "voice"
    private const val KEEP_MS = 2 * 60 * 1000L
    // the enhanced pack's ~700 MB let go sooner: its reload is ~0.5 s and a few per cent of a talk's CPU
    private const val FUN_KEEP_MS = 60 * 1000L
    // on a Snapdragon 845, 4 threads are no faster than 3, and 3 leave a big core to the UI
    private val THREADS = minOf(3, Runtime.getRuntime().availableProcessors() - 1).coerceAtLeast(1)
    // the n-best VoiceRerank ranks again
    private const val BEAM = 16

    /** [polisher] null: the text as recognized, cleaned. */
    sealed class Models(val polisher: VoicePolisher?, val dir: File?) {
        class Xasr(val recognizer: OnlineRecognizer, polisher: VoicePolisher?, dir: File?) : Models(polisher, dir)

        /**
         * [version]: the pack's, which its speed is learnt by ([VoiceFunCalibration]); [hints]: [asr]'s calls told to the
         * phone's ADPF, closed with it.
         */
        class Fun(val asr: FunAsr, polisher: VoicePolisher?, dir: File?, val version: Int) : Models(polisher, dir) {
            internal val hints = FunHints.of(asr)
        }

        // under [lock], no talk holding them
        fun release() {
            when (this) {
                is Xasr -> recognizer.release()
                is Fun -> {
                    hints.close()
                    asr.close()
                }
            }
            polisher?.close()
        }
    }

    const val XASR = "xasr"
    const val FUN = "fun"

    /** The voice pack's engine; null without a usable one. */
    fun engine(): String? = engineOf(PackStore.status(PackKind.VOICE))

    /**
     * Every listener's recognizer calls, one at a time: a talk's tail still decoding and the next talk's
     * stream on the same recognizer (which keeps its last hotword graph) never run at once. Decodes
     * suspend, so listeners still interleave on this one thread.
     */
    @OptIn(ExperimentalCoroutinesApi::class)
    val decoder: CoroutineDispatcher = Dispatchers.Default.limitedParallelism(1)

    private val lock = Any()
    // written under [lock]; read without it by offerVad (the capture thread), which must not wait out a model load
    @Volatile
    private var models: Models? = null
    @Volatile
    private var users = 0
    private val main = Handler(Looper.getMainLooper())
    // on a worker: onnxruntime tearing its sessions down on the main thread could drop the keyboard's frames
    private val letGo = Runnable {
        Dispatchers.IO.asExecutor().execute {
            synchronized(lock) {
                if (users == 0) unload()
            }
        }
    }

    // under [lock], no talk holding them
    private fun unload() {
        models?.release()
        models = null
        spareVad.clear()
        spareOdds.clear()
    }

    // under [lock]
    private var trimWatched = false

    // the enhanced pack's 700 MB, much of it copied out of the files to be fast, let go at once when the system asks
    private val trimmed = object : ComponentCallbacks2 {
        override fun onTrimMemory(level: Int) {
            if (trimLetsGo(level) && models is Models.Fun) main.post(letGo)
        }

        override fun onConfigurationChanged(newConfig: Configuration) = Unit

        @Deprecated("Deprecated in Java")
        override fun onLowMemory() = onTrimMemory(ComponentCallbacks2.TRIM_MEMORY_COMPLETE)
    }

    /** The models in and of the pack in now: [acquire] reads nothing. Without the lock, which a load holds. */
    fun warm(): Boolean = models.let { it != null && !modelsOutdated(users, it.dir, true, PackStore.dir(PackKind.VOICE)) }

    /** On a worker thread; PackUnavailableException without the voice pack; [loading] before the models are read in. [release] when done. */
    fun acquire(loading: () -> Unit = {}): Models = synchronized(lock) {
        main.removeCallbacks(letGo)
        // a voice pack imported since: the new one's, once no talk holds the old
        val (dir, status) = onePack({ PackStore.status(PackKind.VOICE) }) { PackStore.dir(PackKind.VOICE) }
        if (modelsOutdated(users, models?.dir, models != null, dir)) unload()
        // counted before the load: offerVad, reading it without the lock, keeps the VAD for this talk
        users++
        try {
            models ?: load(dir, status.also { loading() }).also {
                if (it is Models.Fun && !trimWatched) {
                    trimWatched = true
                    main.post { appContext.registerComponentCallbacks(trimmed) }
                }
                models = it
            }
        } catch (@Suppress("TooGenericExceptionCaught") t: Throwable) {
            users--
            throw t
        }
    }

    // sherpa-onnx maps the .ort files by their paths (lib/sherpa-onnx README). All from [dir]: a pack imported meanwhile
    // would give another engine's files
    private fun load(dir: File?, status: PackStatus): Models {
        val data = DataSource({ _ -> dir?.let { DataSource.PackDir.Ready(it) } ?: DataSource.PackDir.Unavailable(status) }, { appContext.assets })
        val file = { name: String -> data.file("$DIR/$name").path }
        return if (engineOf(status) == FUN) {
            val asr = FunEngine.open(file)
            withPolisher(data, asr::close) { Models.Fun(asr, it, dir, (status as PackStatus.Ready).manifest.version) }
        } else {
            val recognizer = OnlineRecognizer(config(file))
            withPolisher(data, recognizer::release) { Models.Xasr(recognizer, it, dir) }
        }
    }

    private inline fun withPolisher(data: DataSource, release: () -> Unit, models: (VoicePolisher?) -> Models): Models {
        val polisher = try {
            polisher(data)
        } catch (@Suppress("TooGenericExceptionCaught") t: Throwable) {
            // an Error from the tagger (out of memory, a library not linked): the recognizer not left to its finalizer
            release()
            throw t
        }
        return models(polisher)
    }

    fun release() = synchronized(lock) {
        users--
        if (users == 0) main.postDelayed(letGo, if (models is Models.Fun) FUN_KEEP_MS else KEEP_MS)
    }

    // voice input without the polish rather than none
    @Suppress("TooGenericExceptionCaught")
    private fun polisher(data: DataSource): VoicePolisher? = try {
        VoicePolisher.open(data)
    } catch (e: Exception) {
        Timber.w(e, "voice polish tagger")
        null
    }

    /**
     * Its search never completes a word the user blocked, even inside a longer one. With user hotwords the
     * recognizer rebuilds its graph (the pack's 78 thousand too) only when they differ from the last
     * stream's: a tenth of a second or more.
     */
    fun stream(recognizer: OnlineRecognizer, words: VoiceHotwords.Words): OnlineStream = when {
        // the blocked words and 生僻字屏蔽's characters
        words.searchBlocked.isNotEmpty() -> recognizer.createStream(words.hotwords, words.searchBlocked)
        words.hotwords.isNotEmpty() -> recognizer.createStream(words.hotwords)
        else -> recognizer.createStream()
    }

    /** Of its hypotheses, the one [VoiceChoice] chooses, one with no 生僻字屏蔽 character first; blocked words were cut in the search. */
    suspend fun choose(result: OnlineRecognizerResult, words: VoiceHotwords.Words, language: VoiceChoice.Language): String {
        val heard = VoiceChoice.Heard(result.nbest.toList(), result.nbestScores, result.text)
        return VoiceChoice.choose(heard, words.blockedWords, language, held = words::holds) { heard }
    }

    /** Read again for each listener; with [habits] off (用我的输入习惯) none of the user's, the blocked still blocked. */
    suspend fun userHotwords(fcitx: HostConnection, habits: Boolean = true): VoiceHotwords.Words {
        // not cancelled with the wait: a late read is remembered for the next listener. One read at a time,
        // with habits on: shared, it serves listeners whose switch differs; each applies its own below
        val read = remembered.shared<Deferred<VoiceHotwords.Words>>({ it.isActive }) { ticket ->
            reading.async {
                // the homophones' failure costs the homophones only, never the hotwords
                val startedAt = SystemClock.uptimeMillis()
                val chars = recognizerChars()
                val words = fcitx.runOnReady {
                    userWords().let { all ->
                        // 生僻字屏蔽: a user word with a held-back character is neither listened for nor put in; held characters are
                        // never completed
                        // apart: the characters, the same list each read, are walked once a 生僻字屏蔽 choice
                        val held = rareHeld(all.map { it.text }) + rareHeld(chars, keep = true)
                        val w = VoiceHotwords.unheld(all, held)
                        val homophones = try {
                            voiceHomophones(w)
                        } catch (e: CancellationException) {
                            throw e
                        } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
                            Timber.w(e, "voice homophones not made")
                            VoiceHomophones.NONE
                        }
                        VoiceHotwords.ofUser(w, held, chars).copy(homophones = homophones)
                    }
                }
                Timber.d("voice hotwords read: %d characters, %d held, %d ms", chars.size, words.held.size, SystemClock.uptimeMillis() - startedAt)
                remembered.read(ticket, words)
            }
        }
        // how many, not which: they are the user's
        return inTimeOrLast(read, remembered, USER_WORDS_MS).withHabits(habits).also { Timber.d("voice hotwords: %d listened for, %d blocked", it.hotwords.split('/').count { w -> w.isNotEmpty() }, it.blockedWords.size) }
    }

    // each a token of its own (tokens.txt), read once from the voice pack; again for a pack put in since
    @Volatile private var tokenChars: Pair<Long, List<String>>? = null

    // Fun-ASR may write any character, with no search to hold one back from: the held ones are written another way after
    private fun recognizerChars(): List<String> = if (engine() == FUN) hanChars else try {
        val file = File(path("tokens.txt"))
        val stamp = file.lastModified()
        tokenChars?.takeIf { it.first == stamp }?.second ?: file.useLines { lines ->
            lines.map { it.substringBefore(' ') }
                .filter { it.codePointCount(0, it.length) == 1 && Character.UnicodeScript.of(it.codePointAt(0)) == Character.UnicodeScript.HAN }
                .toList()
        }.also { tokenChars = stamp to it }
    } catch (e: IOException) {
        Timber.w(e, "voice tokens not read: no character held back from the search")
        emptyList()
    }

    private val hanChars by lazy { ((0x3400..0x4DBF) + (0x4E00..0x9FFF)).map { String(Character.toChars(it)) } }

    // the engine still starting or busy: voice input with the words last read, not a wait
    private const val USER_WORDS_MS = 2000L
    private val remembered = VoiceHotwords.Remembered()
    // a failed read is the awaiting listener's to log (its Deferred), not this scope's
    private val reading = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    // apart from [reading]: waiting for the stretches is not waiting for a read of the words
    private val handing = CoroutineScope(SupervisorJob() + Dispatchers.IO)

    /** Each answer in time or none: no boundaries (VoiceBlocking takes a text as having the word), no scores, none of the user's words put in. */
    fun language(fcitx: HostConnection, keepsStretches: () -> Boolean) = object : VoiceChoice.Language {
        override suspend fun boundaries(texts: List<String>) =
            withTimeoutOrNull(LANGUAGE_MS) { fcitx.runOnReady { wordBoundaries(texts) } }.orEmpty()

        override suspend fun logProbs(texts: List<String>) =
            withTimeoutOrNull(LANGUAGE_MS) { fcitx.runOnReady { logProbs(texts) } }

        override suspend fun pick(homophones: VoiceHomophones, text: String, before: String, blocked: List<String>) =
            withTimeoutOrNull(LANGUAGE_MS) { fcitx.runOnReady { voicePick(homophones, text, before, blocked) } }

        override suspend fun alike(text: String) = withTimeoutOrNull(LANGUAGE_MS) { fcitx.runOnReady { voiceAlike(text) } }.orEmpty()

        // handed over, not waited for: the talk's own scope is cancelled as soon as its text is typed. Where nothing is
        // asked the engine has no use for them and holds no spoken text
        override suspend fun stretches(texts: List<String>) {
            if (!keepsStretches()) return
            handing.launch {
                try {
                    withTimeoutOrNull(LANGUAGE_MS) { fcitx.runOnReady { voiceStretches(texts) } }
                } catch (e: CancellationException) {
                    throw e
                } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
                    Timber.w(e, "voice stretches")
                }
            }
        }
    }

    /** Waits for the stretches handed over so far, so a test can tell none were from not yet. */
    @VisibleForTesting
    internal suspend fun stretchesHandedOver() = handing.coroutineContext.job.children.toList().joinAll()

    // the engine busy or starting: the text as heard, not a wait
    private const val LANGUAGE_MS = 1000L

    // made ahead or kept from the last opening, so the press waits on no model read. Lock-free: under [lock]
    // the capture thread would wait out a whole model load (VoiceSpare)
    private val spareVad = VoiceSpare<Vad> { it.release() }

    // the enhanced pack's: silero's odds of each window for Fun-ASR's cuts, on an instance of its own, as computing them
    // moves the model's state on
    private val spareOdds = VoiceSpare<Vad> { it.release() }

    fun takeVad(): Vad = spareVad.take() ?: vad()

    fun takeOddsVad(): Vad = spareOdds.take() ?: vad()

    /** Kept for the next opening (its state cleared), or let go if one is kept. */
    fun offerVad(vad: Vad) = offer(vad, spareVad)

    fun offerOddsVad(vad: Vad) = offer(vad, spareOdds)

    private fun offer(vad: Vad, spare: VoiceSpare<Vad>) {
        @Suppress("TooGenericExceptionCaught")
        try {
            vad.reset()
        } catch (e: Throwable) {
            // not kept in a state no one knows: let go
            Timber.w(e, "voice vad")
            vad.release()
            return
        }
        // none loaded (they failed): let go now, no letGo would. Read without the lock: a loading talk is counted in users
        val clears = spare.clears
        spare.offer(vad, wanted = users > 0 || models != null, clearsBefore = clears)
        // letGo may have run between the read and the keep: not left ownerless until the next talk
        if (users == 0 && models == null) spare.clear()
    }

    /** One made for a talk whose models failed to load. */
    fun letGoVadIfIdle() = synchronized(lock) {
        if (users == 0) {
            spareVad.clear()
            spareOdds.clear()
        }
    }

    /** Off the main thread. A failure, an Error too, is [failed]'s. [odds]: the enhanced pack's second one too. */
    fun prepareVad(odds: Boolean, failed: (Throwable) -> Unit) {
        spareVad.tryBuild({ vad() }, failed)
        if (odds) spareOdds.tryBuild({ vad() }, failed)
    }

    /**
     * The APK's silero v6.3, not a pack's v4 (in loud noise it cut speech and let the room through). Its segments are not
     * used: the flag is VoiceQuiet's, the odds FunCutter's.
     */
    private fun vad() = Vad(
        assetManager = appContext.assets,
        config = VadModelConfig(
            sileroVadModelConfig = SileroVadModelConfig(
                model = VAD_ASSET,
                threshold = VoiceQuiet.THRESHOLD,
                minSpeechDuration = VoiceQuiet.MIN_SPEECH_S,
                windowSize = WINDOW,
            ),
            sampleRate = SAMPLE_RATE,
            numThreads = 1,
        ),
    )

    // VoiceDataPlugin.APK_VAD_ASSET
    private const val VAD_ASSET = "vad/silero_vad_v6.3.onnx"
    private const val RULE2_SILENCE_S = 1.2f

    private fun path(name: String) = AppData.file("$DIR/$name").path

    private fun config(file: (String) -> String) = OnlineRecognizerConfig(
        featConfig = FeatureConfig(sampleRate = SAMPLE_RATE, featureDim = 80),
        modelConfig = OnlineModelConfig(
            transducer = OnlineTransducerModelConfig(
                encoder = file("encoder.ort"),
                decoder = file("decoder.ort"),
                joiner = file("joiner.ort"),
            ),
            tokens = file("tokens.txt"),
            numThreads = THREADS,
            modelingUnit = "bpe",
            bpeVocab = file("bpe.vocab"),
        ),
        // rule2 (silence after text) at 1.2 s, the C++ and Python default; the Kotlin API's default is 1.4 s
        enableEndpoint = true,
        endpointConfig = EndpointConfig(rule2 = EndpointRule(true, RULE2_SILENCE_S, 0.0f)),
        // hotwords and the n-best need the beam search
        decodingMethod = "modified_beam_search",
        maxActivePaths = BEAM,
        hotwordsFile = file("hotwords.txt"),
        hotwordsScore = VoiceHotwords.SCORE,
    )
}

internal const val NS_PER_MS = 1_000_000L

/** Memory short while in use, or the app in the background; not the keyboard merely hidden, which the keep is for. */
internal fun trimLetsGo(level: Int): Boolean =
    // Android 14 on sends no RUNNING_* to apps: in use, the keep holds till it runs out
    level == ComponentCallbacks2.TRIM_MEMORY_RUNNING_LOW || level == ComponentCallbacks2.TRIM_MEMORY_RUNNING_CRITICAL ||
        level >= ComponentCallbacks2.TRIM_MEMORY_BACKGROUND

/**
 * The pack's [dir] and [status] of one moment: an equal status (its class, [PackManifest.sameAs]) on both sides of a
 * directory read twice. Not the same object: the Rust shelf makes a new status each read; and a generation's directory
 * is never reused, so the pair is one import's. Unsettled past [tries], no pack: voice unavailable rather than a hang.
 */
internal fun <D : Any> onePack(status: () -> PackStatus, tries: Int = ONE_PACK_TRIES, dir: () -> D?): Pair<D?, PackStatus> {
    repeat(tries) {
        val before = status()
        val read = dir()
        val after = status()
        val manifest = before.manifest
        val same = after::class == before::class && (manifest == null || after.manifest?.sameAs(manifest) == true)
        if (same && dir() == read) return read to before
    }
    Timber.w("the voice pack's status unsettled after %d reads: taken as missing", tries)
    return null to PackStatus.Missing
}

internal const val ONE_PACK_TRIES = 8

internal fun modelsOutdated(users: Int, loadedDir: File?, loaded: Boolean, dir: File?): Boolean =
    users == 0 && loaded && loadedDir != dir

/** A ready voice pack's engine (format 1 packs are X-ASR's, PackManifest's default); null for none usable. */
internal fun engineOf(status: PackStatus): String? = (status as? PackStatus.Ready)?.manifest?.engine

/**
 * [remembered]'s last read where [read] took longer, failed or was cancelled from elsewhere; a cancelled
 * caller stays cancelled ([cancelledElsewhereAs]). A failed read once fell back to no words, typing a blocked word.
 */
@VisibleForTesting
internal suspend fun inTimeOrLast(read: Deferred<VoiceHotwords.Words>, remembered: VoiceHotwords.Remembered, ms: Long): VoiceHotwords.Words {
    val inTime = withTimeoutOrNull(ms) {
        cancelledElsewhereAs(null) {
            try {
                read.await()
            } catch (e: CancellationException) {
                throw e
            } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
                Timber.w(e, "voice hotwords: the read failed")
                null
            }
        }
    }
    // say so: the user's words are dropped
    if (inTime == null) Timber.w("voice hotwords: no answer in %d ms or the read cancelled, the last read used", ms)
    return remembered.inTime(inTime)
}
