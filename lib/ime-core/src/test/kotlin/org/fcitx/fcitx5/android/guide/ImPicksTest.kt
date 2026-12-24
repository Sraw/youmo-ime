/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.guide

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.CANGJIE
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.ENGLISH
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.ERBI
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.PINYIN
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.SHUANGPIN
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.STROKE
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.WUBI
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.WUBI_PINYIN
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.ZIRANMA
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboard
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboards
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class ImPicksTest {

    private val fresh = ImPicks.Now(listOf(PINYIN, ENGLISH), ImKeyboard.FULL, EngineSettings.XIAOHE)

    @Test
    fun theRowsAndChoicesInTheirOrder() {
        assertEquals(listOf(PINYIN, SHUANGPIN, WUBI, CANGJIE, ZIRANMA, ERBI, WUBI_PINYIN, STROKE), ImPicks.LISTED)
        assertEquals(
            listOf(ImKeyboard.FULL, ImKeyboard.KEYS18, ImKeyboard.KEYS14, ImKeyboard.NINE_KEYS, ImKeyboard.ZHUYIN_NINE, ImKeyboard.ZHUYIN_FULL),
            ImPicks.keyboards(),
        )
    }

    @Test
    @Uat("GD-03")
    fun takenAsTheyAreNothingIsWritten() {
        val picks = ImPicks.of(fresh)
        assertEquals(listOf(PINYIN), picks.ims)
        assertNull(ImPicks.after(fresh, picks))
        val custom = ImPicks.Now(listOf(ENGLISH, WUBI, PINYIN), ImKeyboard.CUSTOM, EngineSettings.MS)
        assertEquals(listOf(WUBI, PINYIN), ImPicks.of(custom).ims)
        assertNull("English first stays first", ImPicks.after(custom, ImPicks.of(custom)))
        // ticked off and on again: the same ticks, the same order
        assertNull(ImPicks.after(custom, ImPicks.of(custom).toggle(PINYIN).toggle(PINYIN)))
        // re-ticked after: an order of the user's, English after the ticked
        assertEquals(listOf(PINYIN, WUBI, ENGLISH), ImPicks.after(custom, ImPicks.of(custom).toggle(WUBI).toggle(WUBI))?.enabled)
    }

    // read as 小鹤, the pages for 双拼 would be told of a scheme they do not type
    @Test
    fun aSchemeOfTheUsersOwnIsNotTakenForXiaohe() {
        val own = ImPicks.Now(listOf(SHUANGPIN), ImKeyboard.FULL, "own-0123abcd")
        assertEquals("own-0123abcd", own.uses(ImKeyboards.Chosen()).scheme.name)
        assertEquals("XIAOHE", own.copy(scheme = "Gone").uses(ImKeyboards.Chosen()).scheme.name)
    }

    @Test
    @Uat("GD-02")
    fun numberedInTheOrderTickedAndMovedUpWhenOneIsTakenOff() {
        val picks = ImPicks(emptyList(), ImKeyboard.FULL, EngineSettings.XIAOHE).toggle(SHUANGPIN).toggle(WUBI).toggle(STROKE)
        assertEquals(listOf(1, 2, 3), listOf(SHUANGPIN, WUBI, STROKE).map(picks::number))
        val less = picks.toggle(WUBI)
        assertEquals(listOf(1, null, 2), listOf(SHUANGPIN, WUBI, STROKE).map(less::number))
        assertEquals(listOf(SHUANGPIN, STROKE, ENGLISH), ImPicks.after(fresh, less)?.enabled)
    }

    @Test
    @Uat("GD-04")
    fun noneTickedChangesNothing() {
        val none = ImPicks.of(fresh).toggle(PINYIN).copy(keyboard = ImKeyboard.NINE_KEYS)
        assertEquals(emptyList<String>(), none.ims)
        assertNull(ImPicks.after(fresh, none))
    }

    @Test
    @Uat("GD-02")
    fun thoseThisPageDoesNotListStayInTheirOrderAfter() {
        val now = ImPicks.Now(listOf(ENGLISH, PINYIN, "keyboard-other", WUBI), ImKeyboard.FULL, EngineSettings.XIAOHE)
        val picks = ImPicks.of(now).toggle(SHUANGPIN)
        assertEquals(listOf(PINYIN, WUBI, SHUANGPIN), picks.ims)
        assertEquals(listOf(PINYIN, WUBI, SHUANGPIN, ENGLISH, "keyboard-other"), ImPicks.after(now, picks)?.enabled)
    }

    @Test
    fun oneEnabledAndLeftTickedStaysOneTakenOffGoes() {
        val now = ImPicks.Now(listOf(PINYIN, WUBI, ENGLISH), ImKeyboard.FULL, EngineSettings.XIAOHE)
        assertEquals(listOf(WUBI, ENGLISH), ImPicks.after(now, ImPicks.of(now).toggle(PINYIN))?.enabled)
        // GD-02: 双拼 and 首道 ticked, pinyin off, then 五笔
        val gd02 = ImPicks.of(fresh).toggle(SHUANGPIN).copy(scheme = EngineSettings.SHOUDAO).toggle(PINYIN).toggle(WUBI)
        assertEquals(ImPicks.Change(listOf(SHUANGPIN, WUBI, ENGLISH), null, EngineSettings.SHOUDAO), ImPicks.after(fresh, gd02))
    }

    @Test
    @Uat("GD-03")
    fun onlyTheSchemeOrOnlyTheKeyboardWhenOnlyItChanged() {
        assertEquals(ImPicks.Change(null, ImKeyboard.NINE_KEYS, null), ImPicks.after(fresh, ImPicks.of(fresh).copy(keyboard = ImKeyboard.NINE_KEYS)))
        val sp = ImPicks.Now(listOf(SHUANGPIN, ENGLISH), ImKeyboard.FULL, EngineSettings.XIAOHE)
        assertEquals(ImPicks.Change(null, null, EngineSettings.MS), ImPicks.after(sp, ImPicks.of(sp).copy(scheme = EngineSettings.MS)))
    }

    @Test
    fun aKeyboardOrSchemeOfOneNotTickedIsNotWritten() {
        // pinyin's keyboard changed, then pinyin taken off for 五笔
        val picks = ImPicks.of(fresh).copy(keyboard = ImKeyboard.NINE_KEYS, scheme = EngineSettings.MS).toggle(PINYIN).toggle(WUBI)
        assertEquals(ImPicks.Change(listOf(WUBI, ENGLISH), null, null), ImPicks.after(fresh, picks))
    }

    @Test
    fun theFeaturePagesAreForWhatIsTickedOrWithNoneForWhatIsKept() {
        val chosen = ImKeyboards.Chosen()
        val sp = ImPicks.of(fresh).toggle(PINYIN).toggle(SHUANGPIN).copy(scheme = EngineSettings.LUAN17)
        assertEquals(Uses(listOf(SHUANGPIN), chosen, ShuangpinScheme.LUAN17), sp.uses(fresh, chosen))
        val nine = ImPicks.of(fresh).copy(keyboard = ImKeyboard.NINE_KEYS)
        assertEquals(ImKeyboard.NINE_KEYS, nine.uses(fresh, chosen).chosen.pinyin)
        // none ticked: nothing is written, so the keyboard and the list kept
        val none = nine.toggle(PINYIN)
        assertEquals(Uses(listOf(PINYIN, ENGLISH), chosen, ShuangpinScheme.XIAOHE), none.uses(fresh, chosen))
        // a layout of the user's shown, not chosen anew
        val custom = chosen.copy(pinyin = ImKeyboard.CUSTOM)
        assertEquals(custom, ImPicks.of(fresh.copy(keyboard = ImKeyboard.CUSTOM)).uses(fresh, custom).chosen)
        assertEquals(ShuangpinScheme.XIAOHE, fresh.copy(scheme = "Gone").uses(chosen).scheme)
    }
}
