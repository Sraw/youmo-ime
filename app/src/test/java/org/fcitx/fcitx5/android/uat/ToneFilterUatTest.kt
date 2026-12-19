/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.FormattedText
import org.fcitx.fcitx5.android.core.UNICODE
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.theme.TestThemes
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.ShownKey
import org.fcitx.fcitx5.android.input.keyboard.KeyDrawing
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** 筛选方式 tones: a line drawn on the keys while pinyin is typed is the engine's tone key. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class ToneFilterUatTest {

    @get:Rule
    val prefs = PrefsRule()

    private val kind = AppPrefs.getInstance().internal.expandedFilterKind
    private var open: KeyboardHarness? = null
    private val h get() = open!!

    @After
    fun close() {
        open?.close()
    }

    private fun start() {
        prefs.set(AppPrefs.getInstance().keyboard.keyDrawing, KeyDrawing.StrokeFilter)
        open = KeyboardHarness(TestThemes.PixelLight, KeyboardHarness.PINYIN).start()
        h.api.inputPanelCached = HostEvent.InputPanel(FormattedText(arrayOf("zhong"), intArrayOf(0), 5), FormattedText.Empty, FormattedText.Empty)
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
        prefs.set(kind, AppPrefs.FILTER_STROKE)
        h.api.calls.clear()
        draw(h.key("t"), across = 0f, down = 2f)
        h.advance(200)
        val shu = sym(Keyboard.strokeKey('s'))
        assertEquals(listOf(shu), sent(listOf(shu)))
    }
}
