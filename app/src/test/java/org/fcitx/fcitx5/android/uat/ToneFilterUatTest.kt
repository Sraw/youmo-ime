/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.view.View
import android.view.ViewGroup
import androidx.core.view.children
import androidx.core.view.drawToBitmap
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.CandidateWord
import org.fcitx.fcitx5.android.core.EngineState
import org.fcitx.fcitx5.android.core.FormattedText
import org.fcitx.fcitx5.android.core.InputMethodEntry
import org.fcitx.fcitx5.android.core.UNICODE
import org.fcitx.fcitx5.android.data.layout.CustomKeyboards
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.theme.TestThemes
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.ShownKey
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboard
import org.fcitx.fcitx5.android.input.keyboard.KeyDrawing
import org.fcitx.fcitx5.android.input.keyboard.canvas.BuiltInLayouts
import org.fcitx.fcitx5.android.input.keyboard.forgetTheTestsLayouts
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.File

/** 筛选方式 tones: a line drawn on the keys while pinyin is typed is the engine's tone key. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class ToneFilterUatTest {

    @get:Rule
    val prefs = PrefsRule()

    @get:Rule
    val folder = TemporaryFolder()

    private val kind = AppPrefs.getInstance().internal.expandedFilterKind
    private var open: KeyboardHarness? = null
    private val h get() = open!!

    @After
    fun close() {
        open?.close()
        EngineState.reset()
    }

    private fun start(im: InputMethodEntry = KeyboardHarness.PINYIN, typed: String = "zhong") {
        prefs.set(AppPrefs.getInstance().keyboard.keyDrawing, KeyDrawing.StrokeFilter)
        open = KeyboardHarness(TestThemes.PixelLight, im).start()
        h.api.inputPanelCached = HostEvent.InputPanel(FormattedText(arrayOf(typed), intArrayOf(0), typed.length), FormattedText.Empty, FormattedText.Empty)
        h.emit(h.api.inputPanelCached)
        h.api.calls.clear()
    }

    private fun draw(v: ShownKey, across: Float, down: Float) {
        val b = h.box(v)
        h.drag(v, b.exactCenterX() + across * b.width(), b.exactCenterY() + down * b.height(), steps = 12)
    }

    private fun sent(keys: List<String>) = h.api.calls.filter { it.startsWith("sendKey") && "up=false" in it }.map { call -> keys.firstOrNull { it in call } }

    private fun sym(key: Int) = "sym=${UNICODE + key},"

    // the same lines read as ˉˊˋ, straight down none; strokes again once flipped back
    @Test
    @Uat("KB-450")
    fun withTonesChosenALineDrawnIsATone() {
        prefs.set(kind, AppPrefs.FILTER_TONE)
        start()
        draw(h.key("w"), across = 3f, down = 0f)
        draw(h.key("x"), across = 2f, down = -1.5f)
        draw(h.key("e"), across = 1.5f, down = 1.8f)
        draw(h.key("t"), across = 0f, down = 2f)
        h.advance(200)
        val tones = listOf(1, 2, 4).map { sym(Keyboard.FILTER_TONES.first + it - 1) }
        assertEquals(tones, sent(tones))
        // each from its other end
        h.api.calls.clear()
        draw(h.key("p"), across = -3f, down = 0f)
        draw(h.key("i"), across = -1.5f, down = 1.8f)
        draw(h.key("m"), across = -1.5f, down = -1.8f)
        h.advance(200)
        assertEquals(tones, sent(tones))
        prefs.set(kind, AppPrefs.FILTER_STROKE)
        h.api.calls.clear()
        draw(h.key("t"), across = 0f, down = 2f)
        h.advance(200)
        val shu = sym(Keyboard.strokeKey('s'))
        assertEquals(listOf(shu), sent(listOf(shu)))
    }

    // a layout's own row of 一丨丿丶乛 and the tones: what the bar's keys send (with nothing typed the engine drops them)
    @Test
    @Uat("ST-737")
    fun aLayoutsFilterKeysAreTheEnginesKeys() {
        val dir = File(folder.root, "layouts").apply { mkdirs() }
        val dirWas = CustomKeyboards.dir
        CustomKeyboards.dir = { dir }
        try {
            val names = "hspnz".map { "stroke_$it" } + (1..4).map { "tone_$it" }
            val keys = names.joinToString("") { "<key id=\"$it\" kind=\"function\" label=\"$it\" width=\"11\" send=\"shortcut:$it\"/>" }
            val text = BuiltInLayouts(RuntimeEnvironment.getApplication()).text("nine")!!
                .replaceFirst("id=\"nine\"", "id=\"my-nine\" based-on=\"nine\"").replaceFirst("<row", "<row>$keys</row><row")
            File(dir, "my-nine.xml").writeText(text)
            CustomKeyboards.forget("my-nine")
            val k = AppPrefs.getInstance().keyboard
            prefs.set(k.pinyinKeyboard, k.pinyinKeyboard.getValue())
            prefs.set(k.pinyinKeyboardLayout, "")
            k.setImKeyboard(InputMethodCatalog.PINYIN, ImKeyboard.CUSTOM, "my-nine")
            val engine = "hspnz".map { sym(Keyboard.strokeKey(it)) } + (0..3).map { sym(Keyboard.FILTER_TONES.first + it) }
            for (drawing in listOf(KeyDrawing.Off, KeyDrawing.StrokeFilter)) {
                start(typed = "hao")
                prefs.set(k.keyDrawing, drawing)
                names.forEach { h.tap(h.key(it)) }
                h.advance(200)
                assertEquals(engine, sent(engine))
                close()
            }
        } finally {
            forgetTheTestsLayouts(dirWas)
        }
    }

    @Test
    @Uat("TBL-141")
    fun aTableDrawsStrokesAndTones() {
        val heng = sym(Keyboard.strokeKey('h'))
        val rising = sym(Keyboard.FILTER_TONES.first + 1)
        for (im in listOf(InputMethodCatalog.WUBI, InputMethodCatalog.CANGJIE)) {
            prefs.set(kind, AppPrefs.FILTER_STROKE)
            start(InputMethodEntry(im, im, "", im, "zh_CN"), "wq")
            draw(h.key("w"), across = 3f, down = 0f)
            h.advance(200)
            assertEquals(im, listOf(heng), sent(listOf(heng)))
            prefs.set(kind, AppPrefs.FILTER_TONE)
            h.api.calls.clear()
            draw(h.key("x"), across = 2f, down = -1.5f)
            h.advance(200)
            assertEquals(im, listOf(rising), sent(listOf(rising)))
            close()
        }
        // 笔画's own keys are strokes: a line over them is no filter
        start(InputMethodEntry(InputMethodCatalog.STROKE, "笔画", "", "笔画", "zh_CN"), "丿")
        draw(h.keys().first { it.description == h.service.getString(R.string.a11y_key_stroke_h) }, across = 1.5f, down = 1f)
        h.advance(200)
        val filters = listOf(heng, rising) + listOf(0, 2, 3).map { sym(Keyboard.FILTER_TONES.first + it) } + "spnz".map { sym(Keyboard.strokeKey(it)) }
        assertTrue(h.api.calls.toString(), sent(filters).none { it != null })
    }

    // the trail's colour shows the mode; a screen reader hears it from the bar, whose words stand where strokes have them
    @Test
    @Uat("KB-450")
    fun theBarSaysTonesToAScreenReaderAndShowsNothingOfThem() {
        prefs.set(kind, AppPrefs.FILTER_STROKE)
        start()
        val words = listOf("中", "种", "重").map { CandidateWord("", it, "") }
        h.api.candidates = words.toTypedArray()
        h.emit(HostEvent.Candidates(words.size, h.api.candidates.toList()))
        EngineState.filterState.value = EngineState.FilterState(typing = true)
        h.advance(300)
        val said = h.service.getString(R.string.filter_tones_said)
        fun reader() = views(h.bar).filter { it.isShown && it.contentDescription == said }
        val strokes = h.texts(h.bar) to picture()
        assertEquals(0, reader().size)
        prefs.set(kind, AppPrefs.FILTER_TONE)
        h.advance(300)
        assertEquals(1, reader().size)
        assertTrue(reader().single().run { width > 0 && isImportantForAccessibility })
        assertEquals(strokes.first, h.texts(h.bar))
        assertTrue("the bar drawn as with strokes", strokes.second.sameAs(picture()))
        // nothing typed: nothing said
        EngineState.filterState.value = EngineState.FilterState()
        h.advance(300)
        assertEquals(0, reader().size)
    }

    private fun picture() = h.bar.drawToBitmap()

    private fun views(v: View): List<View> = listOf(v) + ((v as? ViewGroup)?.children?.flatMap { views(it) }?.toList() ?: emptyList())
}
