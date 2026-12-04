/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import java.util.Locale

/** contract: uat/scripts/12-voice.py's fun_talk parses the `voice talk:` line with its own pattern, read from the script here. */
class VoiceTalkLineTest {

    private val before = Locale.getDefault()

    @After
    fun tearDown() = Locale.setDefault(before)

    // fun_talk's pattern, as the script has it: a change there or here that parts them fails this test
    private val pairs: Regex by lazy {
        val script = File("../../uat/scripts/12-voice.py").readText()
        val talk = script.substringAfter("def fun_talk(").substringBefore("\ndef ")
        Regex(checkNotNull(Regex("""re\.findall\(r"(.+?)", line\)""").find(talk)) { "fun_talk's pattern" }.groupValues[1])
    }

    // as the script: dict() of the matches, a later name over an earlier one
    private fun read(line: String) = pairs.findAll(line).associate { it.groupValues[1] to it.groupValues[2] }

    private fun quiet() = VoiceQuiet().summary()

    @Test
    fun theEnhancedLineGivesTheScriptItsNumbers() {
        // a decimal comma's locale: the numbers still parse
        Locale.setDefault(Locale.GERMANY)
        val cpu = "hwcaps=asimddp,fphp variant=libggml-cpu-armv8.2_2.so features=DOTPROD=1,FP16_VA=1,REPACK=1"
        val line = VoiceTalkLine.of(
            "closed", VoiceTalkLine.enhanced(oddsSpeech = 7, blocks = 2, wholes = 1, partEnds = 0, cpu = cpu),
            VoiceTalkLine.capture(12.25, 3.0, 40), quiet(), typed = true,
        )
        assertTrue(line, line.startsWith("voice talk: "))
        val v = read(line)
        assertEquals("closed", v["end"])
        assertEquals("fun", v["engine"])
        assertEquals("7", v["oddsSpeech"])
        assertEquals("2", v["blocks"])
        assertEquals("12.3", v["envPeak"])
        assertEquals("3.0", v["peakGainDb"])
        assertEquals("1", v["typed"])
        // the names the script reads, once each: a later one would stand for it
        for (name in listOf("end", "engine", "oddsSpeech", "blocks")) assertEquals(name, 1, pairs.findAll(line).count { it.groupValues[1] == name })
        assertTrue(v["cpu"], v["cpu"]!!.startsWith("[hwcaps="))
    }

    @Test
    fun theBasicLineGivesTheScriptItsSegments() {
        val v = read(VoiceTalkLine.of("done", VoiceTalkLine.base(kept = 3, dropped = 1), VoiceTalkLine.capture(null, 0.0, 0), quiet(), typed = false))
        assertEquals(listOf("done", "base", "3", "1", "null", "0"), listOf(v["end"], v["engine"], v["kept"], v["dropped"], v["envPeak"], v["typed"]))
        // the enhanced line's names stay off it: the script's blocks read means the enhanced pack
        assertEquals(null, v["blocks"])
    }

    // a talk that failed before its recognizing: -1s, still numbers to int()
    @Test
    fun aFailedTalksLineStillReads() {
        val v = read(VoiceTalkLine.of("failed", VoiceTalkLine.enhanced(-1, -1, -1, -1, null), VoiceTalkLine.capture(null, 0.0, 0), quiet(), false))
        assertEquals(listOf("failed", "-1", "-1", "[null"), listOf(v["end"], v["oddsSpeech"], v["blocks"], v["cpu"]))
    }
}
