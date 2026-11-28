/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.EngineState
import org.fcitx.fcitx5.android.core.InputMethodEntry
import org.fcitx.fcitx5.android.core.KeyStates
import org.fcitx.fcitx5.android.core.KeySym
import org.fcitx.fcitx5.android.core.UNICODE
import org.fcitx.fcitx5.android.data.theme.TestThemes
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.fcitx.fcitx5.android.engine.stroke.StrokeKeys
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** The 笔画 keyboard; its screenshots record again with `-Proborazzi.test.record=true` when the look changes on purpose. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class StrokeKeyboardTest {

    private val stroke = InputMethodEntry(InputMethodCatalog.STROKE, "笔画", "", "笔", "zh_CN")

    @Test
    fun theLayoutsPlaceholdersAreTheStrokeInputCodes() {
        listOf("h", "s", "p", "n", "z", "any", "split", "clear").forEachIndexed { i, name ->
            val code = Keyboard.strokeInputKey(StrokeKeys.CHARS[i])
            assertEquals(KeyAction.SymAction(KeySym(UNICODE + code), KeyStates.Virtual), StrokeKeyboard.placeholder("stroke-$name"))
            assertTrue(name, code in Keyboard.STROKE_KEYS)
        }
        listOf("stroke-", "stroke-x", "h", "zhuyin", "stroke-H").forEach { assertEquals(it, null, StrokeKeyboard.placeholder(it)) }
    }

    @Test
    @Uat("TBL-63")
    fun idleAndTypingLight() = check(TestThemes.PixelLight, "stroke_light")

    @Test
    @Uat("TBL-63")
    fun idleAndTypingDark() = check(TestThemes.PixelDark, "stroke_dark")

    // idle the two keys type 、 and *; typing they are 分词 and 通配 (the face follows the engine's composing)
    private fun check(theme: Theme, name: String) = KeyboardHarness(theme, stroke).use { h ->
        h.start()
        h.chinesePunctuation(stroke)
        h.relayout()
        val idle = h.texts()
        for (l in listOf("一", "丨", "丿", "丶", "乛", "*", "、", "重输", "，", "。", "？", "符", "123")) assertTrue("$l in $idle", l in idle)
        assertTrue(idle.toString(), "通配" !in idle && "分词" !in idle)
        assertTrue("space names the input method: $idle", "Stroke" in idle)
        h.captureBoard("StrokeKeyboardTest/$name")
        // the screen reader names the strokes, and the two keys as what they type now
        fun said(vararg keys: Pair<String, Int>) = keys.forEach { (id, s) -> assertEquals(id, h.service.getString(s), h.keyNamed(id).description) }
        said(
            "h" to R.string.a11y_key_stroke_h, "s" to R.string.a11y_key_stroke_s, "p" to R.string.a11y_key_stroke_p,
            "n" to R.string.a11y_key_stroke_n, "z" to R.string.a11y_key_stroke_z, "any" to R.string.a11y_key_stroke_star,
            "split" to R.string.a11y_key_stroke_comma, "reset" to R.string.a11y_key_stroke_clear,
        )
        EngineState.syllablesState.value = EngineState.SyllableState(im = InputMethodCatalog.STROKE, composing = true)
        h.idle()
        val typing = h.texts()
        // 、 is in the side column too: the key's own count drops
        assertTrue(typing.toString(), "通配" in typing && "分词" in typing && "*" !in typing && typing.count { it == "、" } == idle.count { it == "、" } - 1)
        h.captureBoard("StrokeKeyboardTest/${name}_typing")
        said("any" to R.string.a11y_key_stroke_any, "split" to R.string.a11y_key_stroke_split)
        // another input method's composing is not 笔画's
        EngineState.syllablesState.value = EngineState.SyllableState(im = InputMethodCatalog.PINYIN, composing = true)
        h.idle()
        assertTrue(h.texts().toString(), "*" in h.texts())
    }

    @After
    fun noSyllables() {
        EngineState.syllablesState.value = EngineState.SyllableState()
    }
}
