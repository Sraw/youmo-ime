/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import android.content.Context
import android.view.View
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityManager
import android.widget.FrameLayout
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.core.InputMethodEntry
import org.fcitx.fcitx5.android.data.theme.TestThemes
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.engine.rs.RustCodeRowHeight
import org.fcitx.fcitx5.android.engine.rs.RustLettersLayout
import org.fcitx.fcitx5.android.ui.main.settings.PlaceholderStrings
import org.fcitx.fcitx5.android.ui.main.settings.placeholder
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

/** Going back from 九键, the 26 keys were told 九键 first, so TalkBack read the input method being left as well as the next. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class KeyboardWindowTest {

    private class Frame(context: Context) : FrameLayout(context) {
        val announced = ArrayList<String>()

        override fun requestSendAccessibilityEvent(child: View, event: AccessibilityEvent): Boolean {
            if (event.eventType == AccessibilityEvent.TYPE_ANNOUNCEMENT) announced += event.text.joinToString()
            return true
        }
    }

    private val context = PlaceholderStrings(RuntimeEnvironment.getApplication())
    private val frame = Frame(context)
    private val spaceKeys = SpaceKeyInputMethod()

    @Before
    fun talkBackOn() {
        shadowOf(context.getSystemService(AccessibilityManager::class.java)).setEnabled(true)
    }

    // as KeyboardWindow's onImeUpdate and showLayout: the layout shown taken out, the next attached
    private fun show(keyboard: BaseKeyboard, inputMethod: String) {
        spaceKeys.current = InputMethodEntry(inputMethod, inputMethod, "", "", "zh")
        frame.removeAllViews()
        spaceKeys.attach(keyboard) { frame.addView(keyboard) }
    }

    @Test
    fun goingBackToALayoutAnnouncesOnlyTheInputMethodGoneTo() {
        val letters = TextKeyboard(context, TestThemes.PixelDark)
        show(letters, InputMethodCatalog.PINYIN)
        assertEquals("the window appearing, which TalkBack says itself", emptyList<String>(), frame.announced)
        show(T9Keyboard(context, TestThemes.PixelDark, shuangpin = true, semicolon = true), InputMethodCatalog.SHUANGPIN)
        show(letters, InputMethodCatalog.PINYIN)
        assertEquals(listOf(placeholder(R.string.im_shuangpin), placeholder(R.string.im_pinyin)), frame.announced)
    }

    @Test
    fun aChangeUnderTheNumbersIsAnnouncedOnTheLetters() {
        val letters = TextKeyboard(context, TestThemes.PixelDark)
        val numbers = NumberKeyboard(context, TestThemes.PixelDark)
        show(letters, InputMethodCatalog.PINYIN)
        show(numbers, InputMethodCatalog.PINYIN)
        spaceKeys.current = InputMethodEntry(InputMethodCatalog.SHUANGPIN, InputMethodCatalog.SHUANGPIN, "", "", "zh")
        spaceKeys.show(numbers)
        show(letters, InputMethodCatalog.SHUANGPIN)
        assertEquals(listOf(placeholder(R.string.im_shuangpin)), frame.announced)
    }

    @Test
    @Uat("TBL-462")
    fun eachInputMethodShowsTheKeyboardChosenForIt() {
        val sp = ShuangpinScheme.ZIRANMA
        fun py(k: ImKeyboard) = lettersOf(InputMethodCatalog.PINYIN, ImKeyboards.Chosen(pinyin = k), sp)
        fun shp(k: ImKeyboard, scheme: ShuangpinScheme = sp) = lettersOf(InputMethodCatalog.SHUANGPIN, ImKeyboards.Chosen(shuangpin = k), scheme)
        fun en(k: ImKeyboard) = lettersOf(InputMethodCatalog.ENGLISH, ImKeyboards.Chosen(english = k), sp)
        assertEquals(TextKeyboard.Name, py(ImKeyboard.FULL))
        assertEquals(GroupedKeyboard.NamePinyin18, py(ImKeyboard.KEYS18))
        assertEquals(GroupedKeyboard.Name14, py(ImKeyboard.KEYS14))
        assertEquals(T9Keyboard.Name, py(ImKeyboard.NINE_KEYS))
        assertEquals(TextKeyboard.Name, shp(ImKeyboard.FULL))
        // 自然码 types no `;`: L alone; 微软's ing is L;
        assertEquals(GroupedKeyboard.Name18Plain, shp(ImKeyboard.KEYS18))
        assertEquals(GroupedKeyboard.Name18Plain, shp(ImKeyboard.KEYS18, ShuangpinScheme.XIAOHE))
        assertEquals(GroupedKeyboard.Name18, shp(ImKeyboard.KEYS18, ShuangpinScheme.MICROSOFT))
        assertEquals(GroupedKeyboard.NameShuangpin14, shp(ImKeyboard.KEYS14))
        assertEquals(T9Keyboard.ShuangpinPlainName, shp(ImKeyboard.NINE_KEYS))
        assertEquals(T9Keyboard.ShuangpinName, shp(ImKeyboard.NINE_KEYS, ShuangpinScheme.MICROSOFT))
        // 微软 has no 14 keys (`;` is ing): the 18 keys, the nearest
        assertEquals(GroupedKeyboard.Name18, shp(ImKeyboard.KEYS14, ShuangpinScheme.MICROSOFT))
        assertEquals(TextKeyboard.Name, en(ImKeyboard.FULL))
        assertEquals(T9Keyboard.EnglishName, en(ImKeyboard.NINE_KEYS))
        val all = ImKeyboards.Chosen(ImKeyboard.NINE_KEYS, ImKeyboard.KEYS18, ImKeyboard.NINE_KEYS)
        assertEquals(TextKeyboard.Name, lettersOf(InputMethodCatalog.WUBI, all, sp))
        val tables = all.copy(tables = mapOf(InputMethodCatalog.WUBI to ImKeyboard.KEYS18, InputMethodCatalog.CANGJIE to ImKeyboard.KEYS14, InputMethodCatalog.ERBI to ImKeyboard.NINE_KEYS))
        assertEquals(
            listOf(GroupedKeyboard.NameTable18, GroupedKeyboard.NameTable14, T9Keyboard.TableName, TextKeyboard.Name),
            listOf(InputMethodCatalog.WUBI, InputMethodCatalog.CANGJIE, InputMethodCatalog.ERBI, InputMethodCatalog.ZIRANMA).map { lettersOf(it, tables, sp) },
        )
        assertEquals(TextKeyboard.Name, lettersOf(InputMethodCatalog.ENGLISH, ImKeyboards.Chosen(pinyin = ImKeyboard.NINE_KEYS), sp))
    }

    @Test
    fun onlyTheNineKeysColumnsOwnTheSyllables() {
        assertEquals(true, T9Keyboard(context, TestThemes.PixelDark, shuangpin = true, semicolon = true).ownsSyllables)
        assertEquals(true, T9Keyboard(context, TestThemes.PixelDark, semicolon = false).ownsSyllables)
        assertEquals(false, T9Keyboard(context, TestThemes.PixelDark, english = true, semicolon = false).ownsSyllables)
        assertEquals(false, GroupedKeyboard(context, TestThemes.PixelDark, NineKeyLetters.G18).ownsSyllables)
        assertEquals(false, TextKeyboard(context, TestThemes.PixelDark).ownsSyllables)
    }

    @Test
    fun theCodeRowsSyllablesHideWhereTheKeyboardOffersThemOrItsLayoutShowsNone() {
        assertTrue(syllablesOwned(true, RustCodeRowHeight.showsStrip(ImKeyboards.Layout.PINYIN_NINE)))
        assertTrue(syllablesOwned(false, RustCodeRowHeight.showsStrip(ImKeyboards.Layout.TEXT)))
        for (layout in listOf(ImKeyboards.Layout.PINYIN14, ImKeyboards.Layout.PINYIN18, ImKeyboards.Layout.SHUANGPIN17, ImKeyboards.Layout.SHUANGPIN_NINE)) {
            assertFalse("$layout", syllablesOwned(false, RustCodeRowHeight.showsStrip(layout)))
        }
    }

    // kept in step with lettersOf
    @Test
    fun theTallCodeRowGoesWithTheGroupedLetters() {
        val grouped = setOf(GroupedKeyboard.Name14, GroupedKeyboard.NamePinyin18, GroupedKeyboard.Name18, GroupedKeyboard.Name18Plain, GroupedKeyboard.NameShuangpin14, T9Keyboard.ShuangpinName, T9Keyboard.ShuangpinPlainName, ZhuyinKeyboard.NameNine, TextKeyboard.NameLuan17, GroupedKeyboard.NameTable18, GroupedKeyboard.NameTable14)
        for (layout in ImKeyboards.Layout.entries) {
            assertEquals("$layout", nameOf(layout) in grouped, RustCodeRowHeight.showsStrip(layout))
        }
    }

    // quick input is typed in letters: the zhuyin keyboards give way to the full keyboard while it lasts
    @Test
    @Uat("QU-342")
    fun quickInputShowsTheFullKeyboardInPlaceOfOnesWithoutLetters() {
        for (k in listOf(ZhuyinKeyboard.NameNine, ZhuyinKeyboard.NameFull)) {
            assertEquals(k, TextKeyboard.Name, KeyboardWindow.quickInputStandIn(k))
        }
        for (k in listOf(TextKeyboard.Name, T9Keyboard.Name, GroupedKeyboard.Name14, GroupedKeyboard.Name18, NumberKeyboard.Name)) {
            assertEquals(k, null, KeyboardWindow.quickInputStandIn(k))
        }
    }

    // unless the letters changed meanwhile (a backstop: onImeUpdate shows another input method's at once)
    @Test
    fun quickInputEndedShowsTheKeyboardStoodInForOrTheNewLetters() {
        fun row(why: String, stoodInFor: String, lettersThen: String, letters: String, expected: String) =
            why to { assertEquals(expected, KeyboardWindow.afterQuickInput(stoodInFor, lettersThen, letters)) }
        assertRows(
            row("大千 stood in for, the letters the same: 大千", ZhuyinKeyboard.NameFull, ZhuyinKeyboard.NameFull, ZhuyinKeyboard.NameFull, ZhuyinKeyboard.NameFull),
            row("大千's letters gone to the nine keys meanwhile: the nine keys", ZhuyinKeyboard.NameFull, ZhuyinKeyboard.NameFull, T9Keyboard.Name, T9Keyboard.Name),
            row("注音九键's letters gone to 大千 meanwhile: 大千, not 大千 under the nine keys", ZhuyinKeyboard.NameNine, ZhuyinKeyboard.NameNine, ZhuyinKeyboard.NameFull, ZhuyinKeyboard.NameFull),
        )
    }

    // another input method chosen during quick input: its letters as it would, shown
    @Test
    fun theKeyboardStoodInForGivesWayAsItWouldShown() {
        fun outOfQuickInput(was: String, lettersThen: String, letters: String): Boolean {
            val l = RustLettersLayout(setOf(TextKeyboard.Name, T9Keyboard.Name, ZhuyinKeyboard.NameFull), TextKeyboard.Name, "symbol")
            l.inputMethodChanged(lettersThen, l.letters)
            return l.inputMethodChanged(letters, was) != null
        }
        fun row(why: String, was: String, then: String, now: String) =
            why to { assertEquals("$was $then $now", outOfQuickInput(was, then, now), KeyboardWindow.givesWay(was, then, now)) }
        assertRows(
            row("大千, English chosen: English's letters", ZhuyinKeyboard.NameFull, ZhuyinKeyboard.NameFull, TextKeyboard.Name),
            row("the same input method again: nothing changes", ZhuyinKeyboard.NameFull, ZhuyinKeyboard.NameFull, ZhuyinKeyboard.NameFull),
            row("注音九键 over the nine keys' letters then, English chosen: it stays", ZhuyinKeyboard.NameNine, T9Keyboard.Name, TextKeyboard.Name),
        )
    }
}
