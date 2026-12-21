/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input

import android.view.View
import android.widget.TextView
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.core.EngineState
import org.fcitx.fcitx5.android.core.TinyEngine
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.data.EngineTestData
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.File
import java.io.FileNotFoundException
import java.nio.ByteBuffer
import org.fcitx.fcitx5.android.until as waitUntil

/** Through a real engine built here (EngineTestData): what the separator splits. ShiftSeparatorCanvasTest has the scenes. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class ShiftSeparatorTypedTest {

    @get:Rule
    val host = HostKeyboardRule("shift-separator") {
        EngineState.syllablesState.value = EngineState.SyllableState()
        EngineState.shuangpinScheme = schemeWas
    }
    private val h get() = host.h
    private val fcitx get() = host.fcitx

    private val pinyin = EngineTestData.bytes(EngineTestData.WORDS)

    private lateinit var engine: TinyEngine

    private fun side(home: File) = TinyEngine(home, { path ->
        if (path == InputMethodCatalog.PINYIN_DATA) ByteBuffer.wrap(pinyin) else throw FileNotFoundException(path)
    }).also { engine = it }

    private val schemeWas = EngineState.shuangpinScheme

    private fun until(what: String, state: () -> String = ::state, done: () -> Boolean) =
        waitUntil(what, state, step = { h.idle(); h.relayout() }, done = done)

    private fun state() = "preedit [${fcitx.inputPanelCached.preedit}] field [${h.field.text}] syllables ${EngineState.syllables.value} im ${fcitx.inputMethodEntryCached.uniqueName} keys ${h.texts()}"

    private fun shownText(text: String): View? =
        KeyboardHarness.all(h.inputView).firstOrNull { it is TextView && it.text.toString() == text && h.shown(it) }

    private fun start() {
        host.up(::side)
        h.start()
        until("pinyin's letters") { fcitx.inputMethodEntryCached.uniqueName == InputMethodCatalog.PINYIN && "q" in h.texts() }
    }

    private fun pick(text: String) {
        var v = shownText(text) ?: error("no candidate $text: ${state()}")
        while (!v.isClickable) v = v.parent as View
        h.tap(v)
    }

    // xi 分词 an is xi'an (西安), not xian (先 first); with nothing typed Shift is Shift again
    @Test
    fun shiftSplitsXianWhilePinyinIsTyped() {
        start()
        val shift = android.graphics.Rect(h.describedKey("Shift").bounds)
        "xi".forEach { h.tap(h.key(it.toString())) }
        until("xi typed, 分词 in Shift's place") { fcitx.inputPanelCached.preedit.toString() == "xi" && h.keys().any { it.label == "分词" } }
        val separator = h.key("分词")
        assertEquals("Syllable separator", separator.description)
        assertEquals(shift, separator.bounds)
        assertNull(h.keys().firstOrNull { it.description == "Shift" })
        h.tap(separator)
        "an".forEach { h.tap(h.key(it.toString())) }
        until("xi'an") { fcitx.inputPanelCached.preedit.toString() == "xi'an" }
        pick("西安")
        until("西安 committed, Shift again") { h.field.text.toString() == "西安" && h.keys().any { it.description == "Shift" } }
        assertNull(h.keys().firstOrNull { it.label == "分词" })
        assertEquals("q", h.keyNamed("q").label)
        h.tap(h.describedKey("Shift"))
        until("Shift once") { h.keyNamed("q").label == "Q" }
    }

    // 自然码: x 分词 aj (an's keys) is x'an, 西安 with xi abbreviated
    @Test
    fun shiftSplitsOnZiranmasFullKeyboard() {
        start()
        h.service.postFcitxJob {
            setEnabledIme(arrayOf(InputMethodCatalog.PINYIN, InputMethodCatalog.SHUANGPIN))
            setImOptions(InputMethodCatalog.SHUANGPIN, mapOf(EngineSettings.SHUANGPIN_PROFILE to EngineSettings.ZIRANMA))
            activateIme(InputMethodCatalog.SHUANGPIN)
        }
        // a new home's is 小鹤
        until("自然码 the engine's") { engine.settings.shuangpin == EngineSettings.ZIRANMA }
        until("双拼 active") { fcitx.inputMethodEntryCached.uniqueName == InputMethodCatalog.SHUANGPIN && h.keys().any { it.description == "Shift" } }
        h.tap(h.key("x"))
        until("x typed, 分词 in Shift's place") { fcitx.inputPanelCached.preedit.isNotEmpty() && h.keys().any { it.label == "分词" } }
        h.tap(h.key("分词"))
        until("the separator the engine's") { '\'' in fcitx.inputPanelCached.preedit.toString() }
        "aj".forEach { h.tap(h.key(it.toString())) }
        until("西安 offered") { shownText("西安") != null }
        pick("西安")
        until("西安 committed, Shift again") { h.field.text.toString() == "西安" && h.keys().any { it.description == "Shift" } }
    }
}
