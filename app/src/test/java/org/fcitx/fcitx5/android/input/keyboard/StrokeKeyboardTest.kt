/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.EngineState
import org.fcitx.fcitx5.android.core.FcitxKeyMapping
import org.fcitx.fcitx5.android.core.FormattedText
import org.fcitx.fcitx5.android.core.InputMethodEntry
import org.fcitx.fcitx5.android.core.KeyState
import org.fcitx.fcitx5.android.core.KeyStates
import org.fcitx.fcitx5.android.core.KeySym
import org.fcitx.fcitx5.android.core.UNICODE
import org.fcitx.fcitx5.android.data.theme.TestThemes
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.fcitx.fcitx5.android.engine.stroke.StrokeKeys
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.ShownKey
import org.fcitx.fcitx5.android.input.popup.PopupFocus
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
        assertEquals(KeyAction.SymAction(KeySym(UNICODE + Keyboard.STROKE_ZERO), KeyStates.Virtual), StrokeKeyboard.placeholder("stroke-zero"))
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
        for (l in listOf("一", "丨", "丿", "丶", "乛", "*", "、", "重输", "，", "。", "？", "0", "符", "123")) assertTrue("$l in $idle", l in idle)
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
        // written, waiting: the next tap puts it in and types the key as with nothing typed
        EngineState.syllablesState.value = EngineState.SyllableState(im = InputMethodCatalog.STROKE, composing = true, inking = true)
        h.idle()
        assertEquals(idle, h.texts())
        // another input method's composing is not 笔画's
        EngineState.syllablesState.value = EngineState.SyllableState(im = InputMethodCatalog.PINYIN, composing = true)
        h.idle()
        assertTrue(h.texts().toString(), "*" in h.texts())
    }

    // 一 … 。 are 九键's 1–9 by their places: the digit in the corner, held and swiped up; a held letter goes in as it is (h is
    // never 横); typing, a digit held or swiped up is the keypad's, picking that candidate as on 九键
    @Test
    @Uat("TBL-68")
    fun theThreeByThreeHoldsAndSwipesAsTheNineKeysOfItsPlaces() = KeyboardHarness(TestThemes.PixelLight, stroke).use { h ->
        h.start()
        h.chinesePunctuation(stroke)
        h.relayout()
        val ids = listOf("h", "s", "p", "n", "z", "any", "split", "comma", "period")
        assertEquals((1..9).map { "$it" }, ids.map { h.keyNamed(it).alt })
        h.api.calls.clear()
        val n = h.keyNamed("n")
        h.heldTo(n, "h")
        assertEquals(h.api.calls.toString(), "h", h.field.text.toString())
        assertTrue(h.api.calls.toString(), h.api.calls.none { it.startsWith("sendKey") })
        EngineState.syllablesState.value = EngineState.SyllableState(im = InputMethodCatalog.STROKE, composing = true)
        h.idle()
        h.api.calls.clear()
        val p = h.keyNamed("p")
        h.touch(p, h.at(p), h.at(p, dy = -25f, ms = 30), h.at(p, dy = -50f, ms = 30))
        h.heldTo(h.keyNamed("split"), "7")
        val keypad = h.api.calls.filter { it.startsWith("sendKey") && "up=false" in it }.map { Regex("sym=(\\d+)").find(it)?.groupValues?.get(1)?.toInt() }
        assertEquals(listOf(FcitxKeyMapping.FcitxKey_KP_3, FcitxKeyMapping.FcitxKey_KP_7), keypad)
        assertEquals("h", h.field.text.toString())
    }

    // the right column's 0 goes to the engine as 笔画's own code, idle and typing alike: never a digit, which picks the
    // tenth candidate there, nor a commit that drops a word's later strokes (lib/ime-eval's TBL-63 types it on the data)
    @Test
    @Uat("TBL-63")
    fun zeroIsStrokesOwnCode() = KeyboardHarness(TestThemes.PixelLight, stroke).use { h ->
        h.start()
        fun zeroSent(): List<String?> {
            h.api.calls.clear()
            h.tap(h.keyNamed("0"))
            h.idle()
            assertTrue(h.api.calls.toString(), h.api.calls.none { it.startsWith("select") || it.startsWith("commit") })
            return h.api.calls.filter { it.startsWith("sendKey") && "up=false" in it }.map { Regex("sym=(\\d+)").find(it)?.groupValues?.get(1) }
        }
        val zero = (UNICODE + Keyboard.STROKE_ZERO).toString()
        assertEquals(listOf(zero), zeroSent())
        EngineState.syllablesState.value = EngineState.SyllableState(im = InputMethodCatalog.STROKE, composing = true)
        h.api.inputPanelCached = HostEvent.InputPanel(FormattedText(arrayOf("丨乛一'一"), intArrayOf(0), 1), FormattedText.Empty, FormattedText.Empty)
        h.emit(h.api.inputPanelCached)
        h.idle()
        assertEquals(listOf(zero), zeroSent())
    }

    // while strokes are typed a held * or ' is the engine's key, 通配 and 分词, as on a hardware keyboard; idle they are text
    @Test
    @Uat("TBL-68")
    fun aHeldStarOrQuoteWhileTypingIsSentAsPicked() = KeyboardHarness(TestThemes.PixelLight, stroke).use { h ->
        h.start()
        EngineState.syllablesState.value = EngineState.SyllableState(im = InputMethodCatalog.STROKE, composing = true)
        val preedit = FormattedText(arrayOf("丨"), intArrayOf(0), 1)
        h.api.inputPanelCached = HostEvent.InputPanel(preedit, FormattedText.Empty, FormattedText.Empty)
        h.emit(h.api.inputPanelCached)
        h.idle()
        h.api.calls.clear()
        h.heldTo(h.keyNamed("split"), "*")
        h.heldTo(h.keyNamed("period"), "'")
        val sent = h.api.calls.filter { it.startsWith("sendKey") && "up=false" in it }.map { Regex("key=([^,]*)").find(it)?.groupValues?.get(1) }
        assertEquals(listOf("*", "'"), sent)
        val states = h.api.calls.filter { it.startsWith("sendKey") && "up=false" in it }.map { Regex("states=(\\d+)").find(it)!!.groupValues[1].toInt() }
        assertTrue(states.toString(), states.all { it and KeyState.Picked.state.toInt() != 0 })
        assertEquals("", h.field.text.toString())
    }

    // the popup moves its focus by how far the finger goes from the cell it starts on, not by where it is
    private fun KeyboardHarness.heldTo(key: ShownKey, label: String) {
        val f = finger(key, at(key))
        advance(700)
        val cells = popupChoices()
        assertTrue(cells.toString(), listOf(label, key.alt).all { l -> cells.any { it.text == l } })
        fun centre(text: String?) = cells.last { it.text == text }.cell.let { it.exactCenterX() to it.exactCenterY() }
        val (from, to) = centre(key.alt) to centre(label)
        val step = PopupFocus.STEP / service.resources.displayMetrics.density
        f.move(at(key))
        val p = at(key, (to.first - from.first) * step, (to.second - from.second) * step)
        f.move(p)
        f.up(p)
    }

    @After
    fun noSyllables() {
        EngineState.syllablesState.value = EngineState.SyllableState()
    }
}
