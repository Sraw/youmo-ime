/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.EngineState
import org.fcitx.fcitx5.android.core.InputMethodEntry
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboards
import org.fcitx.fcitx5.android.input.keyboard.StartInputMethod
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** A cold start: the keyboard made before the host reports an input method, its placeholder ((不可用)) cached meanwhile. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class StartInputMethodUatTest {

    private val schemeWas = EngineState.shuangpinScheme
    private var harness: KeyboardHarness? = null

    private val placeholder = InputMethodEntry(RuntimeEnvironment.getApplication().getString(R.string._not_available_))

    private fun entry(im: String, name: String) = InputMethodEntry(im, name, "", name.take(1), "zh_CN")

    private val shuangpin = entry(InputMethodCatalog.SHUANGPIN, "双拼")
    private val wubi = entry(InputMethodCatalog.WUBI, "五笔")

    @Before
    fun fresh() {
        StartInputMethod.open(RuntimeEnvironment.getApplication())
        StartInputMethod.forget()
    }

    @After
    fun close() {
        harness?.close()
        EngineState.shuangpinScheme = schemeWas
        StartInputMethod.forget()
    }

    // the host's settings not read yet either: its scheme is the default's till then
    private fun coldStart(kept: InputMethodEntry, scheme: ShuangpinScheme, keyboards: ImKeyboards.Chosen = ImKeyboards.Chosen()): KeyboardHarness {
        StartInputMethod.write(StartInputMethod.Kept(kept, scheme))
        EngineState.shuangpinScheme = ShuangpinScheme.XIAOHE
        return KeyboardHarness(im = placeholder, keyboards = keyboards).also { harness = it }.start()
    }

    // the host up: its settings read, then its first input method told
    private fun reported(h: KeyboardHarness, im: InputMethodEntry, scheme: ShuangpinScheme = ShuangpinScheme.XIAOHE) {
        EngineState.shuangpinScheme = scheme
        h.api.enabledIme = arrayOf(im, KeyboardHarness.PINYIN)
        h.api.inputMethodEntryCached = im
        h.emit(HostEvent.InputMethodChanged(im))
    }

    private fun labels(h: KeyboardHarness) = h.keys().map { it.label }

    private fun notPlaceholder(h: KeyboardHarness) {
        val texts = h.texts()
        assertFalse(texts.toString(), placeholder.name in texts)
    }

    @Test
    @Uat("LC-44")
    fun luan17IsDrawnFromTheFirstFrame() {
        val h = coldStart(shuangpin, ShuangpinScheme.LUAN17)
        val before = labels(h)
        assertTrue(before.toString(), "HP" in before && "Sh" in before && "q" !in before)
        notPlaceholder(h)
        // the cached events replayed (a view remade) still say the placeholder: the stand-in stays
        h.emit(HostEvent.InputMethodChanged(placeholder))
        assertEquals(before, labels(h))
        reported(h, shuangpin, ShuangpinScheme.LUAN17)
        assertEquals(before, labels(h))
    }

    @Test
    @Uat("LC-45")
    fun theNineKeysAreDrawnFromTheFirstFrame() {
        val h = coldStart(KeyboardHarness.PINYIN, ShuangpinScheme.XIAOHE, KeyboardHarness.NINE_KEYS)
        val before = labels(h)
        assertTrue(before.toString(), "ABC" in before.map { it.uppercase() } && "q" !in before)
        notPlaceholder(h)
        reported(h, KeyboardHarness.PINYIN)
        assertEquals(before, labels(h))
    }

    @Test
    @Uat("LC-46")
    fun aTablesKeysAreDrawnFromTheFirstFrame() {
        val h = coldStart(wubi, ShuangpinScheme.XIAOHE)
        notPlaceholder(h)
        val before = labels(h)
        reported(h, wubi)
        assertEquals(before, labels(h))
    }

    @Test
    fun anotherReportedIsShownAndKeptForTheNextStart() {
        val h = coldStart(shuangpin, ShuangpinScheme.LUAN17)
        reported(h, KeyboardHarness.PINYIN)
        assertTrue(labels(h).toString(), "q" in labels(h))
        assertFalse(labels(h).toString(), "HP" in labels(h))
        assertEquals(StartInputMethod.Kept(KeyboardHarness.PINYIN, ShuangpinScheme.XIAOHE), StartInputMethod.read())
    }

    @Test
    fun noneKeptIsThePlaceholderAsBefore() {
        val h = KeyboardHarness(im = placeholder).also { harness = it }.start()
        assertTrue(h.texts().toString(), placeholder.name in h.texts())
    }
}
