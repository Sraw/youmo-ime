/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.runtime

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.CHAIZI_DATA
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.SHUANGPIN
import org.fcitx.fcitx5.android.engine.phrase.Chaizi
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import org.fcitx.fcitx5.android.engine.platform.MemoryFiles
import org.fcitx.fcitx5.android.engine.session.Action
import org.fcitx.fcitx5.android.engine.stroke.Strokes
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** 双拼's 拆字 and 笔画查字 after a capital U, as [Engines] wires them. */
class EnginesShuangpinChaiziTest : EnginesFixture() {

    init {
        chaizi = Chaizi.format(mapOf("niuniuniu" to listOf("你"), "haohao" to listOf("好"), "pingdao" to listOf("渆"))).toByteArray()
    }

    private fun engines(settings: EngineSettings = EngineSettings()) = ready(SHUANGPIN, settings = settings)

    private fun keys(scheme: ShuangpinScheme, vararg syllables: String) = syllables.joinToString("") { checkNotNull(scheme.encode(Syllables.id(it))) }

    @Uat("SP-80")
    @Test
    fun aCapitalUReadsThePartsInTheSchemesKeysOrFullPinyin() {
        val engines = engines()
        assertEquals("你", engines.type(SHUANGPIN, "Unqnqnq").candidates.first())
        engines.onEvent(SHUANGPIN, EngineEvent.RESET, 0)
        // the fixture's words have hao, not niu: a syllable no word reads stays as typed
        assertEquals("U hao hao", engines.type(SHUANGPIN, "Uhkhk").preedit)
        engines.onEvent(SHUANGPIN, EngineEvent.RESET, 0)
        val spelt = engines.type(SHUANGPIN, "Uniuniuniu")
        assertEquals("你", spelt.candidates.first())
        // read so by full pinyin alone: shown as spelt, not as 双拼 cuts the keys
        assertEquals("U niu niu niu", spelt.preedit)
        // Enter still puts in the keys pressed
        assertEquals("Uniuniuniu", engines.onEvent(SHUANGPIN, EngineEvent.ENTER, 0).commit)
        val keysShown = engines(EngineSettings(shuangpinKeysShown = true))
        assertEquals("U hk hk", keysShown.type(SHUANGPIN, "Uhkhk").preedit)
        keysShown.onEvent(SHUANGPIN, EngineEvent.RESET, 0)
        assertEquals("U niu niu niu", keysShown.type(SHUANGPIN, "Uniuniuniu").preedit)
    }

    @Uat("SP-81")
    @Test
    fun aSpaceOrDigitRightAfterTheCapitalGoesInAfterIt() {
        val engines = engines()
        for (c in listOf(' ', '1', '2')) {
            assertEquals("U", engines.type(SHUANGPIN, "U").preedit)
            val after = engines.onEvent(SHUANGPIN, EngineEvent.CHAR, c.code)
            assertEquals("$c", "U", after.commit)
            assertFalse("$c", after.handled)
            assertEquals("$c", "", after.preedit)
            // the next U starts again
            assertEquals("ni", engines.type(SHUANGPIN, "ni").preedit)
            engines.onEvent(SHUANGPIN, EngineEvent.RESET, 0)
        }
    }

    @Test
    fun microsoftsSemicolonGoesOnInTheParts() {
        val engines = engines(EngineSettings(shuangpin = "MS"))
        val steps = "Up;dk".map { engines.onEvent(SHUANGPIN, EngineEvent.CHAR, it.code) }
        assertTrue(steps.toString(), steps.all { it.commit.isEmpty() && it.handled })
        assertEquals("渆", steps.last().candidates.first())
    }

    @Test
    fun aCharacterOfItsPartsIsNotLearnedAndOnceBlockedNotOffered() {
        Engines(::load, MemoryFiles(), warmUps = inPlace).use { e ->
            e.onEvent(SHUANGPIN, EngineEvent.RESET, 0)
            assertEquals("你", e.type(SHUANGPIN, "Unqnqnq").candidates.first())
            assertEquals("你", e.onEvent(SHUANGPIN, EngineEvent.PICK, 0).commit)
            assertTrue(e.userWords().toString(), e.userWords().none { it.text == "你" })
            assertEquals("你", e.type(SHUANGPIN, "Unqnqnq").candidates.first())
            e.onEvent(SHUANGPIN, EngineEvent.BLOCK, 0)
            e.onEvent(SHUANGPIN, EngineEvent.RESET, 0)
            assertFalse("你" in e.type(SHUANGPIN, "Unqnqnq").candidates)
        }
    }

    @Uat("SP-84")
    @Test
    fun everyFullKeyboardSchemeLuan17Too() {
        for ((name, scheme) in EngineSettings.SCHEMES) {
            val engines = engines(EngineSettings(shuangpin = name))
            val u = engines.onEvent(SHUANGPIN, EngineEvent.CHAR, 'U'.code)
            assertTrue(name, u.handled)
            assertEquals(name, "U", u.preedit)
            assertEquals(name, "好", engines.type(SHUANGPIN, keys(scheme, "hao", "hao")).candidates.first())
            engines.close()
        }
    }

    // 乱序17's D offers U (its key list): no 笔画查字 after it, its screen having no p
    @Uat("SP-89")
    @Test
    fun luan17sUReadsPartsButNoStrokes() {
        strokes = Strokes.read("...\n乙\tz\n".reader().buffered(), "stroke").build().toByteArray()
        assertEquals("乙", engines().type(SHUANGPIN, "Uz").candidates.first())
        val engines = engines(EngineSettings(shuangpin = "Luan17"))
        val s = engines.type(SHUANGPIN, "U" + keys(ShuangpinScheme.LUAN17, "niu", "niu", "niu"))
        assertEquals("你", s.candidates.first())
        engines.onEvent(SHUANGPIN, EngineEvent.RESET, 0)
        val z = engines.type(SHUANGPIN, "Uz")
        assertTrue(z.preedit, z.preedit.startsWith("U"))
        assertFalse(z.candidates.toString(), "乙" in z.candidates)
        engines.onEvent(SHUANGPIN, EngineEvent.RESET, 0)
        // U17: the digit or space goes in after it
        engines.type(SHUANGPIN, "U")
        val digit = engines.onEvent(SHUANGPIN, EngineEvent.CHAR, '1'.code)
        assertEquals("U", digit.commit)
        assertFalse(digit.handled)
        engines.type(SHUANGPIN, "U")
        val space = engines.onEvent(SHUANGPIN, EngineEvent.CHAR, ' '.code)
        assertEquals("U", space.commit)
        assertFalse(space.handled)
        engines.close()
    }

    @Uat("SP-81")
    @Test
    fun noPartsLeaveTheCapitalAndTheShuangpinAfterIt() {
        val engines = engines()
        // n is a stroke: the lookup hands the keys back at i
        val s = engines.type(SHUANGPIN, "Unihk")
        assertEquals("U ni hao", s.preedit)
        assertTrue(s.candidates.toString(), "U你好" in s.candidates)
        assertFalse(s.candidates.toString(), "你" in s.candidates.take(1))
    }

    @Uat("SP-82")
    @Test
    fun aCapitalUThenStrokesLooksUpByStrokes() {
        val engines = engines()
        val s = engines.type(SHUANGPIN, "Upsnpzsn")
        assertEquals("你", s.candidates.first())
        assertTrue(s.preedit, s.preedit.startsWith("U"))
        val picked = engines.onEvent(SHUANGPIN, EngineEvent.PICK, 0)
        assertEquals("你", picked.commit)
    }

    @Uat("SP-85")
    @Test
    fun capsLockOrTheSwitchOffLeaveTheCapitalToTheApp() {
        val engines = engines()
        val locked = engines.onEvent(SHUANGPIN, EngineEvent.CHAR, 'U'.code, payload = Action.Key('U', capsLock = true))
        assertFalse(locked.handled)
        assertEquals("", locked.preedit)
        // typing: U ends the input as any capital does, the first candidate in
        engines.type(SHUANGPIN, "ni")
        val mid = engines.onEvent(SHUANGPIN, EngineEvent.CHAR, 'U'.code)
        assertFalse(mid.handled)
        assertEquals("", mid.preedit)
        assertTrue(mid.commit, mid.commit.isNotEmpty())
        val off = engines(EngineSettings(chaizi = false))
        val s = off.onEvent(SHUANGPIN, EngineEvent.CHAR, 'U'.code)
        assertFalse(s.handled)
        assertEquals("", s.preedit)
    }

    @Test
    fun theDataIsWarmedForShuangpinWithTheSwitchOn() {
        engines().context(SHUANGPIN, "", started = true)
        assertTrue(loaded.toString(), CHAIZI_DATA in loaded)
        loaded.clear()
        engines(EngineSettings(chaizi = false)).context(SHUANGPIN, "", started = true)
        assertFalse(loaded.toString(), CHAIZI_DATA in loaded)
    }
}
