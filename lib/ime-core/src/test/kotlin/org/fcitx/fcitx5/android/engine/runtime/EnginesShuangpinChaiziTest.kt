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
import org.fcitx.fcitx5.android.engine.session.Action
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** 双拼's 拆字 and 笔画查字 after a capital U, as [Engines] wires them. */
class EnginesShuangpinChaiziTest : EnginesFixture() {

    init {
        chaizi = Chaizi.format(mapOf("niuniuniu" to listOf("你"), "haohao" to listOf("好"))).toByteArray()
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
        engines.onEvent(SHUANGPIN, EngineEvent.RESET, 0)
        assertEquals("你", engines.type(SHUANGPIN, "Uniuniuniu").candidates.first())
        engines.onEvent(SHUANGPIN, EngineEvent.RESET, 0)
        val keysShown = engines(EngineSettings(shuangpinKeysShown = true))
        assertEquals("U hk hk", keysShown.type(SHUANGPIN, "Uhkhk").preedit)
    }

    @Uat("SP-84")
    @Test
    fun everyFullKeyboardSchemeButLuan17() {
        for ((name, scheme) in EngineSettings.SCHEMES) {
            val engines = engines(EngineSettings(shuangpin = name))
            val u = engines.onEvent(SHUANGPIN, EngineEvent.CHAR, 'U'.code)
            if (scheme == ShuangpinScheme.LUAN17) {
                // its keyboard has no ⇧: U is the app's, as before
                assertFalse(name, u.handled)
                assertEquals(name, "", u.preedit)
            } else {
                assertEquals(name, "好", engines.type(SHUANGPIN, keys(scheme, "hao", "hao")).candidates.first())
            }
            engines.close()
        }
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
        val off = engines(EngineSettings(shuangpinChaizi = false))
        val s = off.onEvent(SHUANGPIN, EngineEvent.CHAR, 'U'.code)
        assertFalse(s.handled)
        assertEquals("", s.preedit)
    }

    @Test
    fun theDataIsWarmedForShuangpinWithTheSwitchOn() {
        engines().context(SHUANGPIN, "", started = true)
        assertTrue(loaded.toString(), CHAIZI_DATA in loaded)
        loaded.clear()
        engines(EngineSettings(shuangpinChaizi = false)).context(SHUANGPIN, "", started = true)
        assertFalse(loaded.toString(), CHAIZI_DATA in loaded)
    }
}
