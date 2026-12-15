/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.engine.rs.ffi.EngineException
import org.fcitx.fcitx5.android.engine.rs.ffi.RsCalibration
import org.fcitx.fcitx5.android.engine.rs.ffi.RsEndMark
import org.fcitx.fcitx5.android.engine.rs.ffi.RsHeard
import org.fcitx.fcitx5.android.engine.rs.ffi.RsLabels
import org.fcitx.fcitx5.android.engine.rs.ffi.RsLoaded
import org.fcitx.fcitx5.android.engine.rs.ffi.RsPolishTags
import org.fcitx.fcitx5.android.engine.rs.ffi.RsRunConfig
import org.fcitx.fcitx5.android.engine.rs.ffi.RsSegment
import org.fcitx.fcitx5.android.engine.rs.ffi.RsSensitivity
import org.fcitx.fcitx5.android.engine.rs.ffi.RsVadAnswer
import org.fcitx.fcitx5.android.engine.rs.ffi.RsVoiceEngine
import org.fcitx.fcitx5.android.engine.rs.ffi.RsVoiceEvent
import org.fcitx.fcitx5.android.engine.rs.ffi.RsVoiceOp
import org.fcitx.fcitx5.android.engine.rs.ffi.VoiceLanguage
import org.fcitx.fcitx5.android.engine.rs.ffi.use
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.math.sin

/** [RustVoiceRun]: a talk through the JNI door answers as JNA's, what it asks of the language reaches the app. */
class RustVoiceRunTest {

    private class Language : VoiceLanguage {
        val scored = mutableListOf<List<String>>()
        override fun boundaries(texts: List<String>): Map<String, List<Int>> = emptyMap()
        override fun logProbs(texts: List<String>): List<Float> {
            scored += texts
            return texts.map { if ("世界" in it) -1f else -20f }
        }
        override fun pick(text: String, before: String, blocked: List<String>): String? = null
        override fun stretches(texts: List<String>) = Unit
        override fun alike(text: String): List<String> = emptyList()
    }

    private val config = RsRunConfig(asItGoes = false, composes = true, endMark = RsEndMark.AUTO, field = null, polishHinted = emptyList(), enhanced = false, sensitivity = RsSensitivity.NORMAL, marksAsSpaces = false)

    private val loaded = RsLoaded(
        RsVoiceEngine.BASE, RsPolishTags(listOf("keep", "del"), listOf(""), listOf("none"), guard = true), funMarksStrip = false,
        units = false, writing = emptyList(), homophones = null, blocked = emptyList(), held = emptyList(),
        calibration = RsCalibration(0.0, 0.0, 0.0, 0),
    )

    private fun tone(loud: Boolean) = FloatArray(1600) { if (loud) 0.1f * sin(it * 0.3f) else 0f }

    // its size and its floats' bits: a door reading the bytes in another order or from another offset answers otherwise
    private fun FloatArray.said() = "$size/${contentHashCode()}"

    /** Runs ops as the app's executor would, the models made up; the ops in order with the samples they carry. */
    private fun talk(jni: Boolean, language: Language = Language()): List<String> {
        val log = mutableListOf<String>()
        RustVoiceRun(config, language, jni).use { run ->
            val queue = ArrayDeque<RsVoiceEvent>()
            fun push(e: RsVoiceEvent) {
                queue += e
                while (queue.isNotEmpty()) {
                    for (op in run.push(queue.removeFirst())) {
                        log += when (op) {
                            is RsVoiceOp.RunVad -> "RunVad ${op.asks.map { it.forSilero.said() }}"
                            is RsVoiceOp.FeedStream -> "FeedStream ${op.samples.said()}"
                            else -> op.toString()
                        }
                        when (op) {
                            is RsVoiceOp.RunVad -> queue += RsVoiceEvent.Vad(op.asks.map { RsVadAnswer(true, null) })
                            is RsVoiceOp.RunTagger -> queue += RsVoiceEvent.Tagged(RsLabels(op.text.map { 0 }, op.text.map { 0 }, op.text.map { 0 }))
                            is RsVoiceOp.FinishStream -> queue += RsVoiceEvent.Final(RsSegment("你好世介", 0.1f), RsHeard(listOf("你好世介", "你好世界"), listOf(0f, -0.5f), "你好世介"))
                            else -> Unit
                        }
                    }
                }
            }
            push(RsVoiceEvent.Loaded(loaded))
            var now = 0L
            repeat(20) {
                now += 100
                push(RsVoiceEvent.Pcm(tone(true), now, 0, 0))
            }
            push(RsVoiceEvent.Partial("你好"))
            push(RsVoiceEvent.UserStop(now))
            var tail = 0
            while (!run.over) {
                assertTrue("the talk ends within its tail: $log", ++tail <= TAIL_PUSHES)
                now += 100
                push(RsVoiceEvent.Pcm(tone(false), now, 0, 0))
            }
        }
        return log
    }

    @Test
    fun aTalkThroughTheJniDoorAnswersAsJnas() {
        val language = Language()
        val jni = talk(jni = true, language)
        assertEquals(talk(jni = false), jni)
        assertTrue(jni.toString(), "Show(text=你好)" in jni)
        assertTrue(jni.toString(), "Commit(text=你好世界)" in jni)
        assertTrue("the closed stretch's hypotheses scored by the language: ${language.scored}", language.scored.any { "你好世界" in it })
        assertEquals("Stop(message=null)", jni.last())
    }

    @Test
    fun aPanickedRunAnswersEveryPushAfterAsAPanic() {
        RustVoiceRun(config, Language(), jni = true).use { run ->
            // tags not as the tagger's are a bug of the app's: said, not taken
            val bad = loaded.copy(polish = RsPolishTags(listOf("del"), listOf(""), listOf("none"), guard = true))
            assertThrows(EngineException.Panic::class.java) { run.push(RsVoiceEvent.Loaded(bad)) }
            assertThrows(EngineException.Panic::class.java) { run.push(RsVoiceEvent.Tick(1)) }
        }
    }

    @Test
    fun theRecognizersCharactersTakeTheWordStartMarksToo() {
        val tokens = "<blk> 0\n▁的 1\n的 2\n▁貘 3\nab 4\n你 5\n"
        assertEquals(listOf("的", "貘", "你"), RustVoiceRun.recognizerChars(enhanced = false, tokens))
        // Fun-ASR writes any: every character of the two blocks
        assertEquals((0x4DBF - 0x3400 + 1) + (0x9FFF - 0x4E00 + 1), RustVoiceRun.recognizerChars(enhanced = true, "").size)
    }

    @Test
    fun samplesCrossAsLittleEndianFloats() {
        // as youmo-voice reads them (voice_door.rs, samples_cross_as_little_endian_floats); both doors share these
        assertEquals(listOf<Byte>(0, 0, 0x80.toByte(), 0x3f), samplesBytes(floatArrayOf(1f)).toList())
        val samples = floatArrayOf(1f, -0.5f, Float.MIN_VALUE)
        assertArrayEquals(samples, samplesOf(samplesBytes(samples)), 0f)
    }

    private companion object {
        // 30 s of silence, past every give-up the run has
        const val TAIL_PUSHES = 300
    }
}
