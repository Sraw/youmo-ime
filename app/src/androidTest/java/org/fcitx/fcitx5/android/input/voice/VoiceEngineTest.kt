/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import android.os.SystemClock
import androidx.test.platform.app.InstrumentationRegistry
import com.k2fsa.sherpa.onnx.OnlineRecognizer
import com.k2fsa.sherpa.onnx.OnlineRecognizerResult
import com.k2fsa.sherpa.onnx.OnlineStream
import org.fcitx.fcitx5.android.core.RustEngineSetup
import org.fcitx.fcitx5.android.engine.rs.RustVoiceRun
import org.fcitx.fcitx5.android.engine.rs.ffi.RsCalibration
import org.fcitx.fcitx5.android.engine.rs.ffi.RsEndMark
import org.fcitx.fcitx5.android.engine.rs.ffi.RsFunCall
import org.fcitx.fcitx5.android.engine.rs.ffi.RsHeard
import org.fcitx.fcitx5.android.engine.rs.ffi.RsLabels
import org.fcitx.fcitx5.android.engine.rs.ffi.RsLoaded
import org.fcitx.fcitx5.android.engine.rs.ffi.RsPolishFailure
import org.fcitx.fcitx5.android.engine.rs.ffi.RsRunConfig
import org.fcitx.fcitx5.android.engine.rs.ffi.RsSegment
import org.fcitx.fcitx5.android.engine.rs.ffi.RsSensitivity
import org.fcitx.fcitx5.android.engine.rs.ffi.RsVadAnswer
import org.fcitx.fcitx5.android.engine.rs.ffi.RsVadAsk
import org.fcitx.fcitx5.android.engine.rs.ffi.RsVoiceEngine
import org.fcitx.fcitx5.android.engine.rs.ffi.RsVoiceEvent
import org.fcitx.fcitx5.android.engine.rs.ffi.RsVoiceOp
import org.fcitx.fcitx5.android.engine.runtime.UserWord
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/** The packaged models through the streaming recognizer on a recording (an emulator has no microphone). Needs the basic voice pack. */
class VoiceEngineTest {

    private val test = InstrumentationRegistry.getInstrumentation().context

    @Test
    fun aRecordingIsRecognizedAsItStreamsBothTimes() {
        val typed = hear(VoiceHotwords.Words.NONE)
        // the first syllable comes back 开饭, 开放 or 菜饭 as the chunk falls; accuracy is the eval sets' to measure.
        // No polish here, and digits are only the polish model's to write: the numbers stay as heard
        assertEquals(typed, 2, Regex("早上九点至下午五点").findAll(typed).count())
    }

    @Test
    fun theUsersWordsAreListenedFor() {
        // not 开放 for a hotword: the pack has 开放时间, and a hotword ending inside a longer one loses that one's bonus
        val word = UserWord("早上", "zao shang", UserWord.Kind.ADDED)
        val with = topScore(VoiceHotwords.ofUser(listOf(word)))
        val without = topScore(VoiceHotwords.Words.NONE)
        assertTrue("$with with, $without without", with > without)
    }

    @Test
    fun theLastWordsGraphIsTakenAgainForTheSameWordsOnly() {
        // the recognizer keeps the last graph: other words (苹果, not said) get their own, without 早上's bonus
        val said = VoiceHotwords.ofUser(listOf(UserWord("早上", "zao shang", UserWord.Kind.ADDED)))
        val unsaid = VoiceHotwords.ofUser(listOf(UserWord("苹果", "ping guo", UserWord.Kind.ADDED)))
        val first = topScore(said)
        assertEquals(first, topScore(said), SAME_SCORE)
        val other = topScore(unsaid)
        assertTrue("$other other, $first first", other < first)
        assertEquals(first, topScore(said), SAME_SCORE)
    }

    @Test
    fun aBlockedWordStandingAloneIsNotWritten() {
        // blocked words are split char by char, so another hypothesis wins
        val blocked = hear(VoiceHotwords.Words(hotwords = "", blocked = "开 放", blockedWords = listOf("开放"))) { IntArray(it.length + 1) { i -> i } }
        assertTrue(blocked, "开放" !in blocked)
        assertTrue(blocked, "时间早上九点" in blocked || "时间早上9点" in blocked)
    }

    @Test
    fun theBlockInTheSearchTakesTheWordWhereverItIs() {
        val blocked = VoiceHotwords.Words(hotwords = "", blocked = "开 放", blockedWords = listOf("开放"))
        val recognizer = (VoiceEngine.acquire() as VoiceEngine.Models.Xasr).recognizer
        try {
            val text = result(recognizer, VoiceEngine.stream(recognizer, blocked), wav("zh.wav")).text
            assertTrue(text, "开放" !in text)
            assertTrue(text, "时间" in text)
        } finally {
            VoiceEngine.release()
        }
    }

    @Test
    fun theBlockInTheSearchTakesAWordWithinTheSentenceToo() {
        // not at the sentence start: its tokens there are blocked as at the start
        val blocked = VoiceHotwords.Words(hotwords = "", blocked = "早 上", blockedWords = listOf("早上"))
        val recognizer = (VoiceEngine.acquire() as VoiceEngine.Models.Xasr).recognizer
        try {
            val text = result(recognizer, VoiceEngine.stream(recognizer, blocked), wav("zh.wav")).text
            assertTrue(text, "早上" !in text)
            assertTrue(text, "时间" in text && "下午" in text)
        } finally {
            VoiceEngine.release()
        }
    }

    @Test
    fun theBeamsOtherHypothesesComeBackBestFirst() {
        val recognizer = (VoiceEngine.acquire() as VoiceEngine.Models.Xasr).recognizer
        try {
            val result = result(recognizer, VoiceEngine.stream(recognizer, VoiceHotwords.Words.NONE), wav("zh.wav"))
            assertTrue(result.nbest.toList().toString(), result.nbest.size > 1)
            assertEquals(result.text, result.nbest[0])
            assertEquals(result.nbest.size, result.nbestScores.size)
            assertTrue(result.nbestScores.toList().toString(), result.nbestScores.toList().zipWithNext().all { (a, b) -> a >= b })
        } finally {
            VoiceEngine.release()
        }
    }

    @Test
    fun theLanguageModelPicksAmongWhatWasHeardAlike() {
        val samples = wav("zh.wav")
        val recognizer = (VoiceEngine.acquire() as VoiceEngine.Models.Xasr).recognizer
        try {
            val heard = result(recognizer, VoiceEngine.stream(recognizer, VoiceHotwords.Words.NONE), samples).nbest.map(::bare)
            var asked = emptyList<String>()
            // what it was asked of last, the worst heard, is the one it finds likely
            val sure = object : VoiceChoice.Language {
                override suspend fun boundaries(texts: List<String>) = emptyMap<String, IntArray>()
                override suspend fun logProbs(texts: List<String>): FloatArray {
                    asked = texts
                    return FloatArray(texts.size) { if (it == texts.lastIndex) 0f else -1000f }
                }
            }
            val text = typed(WavModels(recognizer, VoiceHotwords.Words.NONE, samples, endpoints = false), sure)
            assertTrue("$asked of $heard", asked.size > 1 && heard.containsAll(asked))
            assertTrue("$text of $asked", bare(text).startsWith(asked.last()))
        } finally {
            VoiceEngine.release()
        }
    }

    // what is asked of the language model: no spaces, no punctuation
    private fun bare(text: String) = text.filter(Char::isLetterOrDigit)

    private fun topScore(words: VoiceHotwords.Words): Float {
        val recognizer = (VoiceEngine.acquire() as VoiceEngine.Models.Xasr).recognizer
        try {
            return result(recognizer, VoiceEngine.stream(recognizer, words), wav("zh.wav")).nbestScores[0]
        } finally {
            VoiceEngine.release()
        }
    }

    /** The recording through the app's executor and the Rust run, segment by segment as it streams: what is typed. */
    private fun hear(hotwords: VoiceHotwords.Words, split: (String) -> IntArray = { IntArray(0) }): String {
        val recognizer = (VoiceEngine.acquire() as VoiceEngine.Models.Xasr).recognizer
        try {
            return typed(WavModels(recognizer, hotwords, wav("zh.wav"), endpoints = true), language(split))
        } finally {
            VoiceEngine.release()
        }
    }

    private fun typed(models: WavModels, language: VoiceChoice.Language): String {
        val config = RsRunConfig(
            asItGoes = false, composes = true, endMark = RsEndMark.AUTO, field = null,
            polishHinted = listOf(RsPolishFailure.LOAD), enhanced = false, sensitivity = RsSensitivity.NORMAL, marksAsSpaces = false,
        )
        val run = RustVoiceRun(config, VoiceRunLanguage(language), jni = RustEngineSetup.jni)
        val typed = StringBuilder()
        val done = CountDownLatch(1)
        val out = object : VoiceListener.Out {
            override fun apply(op: RsVoiceOp) {
                when (op) {
                    is RsVoiceOp.Commit -> typed.append(op.text)
                    is RsVoiceOp.Stop -> done.countDown()
                    else -> Unit
                }
            }

            override fun interrupted() = Unit
        }
        try {
            val listener = VoiceListener(run, models, out, timed = false)
            listener.start(SystemClock.uptimeMillis())
            listener.push(RsVoiceEvent.UserStop(models.now))
            // the tail after the lift: silence read until the run stops the microphone, the session's ticks meanwhile
            val until = System.nanoTime() + TimeUnit.SECONDS.toNanos(TALK_S)
            while (!done.await(TICK_MS, TimeUnit.MILLISECONDS) && System.nanoTime() < until) {
                models.silence(listener)
                listener.push(RsVoiceEvent.Tick(models.now))
            }
            assertTrue("the talk ended", done.count == 0L)
        } finally {
            run.close()
        }
        return typed.toString()
    }

    /**
     * The recording for the microphone, the pack's base recognizer for the models. [endpoints] off: decoded whole at
     * the lift, one segment, as [result] does.
     */
    private class WavModels(
        private val recognizer: OnlineRecognizer,
        private val words: VoiceHotwords.Words,
        private val samples: FloatArray,
        private val endpoints: Boolean,
    ) : VoiceModels {
        override val enhanced = false
        private val decoding = XasrDecoding(recognizer, VoiceEngine.stream(recognizer, words))
        var now = SystemClock.uptimeMillis()
            private set

        override fun load(sink: VoiceSink) = sink.loaded(
            RsLoaded(
                RsVoiceEngine.BASE, polish = null, funMarksStrip = false, units = false, writing = emptyList(),
                homophones = null, blocked = words.blockedWords, held = words.held.toList(),
                calibration = RsCalibration(0.0, 0.0, 0.0, 0),
            ),
        )

        override fun startMicrophone(sink: VoiceSink) {
            var i = 0
            while (i < samples.size) {
                val end = minOf(i + BLOCK, samples.size)
                now += (end - i) * MS_PER_S / VoiceEngine.SAMPLE_RATE
                sink.pcm(samples.copyOfRange(i, end), now)
                i = end
            }
        }

        @Volatile
        private var micStopped = false

        /** A block of the room's silence while the microphone is still on. */
        fun silence(sink: VoiceSink) {
            if (micStopped) return
            now += BLOCK * MS_PER_S / VoiceEngine.SAMPLE_RATE
            sink.pcm(FloatArray(BLOCK), now)
        }

        override fun closeMicrophone() = stopMicrophone()

        override fun stopMicrophone() {
            micStopped = true
        }
        override fun vad(asks: List<RsVadAsk>) = asks.map { RsVadAnswer(speech = true, odds = null) }

        override fun feed(samples: FloatArray): List<RsVoiceEvent> {
            if (endpoints) return decoding.feed(samples)
            decoding.stream.acceptWaveform(samples, VoiceEngine.SAMPLE_RATE)
            return emptyList()
        }

        override fun finish(padding: Int): List<RsVoiceEvent> {
            if (endpoints) return decoding.finish(padding)
            val stream = decoding.stream
            stream.acceptWaveform(FloatArray(padding), VoiceEngine.SAMPLE_RATE)
            stream.inputFinished()
            while (recognizer.isReady(stream)) recognizer.decode(stream)
            val r = recognizer.getResult(stream)
            return listOf(RsVoiceEvent.Final(RsSegment(r.text, r.timestamps.firstOrNull()), RsHeard(r.nbest.toList(), r.nbestScores.toList(), r.text)))
        }

        override fun tag(text: IntArray): RsLabels? = null
        override fun decodeFun(call: RsFunCall, sink: VoiceSink) = error("no enhanced voice here")
        override fun abortFun() = Unit
        override fun close(calibration: RsCalibration?) = decoding.stream.release()
    }

    /** Decoded whole as the listener's last segment: tail padded, input finished. */
    private fun result(recognizer: OnlineRecognizer, stream: OnlineStream, samples: FloatArray): OnlineRecognizerResult {
        try {
            stream.acceptWaveform(samples, VoiceEngine.SAMPLE_RATE)
            // `TAIL_PADDING` of youmo-voice's run.rs
            stream.acceptWaveform(FloatArray(38_720), VoiceEngine.SAMPLE_RATE)
            stream.inputFinished()
            while (recognizer.isReady(stream)) recognizer.decode(stream)
            return recognizer.getResult(stream)
        } finally {
            stream.release()
        }
    }

    private fun wav(name: String): FloatArray {
        val bytes = test.assets.open(name).use { it.readBytes() }
        val pcm = ByteBuffer.wrap(bytes, WAV_HEADER, bytes.size - WAV_HEADER).order(ByteOrder.LITTLE_ENDIAN).asShortBuffer()
        return FloatArray(pcm.remaining()) { pcm.get(it) / 32768f }
    }

    companion object {
        private const val WAV_HEADER = 44
        // another graph is off by VoiceHotwords.SCORE a token
        private const val SAME_SCORE = 1e-3f
        private const val BLOCK = 1600
        private const val MS_PER_S = 1000L
        private const val TALK_S = 60L
        private const val TICK_MS = 50L
    }

    private fun language(split: (String) -> IntArray) = object : VoiceChoice.Language {
        override suspend fun boundaries(texts: List<String>) = texts.associateWith(split)
        override suspend fun logProbs(texts: List<String>) = null
    }
}
