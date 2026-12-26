/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import android.app.Activity
import android.os.Looper
import android.view.ViewGroup
import android.widget.ScrollView
import android.widget.TextView
import androidx.core.view.isVisible
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.EngineState
import org.fcitx.fcitx5.android.core.KeyStates
import org.fcitx.fcitx5.android.core.KeySym
import org.fcitx.fcitx5.android.core.UNICODE
import org.fcitx.fcitx5.android.data.theme.TestThemes
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.pinyin.nineSpCode
import org.fcitx.fcitx5.android.engine.rs.RustLetterBoard
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.fcitx.fcitx5.android.input.scene.KeyRef
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

/** 九键双拼: digit keys send [NineKeyLetters.NINE_SP]'s codes, 1 the separator `'` while typing; no 中/英, no 连按. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class T9ShuangpinKeyboardTest {

    private val context = RuntimeEnvironment.getApplication()
    private val keys = KeyActionListener.Source.Keyboard

    private fun code(c: Char) = KeyAction.SymAction(KeySym(UNICODE + c.code), KeyStates.Virtual)

    @Test
    fun theDigitKeysShowTheStandardLetters() {
        fun keys(semicolon: Boolean) = T9Keyboard(context, TestThemes.PixelDark, shuangpin = true, semicolon = semicolon).laidOut().shownKeys()
        val digits = keys(true).filter { it.alt != null }
        assertEquals(listOf(":;~^", "ABC", "DEF", "GHI", "JKL", "MNO", "PQRS", "TUV", "WXYZ"), digits.map { it.label })
        assertEquals("1", digits.first().alt)
        assertEquals("1", keys(false).first { it.alt != null }.alt)
    }

    // a digit's tap goes with the digits around as their NINE_SP codes; 1 none
    @Test
    @Uat("SP-50", "PY-152")
    fun aDigitKeysTapGoesWithWhereItFellAndTheKeysAroundItByTheirCodes() {
        val sent = RustLetterBoard(ImKeyboards.Layout.SHUANGPIN_NINE).press("9", across = 0.5f, down = 0.05f, now = RustLetterBoard.Now(composing = true))
        assertEquals(KeyAction.SymAction(KeySym(UNICODE + Keyboard.shuangpinTap(nineSpCode('9'), 0.5f)), KeyStates.Virtual), sent?.action())
        val keyboard = T9Keyboard(context, TestThemes.PixelDark, shuangpin = true, semicolon = true).laidOut()
        assertEquals(('2'..'9').map { nineSpCode(it) to KeyRef(it.toString()) }.toSet(), keyboard.typingKeys().map { it.char to it.key }.toSet())
        assertEquals(('2'..'9').toList(), T9Keyboard(context, TestThemes.PixelDark, semicolon = false).laidOut().typingKeys().map { it.char }.sorted())
    }

    @Test
    fun oneIsTheSeparatorWhileTypingMicrosoftsTheSemicolonsCode() {
        for ((semicolon, expected) in listOf(false to KeyAction.HostKeyAction("'"), true to code(NineKeyLetters.NINE_SP_SEMICOLON))) {
            val sent = ArrayList<KeyAction>()
            val keyboard = T9Keyboard(context, TestThemes.PixelDark, shuangpin = true, semicolon = semicolon).apply {
                keyActionListener = KeyActionListener { action, _ -> sent += action }
            }.laidOut()
            fun tap(digit: String) = keyboard.shownKeys().first { it.id == digit }.click()
            tap("1")
            assertEquals(true, (sent.single() as KeyAction.CommitAction).punctuation)
            tap("5")
            tap("1")
            assertEquals(listOf(code(nineSpCode('5')), expected), sent.drop(1))
        }
    }

    @Test
    fun noLanguageKeyAndTheColumnOffersShuangpinsSyllablesNotNineKeys() {
        val keyboard = T9Keyboard(context, TestThemes.PixelDark, shuangpin = true, semicolon = true)
        assertTrue(keyboard.laidOut().shownKeyWithId(R.id.button_space) != null)
        assertEquals(true, keyboard.ownsSyllables)
        val items = (0 until keyboard.childCount).map { keyboard.getChildAt(it) }.filterIsInstance<ScrollView>().single().getChildAt(0) as ViewGroup
        fun column() = (0 until items.childCount).map { items.getChildAt(it) as TextView }.filter { it.isVisible }.map { it.text.toString() }
        val activity = Robolectric.buildActivity(Activity::class.java).setup().get()
        activity.setContentView(keyboard)
        val looper = shadowOf(Looper.getMainLooper())
        try {
            EngineState.syllablesState.value = EngineState.SyllableState(InputMethodCatalog.SHUANGPIN, composing = true, syllables = listOf("ni", "mi"), id = 1)
            looper.idle()
            assertEquals(listOf("ni", "mi"), column())
            // 双拼's keys shown: TalkBack reads the pinyin
            EngineState.syllablesState.value = EngineState.SyllableState(InputMethodCatalog.SHUANGPIN, composing = true, syllables = listOf("ua", "u"), id = 3, said = listOf("sha", "sh"))
            looper.idle()
            assertEquals(listOf("ua", "u"), column())
            assertEquals(listOf("sha", "sh"), (0..1).map { (items.getChildAt(it) as TextView).contentDescription?.toString() })
            EngineState.syllablesState.value = EngineState.SyllableState(InputMethodCatalog.PINYIN, composing = true, syllables = listOf("bu", "nu"), id = 2)
            looper.idle()
            assertEquals(T9Side.labels(T9State()), column())
        } finally {
            EngineState.syllablesState.value = EngineState.SyllableState()
        }
    }
}
