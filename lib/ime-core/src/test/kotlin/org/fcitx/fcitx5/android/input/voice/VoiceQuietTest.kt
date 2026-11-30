/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import org.fcitx.fcitx5.android.Uat
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.math.sqrt

class VoiceQuietTest {

    // the level is all VoiceQuiet reads of it
    private fun window(power: Double, n: Int = 512) = FloatArray(n) { sqrt(power).toFloat() }

    private fun db(d: Double) = Math.pow(10.0, d / 10)

    private fun VoiceQuiet.feed(power: Double, times: Int, voiced: Boolean = false) = repeat(times) { window(window(power), speech = voiced) }

    // contract: resources/voice/quiet-golden.tsv is written by quiet_golden.py; a change to either side without the other fails here
    @Test
    @Uat("VO-77")
    fun goldenCases() {
        val lines = javaClass.getResourceAsStream("/voice/quiet-golden.tsv")!!.bufferedReader().readLines()
        val got = lines.associate { line ->
            val f = line.split('\t')
            val quiet = VoiceQuiet()
            for (w in f.drop(5)) {
                val (p, v) = w.split(':')
                quiet.window(window(p.toDouble()), speech = v == "1")
            }
            val keeps = quiet.keeps(f[1], f[2].toLong(), f[3].toLong())
            assertEquals(f[0], f[4] == "1", keeps)
            f[0].substringBefore('#') to keeps
        }
        // the room's 「I'm sorry.」 goes, a fan's 30 dB down too (silero v4 called it speech), a loud noise's 「我觉得」,
        // FSD50K's sneeze, a car's rumble alone. FSD50K's throat cleared, 「咳咳咳咳咳咳，」, is typed: over this room, at this window
        // phase (1 of 8), v6.3 holds 9 of its windows over 0.35 (none at 0.4), a cost of the fewer noises it types over the eval's 362.
        for (room in listOf("white-66", "pink-60", "fan", "noise-26", "sneeze-fsd", "car-only")) assertFalse(room, got.getValue(room))
        // speech of every kind stays: soft Chinese, soft English over the room, a lone word at a normal level, and
        // soft Chinese in a room no window of which is voiced (zouba-q44-room: kept for being soft), a crisp 「好」「是」
        // (voiced at 0.16 s, not at 0.25), a sentence in a car's rumble 25 dB over it (silero heard none of it unfiltered)
        val speeches = listOf(
            "loud-english", "ok", "no", "yes", "hi", "soft-english-over-room", "q44-in-room", "zouba-q44-room", "soft-chinese",
            "hao-crisp", "shi-crisp", "car-speech",
        )
        for (speech in speeches) {
            assertTrue(speech, got.getValue(speech))
        }
    }

    @Test
    fun noDetectorKeepsEverything() {
        // silero failed to load: the rule lets all through rather than lose speech
        val quiet = VoiceQuiet()
        repeat(90) { quiet.window(window(db(-66.0)), speech = null) }
        assertTrue(quiet.keeps("I'm sorry.", 0, 90L * 512))
        assertTrue(quiet.keeps("哈哈", 0, 90L * 512))
        // failed mid-talk: a segment with a window read blind is kept, one before it judged as ever
        val failed = VoiceQuiet()
        failed.feed(db(-45.0), 40)
        repeat(40) { failed.window(window(db(-45.0)), speech = null) }
        assertFalse(failed.keeps("哈哈", 0, 40L * 512))
        assertTrue(failed.keeps("哈哈", 30L * 512, 50L * 512))
    }

    @Test
    fun nothingIsTypedWhereALoudStretchHasNoVoicedWindow() {
        // the recognizer's 「哈哈」「现在」 in a noise: Chinese or long, the room's all the same
        val quiet = VoiceQuiet()
        quiet.feed(db(-45.0), 90)
        assertFalse(quiet.keeps("你好", 0, 90L * 512))
        assertFalse(quiet.keeps("I think this is a whole sentence", 0, 90L * 512))
        assertFalse(quiet.keeps("I'm sorry.", 0, 90L * 512))
        // nothing read in the span: nothing heard
        assertFalse(quiet.keeps("你好", 90L * 512, 100L * 512))
        assertFalse(VoiceQuiet().keeps("你好", 0, 512))
    }

    @Test
    fun aChineseCharacterOrALongerTextNeedsAVoicedWindowOnly() {
        // speech in a loud room: one voiced window types it, the level unread
        val quiet = VoiceQuiet()
        quiet.feed(db(-45.0), 40)
        quiet.feed(db(-45.0), 1, voiced = true)
        quiet.feed(db(-45.0), 49)
        assertTrue(quiet.keeps("你好", 0, 90L * 512))
        assertTrue(quiet.keeps("I think this is a whole sentence", 0, 90L * 512))
        // the voiced window in the span, not beside it
        assertTrue(quiet.keeps("你好", 40L * 512, 41L * 512))
        assertFalse(quiet.keeps("你好", 0, 40L * 512))
        assertFalse(quiet.keeps("你好", 41L * 512, 90L * 512))
        // as soft as the room, voiced: a short Latin phrase is still the room's
        val soft = VoiceQuiet()
        soft.feed(db(-66.0), 40)
        soft.feed(db(-66.0), 1, voiced = true)
        soft.feed(db(-66.0), 49)
        assertTrue(soft.keeps("你好", 0, 90L * 512))
        assertFalse(soft.keeps("I'm sorry.", 0, 90L * 512))
    }

    @Test
    fun softTextSileroHearsNothingInIsTypedButAShortLatinPhrase() {
        // speech 5 dB over a quiet room (VO-32's): silero calls none of it speech
        val quiet = VoiceQuiet()
        quiet.feed(db(-62.0), 40)
        quiet.feed(db(-57.0), 20)
        quiet.feed(db(-62.0), 20)
        assertTrue(quiet.keeps("我们走吧。", 0, 80L * 512))
        assertTrue(quiet.keeps("I think this is a whole sentence", 0, 80L * 512))
        assertFalse(quiet.keeps("I'm sorry.", 0, 80L * 512))
        // just under LOUD's -50 typed, at it not
        val edge = VoiceQuiet()
        edge.feed(db(-50.5), 10)
        assertTrue(edge.keeps("你好", 0, 10L * 512))
        val loud = VoiceQuiet()
        loud.feed(db(-49.5), 10)
        assertFalse(loud.keeps("你好", 0, 10L * 512))
        // fewer than 3 windows with sound: nothing to tell it by
        val short = VoiceQuiet()
        short.feed(db(-60.0), 5)
        assertFalse(short.keeps("你好", 3L * 512, 5L * 512))
    }

    @Test
    fun aShortLatinPhraseNeedsTheRoomLoudAndVoiced() {
        val quiet = VoiceQuiet()
        quiet.feed(db(-66.0), 40)
        quiet.feed(db(-55.0), 20, voiced = true)
        quiet.feed(db(-66.0), 40)
        quiet.feed(db(-55.0), 20)
        // voiced and 11 dB over the floor
        assertTrue(quiet.keeps("OK", 40L * 512, 60L * 512))
        // as loud, the VAD hearing none: a fan's hum, not speech
        assertFalse(quiet.keeps("OK", 100L * 512, 120L * 512))
        // voiced, not loud: the room's own stretch
        val soft = VoiceQuiet()
        soft.feed(db(-66.0), 60, voiced = true)
        assertFalse(soft.keeps("OK", 0, 60L * 512))
    }

    @Test
    fun loudSpeechIsLoudWhateverTheFloor() {
        val quiet = VoiceQuiet()
        quiet.feed(db(-45.0), 30, voiced = true)
        assertTrue(quiet.keeps("Yeah.", 0, 30L * 512))
        // loud with no voiced window: dropped; a fan or traffic is loud too
        val unvoiced = VoiceQuiet()
        unvoiced.feed(db(-45.0), 30)
        assertFalse(unvoiced.keeps("Yeah.", 0, 30L * 512))
    }

    @Test
    fun zeroesAndBrokenSamplesAreNoSound() {
        val quiet = VoiceQuiet()
        quiet.feed(0.0, 50)
        quiet.window(FloatArray(512) { Float.NaN })
        quiet.window(FloatArray(512) { Float.POSITIVE_INFINITY })
        quiet.window(FloatArray(0))
        // an emulator's silent microphone: the recognizer's 「H」 goes
        assertFalse(quiet.keeps("H", 0, 52L * 512))
        // garbage the VAD calls speech, past the first windows the level skips: still no sound
        val broken = VoiceQuiet()
        broken.feed(db(-66.0), 5)
        broken.window(FloatArray(512) { Float.NaN }, speech = true)
        broken.window(FloatArray(512) { Float.POSITIVE_INFINITY }, speech = true)
        assertFalse(broken.keeps("H", 5L * 512, 7L * 512))
    }

    @Test
    fun digitalSilenceIsNoFloor() {
        // the UAT clip microphone between clips: a ±1 sample in 128, -111 dBFS a window
        val sparse = FloatArray(512) { if (it % 128 == 0) 1f / 32768 else 0f }
        val quiet = VoiceQuiet()
        repeat(200) { quiet.window(sparse) }
        quiet.feed(db(-60.0), 40, voiced = true)
        // the room at -60 alone is the floor: its own 「I'm sorry.」 is not 50 dB over anything
        assertFalse(quiet.keeps("I'm sorry.", 200L * 512, 240L * 512))
        // as all-zero windows would be
        val zeroes = VoiceQuiet()
        repeat(200) { zeroes.window(FloatArray(512)) }
        zeroes.feed(db(-60.0), 40, voiced = true)
        assertFalse(zeroes.keeps("I'm sorry.", 200L * 512, 240L * 512))
    }

    @Test
    fun theSegmentIsTheWindowsItSpans() {
        val quiet = VoiceQuiet()
        quiet.feed(db(-66.0), 10)
        quiet.feed(db(-40.0), 5, voiced = true)
        quiet.feed(db(-66.0), 10)
        assertFalse(quiet.keeps("OK", 0, 10L * 512))
        // a sample into the third loud window takes it in: three loud ones are the level
        assertFalse(quiet.keeps("OK", 0, 12L * 512))
        assertTrue(quiet.keeps("OK", 0, 12L * 512 + 1))
        assertFalse(quiet.keeps("OK", 15L * 512, 25L * 512))
        // past what was read: what there is
        assertTrue(quiet.keeps("OK", 0, 1_000_000))
        // windows of any size
        val odd = VoiceQuiet()
        repeat(40) { odd.window(window(db(-40.0), 300), speech = true) }
        assertTrue(odd.keeps("OK", 0, 40L * 300))
        // many windows: the record grows
        val long = VoiceQuiet()
        long.feed(db(-40.0), 20, voiced = true)
        long.feed(db(-66.0), 1000)
        // the loud voiced start is still read as it was, past the record's growing
        assertTrue(long.keeps("OK", 0, 20L * 512))
        assertFalse(long.keeps("OK", 20L * 512, 1020L * 512))
    }

    @Test
    fun theSummaryCountsEachSegmentsLastJudgementAndNoText() {
        val quiet = VoiceQuiet()
        // 10 soft windows of room, 20 loud and voiced, 20 loud and not voiced (a noise), 20 soft and not voiced
        quiet.feed(db(-66.0), 10)
        quiet.feed(db(-40.0), 20, voiced = true)
        quiet.feed(db(-40.0), 20)
        quiet.feed(db(-58.0), 20)
        val voiced = 10L * 512 to 30L * 512
        // live text judged as it grows, then closed: one segment, its close's reason
        assertTrue(quiet.keeps("我", voiced.first, 12L * 512))
        assertTrue(quiet.keeps("我们走吧", voiced.first, voiced.second))
        // a loud noise's text, judged unvoiced, then its live text read again as the room's phrase: the last stands
        assertFalse(quiet.keeps("牛奶", 30L * 512, 50L * 512))
        assertFalse(quiet.keeps("I'm sorry.", 30L * 512, 50L * 512 + 1))
        assertTrue(quiet.keeps("走吧", 50L * 512, 70L * 512))
        // what showed nothing is no segment, nor one whose close cleaned to nothing
        quiet.keeps("", 0, 512)
        assertTrue(quiet.keeps("嗯", 60L * 512, 65L * 512))
        quiet.keeps("", 60L * 512, 70L * 512)
        val line = quiet.summary()
        assertEquals("windows=70 sound=67 speechWindows=20 floor=-66 loud3=-40.0 segments=3 voiced=1 soft=1 blind=0 unvoiced=0 latin=1 no_level=0", line)
    }

    @Test
    fun latinShortIsWhatTheRoomIsWrittenAs() {
        assertTrue(VoiceQuiet.latinShort("I'm sorry."))
        assertTrue(VoiceQuiet.latinShort("H"))
        assertTrue(VoiceQuiet.latinShort("Look friends."))
        assertFalse(VoiceQuiet.latinShort("I'm sorry.嗯。"))
        assertFalse(VoiceQuiet.latinShort("abcdefghijklm"))
        assertFalse(VoiceQuiet.latinShort("。"))
        assertFalse(VoiceQuiet.latinShort(""))
        // Extension B: a Han character all the same
        assertFalse(VoiceQuiet.latinShort("𠀀"))
    }
}
