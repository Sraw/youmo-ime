/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.text.InputType
import kotlinx.coroutines.runBlocking
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.KotlinHost
import org.fcitx.fcitx5.android.core.TinyEngine
import org.fcitx.fcitx5.android.core.startedHost
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.assertRows
import org.fcitx.fcitx5.android.engine.data.PinyinDataBuilder
import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import org.fcitx.fcitx5.android.engine.platform.Blobs
import org.fcitx.fcitx5.android.host.KeySyms
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.keyboard.DoubleSpaceText
import org.fcitx.fcitx5.android.utils.appContext
import org.junit.After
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
import org.fcitx.fcitx5.android.until as waitUntil

/** 连按两下空格打出, through a host whose pinyin leaves a space with nothing typed to the field. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class DoubleSpaceUatTest {

    @get:Rule
    val prefs = PrefsRule()

    private val home = File(appContext.filesDir, "kotlin-host").apply { deleteRecursively() }
    private lateinit var fcitx: KotlinHost
    private lateinit var h: KeyboardHarness

    @After
    fun close() {
        if (::h.isInitialized) h.close()
        if (::fcitx.isInitialized) fcitx.stop()
        home.deleteRecursively()
    }

    private fun until(what: String, done: () -> Boolean) = waitUntil(what, step = { if (::h.isInitialized) h.idle() }, done = done)

    // the host's queue run through, and what it posted back to the main thread
    private fun synced() {
        val done = java.util.concurrent.atomic.AtomicBoolean()
        h.service.postFcitxJob { done.set(true) }
        until("the host's queue done") { done.get() }
        h.idle()
    }

    private fun started(choice: DoubleSpaceText, wordsFill: Boolean = false, inputType: Int = InputType.TYPE_CLASS_TEXT): KeyboardHarness {
        AppPrefs.getInstance().keyboard.doubleSpace.setValue(choice)
        // unit tests have no assets: Chinese punctuation's marks as the user's table
        File(home, "data/punctuation/punc.mb.zh_CN").apply { parentFile!!.mkdirs() }.writeText(". 。\n, ，\n")
        fcitx = startedHost(if (wordsFill) TinyEngine(home, NI) else TinyEngine(home))
        h = KeyboardHarness(host = fcitx)
        h.service.postFcitxJob { activate(1, "org.example.app") }
        return h.start(inputType, prefill = { it.setText("你好"); it.setSelection(2) })
    }

    private fun space(after: Long) {
        h.tap(h.keyNamed("space"))
        synced()
        h.after(after)
    }

    @Test
    @Uat("KB-371")
    fun aQuickSecondSpaceTypesTheChosenMarkInPlaceOfTheFirst() {
        started(DoubleSpaceText.FullStop)
        space(100)
        until("the first space typed") { h.field.text.toString() == "你好 " }
        space(0)
        synced()
        assertEquals("你好。", h.field.text.toString())
        // a third straight after is a space again: the pair is done
        space(0)
        until("a space after it") { h.field.text.toString() == "你好。 " }
    }

    @Test
    @Uat("KB-371")
    fun stillTypingAfterTheFirstTheSecondIsASpace() {
        started(DoubleSpaceText.FullStop, wordsFill = true)
        for (c in "nihao") h.tap(h.keys().first { it.label.equals(c.toString(), ignoreCase = true) })
        until("nihao typed") { fcitx.inputPanelCached.preedit.toString() == "ni hao" }
        // the page that starts with 你: a space picks it and leaves hao typed
        runBlocking { fcitx.sendKey(KeySyms.PAGE_DOWN, 0u, 0, false, 0) }
        space(100)
        until("你 picked, hao still typed") { fcitx.inputPanelCached.preedit.toString() == "你hao" }
        space(0)
        synced()
        // the engine's, not a mark: still typing, so the second space goes to it, which picks hao
        assertEquals("你好你hao", h.field.text.toString())
    }

    @Test
    @Uat("KB-371")
    fun offOrSlowTwoSpacesStayTwoSpaces() {
        started(DoubleSpaceText.Off)
        space(100)
        space(0)
        until("two spaces, the setting off") { h.field.text.toString() == "你好  " }
        h.close()
        fcitx.stop()
        home.deleteRecursively()
        started(DoubleSpaceText.Comma)
        space(500)
        space(0)
        until("two spaces, the second late") { h.field.text.toString() == "你好  " }
    }

    // typed as it is there, as on iOS and HarmonyOS: a password's or a phone number's two quick spaces stay two (a number
    // field's own key listener takes no space at all)
    @Test
    @Uat("KB-371")
    fun inAPasswordOrPhoneFieldTwoQuickSpacesStayTwo() = assertRows(
        listOf(
            "a password" to (InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD),
            "a phone" to InputType.TYPE_CLASS_PHONE,
        ),
        { it.first },
    ) { (_, type) ->
        if (::h.isInitialized) h.close()
        if (::fcitx.isInitialized) fcitx.stop()
        home.deleteRecursively()
        started(DoubleSpaceText.FullStop, inputType = type)
        space(100)
        space(0)
        synced()
        until("two spaces: ${h.field.text}") { h.field.text.toString() == "你好  " }
    }

    private companion object {
        // a first page of words, then 你
        val NI = Blobs { path ->
            if (path != InputMethodCatalog.PINYIN_DATA) throw FileNotFoundException(path)
            val (ni, hao) = Syllables.id("ni") to Syllables.id("hao")
            val words = listOf("你好", "拟好", "尼好", "泥好", "你号", "拟号", "尼号")
            val data = PinyinDataBuilder().unigram("<unk>", -7f, 0f).unigram("你", -2f, 0f).entry("你", intArrayOf(ni))
            for (w in words) data.unigram(w, -2f, 0f).entry(w, intArrayOf(ni, hao))
            ByteBuffer.wrap(data.build().toByteArray())
        }
    }
}
