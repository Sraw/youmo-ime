/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import kotlinx.coroutines.runBlocking
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.tinyEngineSide
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.data.PinyinDataBuilder
import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import org.fcitx.fcitx5.android.input.HostKeyboardRule
import org.fcitx.fcitx5.android.input.keyboard.DoubleSpaceText
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.File
import java.io.FileNotFoundException
import java.nio.ByteBuffer

/** 连按两下空格打出 through the host to a tiny real pinyin: the first space commits a candidate, or leaves pinyin typed. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class DoubleSpacePinyinUatTest {

    @get:Rule(order = 0)
    val prefs = PrefsRule()

    @get:Rule(order = 1)
    val host = HostKeyboardRule("double-space")
    private val h get() = host.h
    private val fcitx get() = host.fcitx

    private fun pinyin() = PinyinDataBuilder()
        .unigram("<unk>", -7f, 0f)
        .unigram("你", -2f, 0f)
        .entry("你", intArrayOf(Syllables.id("ni")))
        .unigram("好", -2f, 0f).entry("好", intArrayOf(Syllables.id("hao")))
        .unigram("你好", -1f, 0f).entry("你好", intArrayOf(Syllables.id("ni"), Syllables.id("hao")))
        .build()
        .toByteArray()

    private fun on(choice: DoubleSpaceText) {
        AppPrefs.getInstance().keyboard.doubleSpace.setValue(choice)
        val data = pinyin()
        host.up({ home ->
            // unit tests have no assets: the marks it converts as the user's table
            File(home, "data/punctuation/punc.mb.zh_CN").apply { parentFile!!.mkdirs() }.writeText(". 。\n, ，\n")
            tinyEngineSide(home, { path ->
                if (path == InputMethodCatalog.PINYIN_DATA) ByteBuffer.wrap(data) else throw FileNotFoundException(path)
            })
        })
        h.start()
        h.service.postFcitxJob {
            setEnabledIme(arrayOf(InputMethodCatalog.PINYIN))
            activateIme(InputMethodCatalog.PINYIN)
        }
        host.until("pinyin") { fcitx.inputMethodEntryCached.uniqueName == InputMethodCatalog.PINYIN }
        host.until("its keys") {
            h.relayout()
            h.keys().any { it.label == "w" }
        }
    }

    private fun typeLetters(word: String) {
        for (c in word) h.tap(h.keys().first { it.label.equals(c.toString(), ignoreCase = true) })
        host.until("$word typed") { fcitx.inputPanelCached.preedit.toString().replace("'", "").replace(" ", "") == word }
    }

    private fun space() = h.tap(h.keyNamed("space"))

    @Test
    @Uat("KB-371")
    fun afterACandidateTheMarkFollowsIt() {
        on(DoubleSpaceText.FullStop)
        typeLetters("nihao")
        space()
        space()
        host.until("你好。") { h.field.text.toString() == "你好。" }
        host.synced()
        assertEquals("你好。", h.field.text.toString())
        assertEquals("", host.preedit)
    }

    @Test
    @Uat("KB-371")
    fun aKeyStraightAfterTheSecondComesAfterTheMark() {
        on(DoubleSpaceText.FullStop)
        typeLetters("ni")
        space()
        space()
        // no wait between: the second's work is one fcitx job, so w queues behind it
        h.tap(h.keys().first { it.label == "w" })
        host.until("w typed after the mark") { host.preedit == "w" && h.field.text.isNotEmpty() }
        host.synced()
        assertEquals("你。", h.field.text.toString())
    }

    @Test
    @Uat("KB-371")
    fun underEnglishPunctuationTheMarkIsHalfWidth() {
        on(DoubleSpaceText.FullStop)
        runBlocking { fcitx.activateAction(fcitx.statusArea().single { it.name == "punctuation" }.id) }
        host.synced()
        typeLetters("ni")
        space()
        space()
        host.until("你.") { h.field.text.toString() == "你." }
    }
}
