/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice.funasr

import org.fcitx.fcitx5.android.input.voice.VoiceQuiet
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Test
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

class FunTalkTest {

    private class Script(private val texts: ArrayDeque<String?>) : FunRecognizer {
        val wholes = ArrayList<Pair<FloatArray, List<String>>>()
        var aborts = 0
        var onWhole: () -> Unit = {}

        override fun tick(audio: FloatArray, from: Int, n: Int, final: Boolean): FunResult? = error("no ticks")
        override fun partEnd() = error("no parts")
        override fun whole(audio: FloatArray, from: Int, n: Int, draft: String?, banned: List<String>): FunResult? {
            wholes += audio.copyOfRange(from, from + n) to banned
            onWhole()
            return texts.removeFirst()?.let { FunResult(it, 100, false) }
        }

        override fun abort() {
            aborts++
        }
    }

    private class Heard : FunTalk.Out {
        val closed = ArrayList<String>()
        val timings = ArrayList<FunTiming>()
        override fun live(text: String) = error("not yet")
        override fun closed(text: String) {
            closed += text
        }

        override fun notice(n: FunNotice) = error("not yet")
        override fun timing(t: FunTiming) {
            timings += t
        }
    }

    private var now = 1000L
    private val out = Heard()

    private fun talk(script: Script, blocked: FunBlocked = FunBlocked { Fix.Clean(it) }, calibration: FunCalibration.State = FunCalibration.State.NONE) =
        FunTalk(script, { now }, FunConfig(sampleRate = 4), calibration, blocked, VoiceQuiet(), out)

    private fun script(vararg texts: String?) = Script(ArrayDeque(texts.toList()))

    @Test
    fun `the whole talk is recognized once at the release and typed`() {
        val s = script("今天天气不错")
        val t = talk(s)
        t.heard(floatArrayOf(1f, 2f, 3f), 0.9f)
        t.heard(floatArrayOf(4f, 5f, 6f), 0.1f)
        t.release()
        now += 300
        t.heard(floatArrayOf(7f), 0.9f)
        s.onWhole = { now += 200 }
        assertFalse(t.work())
        assertArrayEquals(floatArrayOf(1f, 2f, 3f, 4f, 5f, 6f), s.wholes.single().first, 0f)
        assertEquals(listOf("今天天气不错"), out.closed)
        val timing = out.timings.single()
        assertEquals(1, timing.wholes)
        assertEquals(500L, timing.releaseMs)
        assertSame(Tier.STREAM, timing.tier)
        // done: a second call does nothing
        assertFalse(t.work())
        assertEquals(1, s.wholes.size)
    }

    @Test
    fun `a blocked phrase is written another way, else recognized again without it, else not typed`() {
        val bad = "坏词"
        val blocked = FunBlocked { if (bad in it) Fix.Redecode(listOf(bad)) else Fix.Clean(it.replace("怀", "槐")) }
        val again = script("有个坏词", "有个怀此")
        talk(again, blocked).apply { heard(floatArrayOf(1f), 1f); release() }.work()
        assertEquals(listOf(emptyList(), listOf(bad)), again.wholes.map { it.second })
        assertEquals(listOf("有个槐此"), out.closed)
        out.closed.clear()
        val still = script("有个坏词", "还是坏词")
        talk(still, blocked).apply { heard(floatArrayOf(1f), 1f); release() }.work()
        assertEquals(emptyList<String>(), out.closed)
    }

    @Test
    fun `the room read as a short English phrase is not typed, nor nothing heard`() {
        talk(script("I'm sorry.")).apply { heard(floatArrayOf(0f), 0f); release() }.work()
        talk(script(null)).apply { release() }.work()
        assertEquals(emptyList<String>(), out.closed)
        assertEquals(listOf(1, 0), out.timings.map { it.wholes })
    }

    @Test
    fun `heat only lowers the tier`() {
        val t = talk(script("好"))
        t.heat(Tier.PART_BY_PART)
        t.heat(Tier.STREAM)
        t.release()
        t.work()
        assertSame(Tier.PART_BY_PART, out.timings.single().tier)
    }

    @Test
    fun `a cancel aborts the recognition and types nothing`() {
        val s = script("不要了")
        val t = talk(s)
        t.heard(floatArrayOf(1f), 1f)
        t.release()
        s.onWhole = { t.cancel() }
        assertFalse(t.work())
        assertEquals(1, s.aborts)
        assertEquals(emptyList<String>(), out.closed)
        assertEquals(emptyList<FunTiming>(), out.timings)
        t.heard(floatArrayOf(1f), 1f)
        assertFalse(t.work())
    }

    @Test
    fun `work waits on the recognizer thread till the release`() {
        val s = script("等一下")
        val t = talk(s)
        val started = CountDownLatch(1)
        var result: Boolean? = null
        val worker = Thread {
            started.countDown()
            result = t.work()
        }.apply { start() }
        started.await()
        t.heard(FloatArray(10) { it.toFloat() }, 1f)
        t.release()
        worker.join(TimeUnit.SECONDS.toMillis(5))
        assertEquals(false, result)
        assertEquals(10, s.wholes.single().first.size)
        assertEquals(listOf("等一下"), out.closed)
    }

    @Test
    fun `a cancel before the release ends the wait`() {
        val t = talk(script())
        var result: Boolean? = null
        val worker = Thread { result = t.work() }.apply { start() }
        t.cancel()
        worker.join(TimeUnit.SECONDS.toMillis(5))
        assertEquals(false, result)
        assertNull(out.timings.firstOrNull())
    }

    @Test
    fun `the calibration comes back for the app to keep`() {
        val known = FunCalibration.State(25.0, 33.0, 25.0, 4)
        assertEquals(known, talk(script(), calibration = known).calibrationAfter)
        assertEquals(0, FunCalibration.State.NONE.samples)
    }
}
