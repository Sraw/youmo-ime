/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.tinyEngineSide
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.data.PinyinDataBuilder
import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.host.EngineOptions
import org.fcitx.fcitx5.android.input.HostKeyboardRule
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.FileNotFoundException
import java.nio.ByteBuffer

/** 符号候选 and 表情候选 through the host to a tiny real pinyin: a name among the first five brings its own, not only the first. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class AsideNamesUatTest {

    @get:Rule(order = 0)
    val prefs = PrefsRule()

    @get:Rule(order = 1)
    val host = HostKeyboardRule("aside-names")
    private val h get() = host.h
    private val fcitx get() = host.fcitx

    private fun pinyin() = PinyinDataBuilder()
        .unigram("<unk>", -7f, 0f)
        .unigram("大雨", -1f, 0f).entry("大雨", intArrayOf(Syllables.id("da"), Syllables.id("yu")))
        .unigram("大于", -1.5f, 0f).entry("大于", intArrayOf(Syllables.id("da"), Syllables.id("yu")))
        .unigram("大", -3f, 0f).entry("大", intArrayOf(Syllables.id("da")))
        .unigram("毛", -1f, 0f).entry("毛", intArrayOf(Syllables.id("mao")))
        .unigram("猫", -1.5f, 0f).entry("猫", intArrayOf(Syllables.id("mao")))
        .build()
        .toByteArray()

    private fun on(symbols: Boolean) {
        val data = pinyin()
        val emoji = "猫\t🐈\tmao\n".toByteArray()
        host.up({ home ->
            tinyEngineSide(home, { path ->
                when (path) {
                    InputMethodCatalog.PINYIN_DATA -> ByteBuffer.wrap(data)
                    InputMethodCatalog.EMOJI_DATA -> ByteBuffer.wrap(emoji)
                    else -> throw FileNotFoundException(path)
                }
            })
        })
        h.start()
        h.service.postFcitxJob {
            setEnabledIme(arrayOf(InputMethodCatalog.PINYIN))
            activateIme(InputMethodCatalog.PINYIN)
            setImOptions(InputMethodCatalog.PINYIN, mapOf(EngineSettings.SYMBOLS to if (symbols) EngineOptions.TRUE else EngineOptions.FALSE))
        }
        host.until("pinyin") { fcitx.inputMethodEntryCached.uniqueName == InputMethodCatalog.PINYIN }
        host.synced()
        host.until("its keys") {
            h.relayout()
            h.keys().any { it.label == "m" }
        }
    }

    private fun typed(word: String): List<String> {
        for (c in word) h.tap(h.keys().first { it.label.equals(c.toString(), ignoreCase = true) })
        host.until("$word typed") { fcitx.inputPanelCached.preedit.toString().replace("'", "").replace(" ", "") == word }
        host.synced()
        return fcitx.candidatesCached.candidates.map { it.text }
    }

    @Test
    @Uat("PY-311")
    fun aSymbolNameNotFirstStillBringsIt() {
        on(symbols = true)
        val shown = typed("dayu")
        assertEquals(listOf("大雨", "大于", ">", "＞"), shown.take(4))
    }

    @Test
    @Uat("PY-311")
    fun offNoSymbol() {
        on(symbols = false)
        val shown = typed("dayu")
        assertFalse(shown.toString(), "＞" in shown || ">" in shown)
    }

    @Test
    @Uat("PY-46")
    fun anEmojiNameNotFirstStillBringsIt() {
        on(symbols = false)
        val shown = typed("mao")
        assertEquals(listOf("毛", "猫", "🐈"), shown.take(3))
    }
}
