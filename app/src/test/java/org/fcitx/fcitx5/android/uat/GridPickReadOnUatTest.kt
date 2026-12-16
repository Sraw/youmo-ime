/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.view.View
import android.widget.TextView
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.KotlinHost
import org.fcitx.fcitx5.android.core.TinyEngine
import org.fcitx.fcitx5.android.core.keyboardOn
import org.fcitx.fcitx5.android.core.startedHost
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.data.PinyinDataBuilder
import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.utils.appContext
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.File
import java.io.FileNotFoundException
import java.nio.ByteBuffer
import org.fcitx.fcitx5.android.until as waitUntil

/**
 * The real KotlinHost and the app's bar and expanded grid, read on page after page: tapping a grid cell puts in the
 * word the cell shows.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class GridPickReadOnUatTest {

    // a hundred characters of xi, the likeliest first
    private fun characters(path: String): ByteBuffer {
        if (path != InputMethodCatalog.PINYIN_DATA) throw FileNotFoundException(path)
        val data = PinyinDataBuilder().unigram("<unk>", -9f, 0f)
        for (n in 0 until 100) data.unigram(character(n), -2f - n / 20f, 0f).entry(character(n), intArrayOf(Syllables.id("xi")))
        return ByteBuffer.wrap(data.build().toByteArray())
    }

    private fun character(n: Int) = ('一' + n).toString()

    private var harness: KeyboardHarness? = null
    private var fcitx: KotlinHost? = null
    private var home: File? = null

    @After
    fun close() {
        harness?.close()
        fcitx?.stop()
        home?.deleteRecursively()
    }

    private fun KeyboardHarness.until(what: String, done: () -> Boolean) = waitUntil(what, { texts(inputView) }, step = {
        idle()
        relayout()
    }, done = done)

    private fun KeyboardHarness.shownText(text: String) =
        KeyboardHarness.all(inputView).any { shown(it) && it is TextView && it.text.toString() == text }

    private fun KeyboardHarness.text(text: String): View =
        KeyboardHarness.all(inputView).last { shown(it) && it is TextView && it.text.toString() == text }

    @Test
    @Uat("SP-91")
    fun aGridCellPutsInTheWordItShows() {
        val dir = File(appContext.filesDir, "kotlin-host").apply { deleteRecursively() }
        home = dir
        val host = startedHost(TinyEngine(dir, ::characters)).also { fcitx = it }
        val h = keyboardOn(host).also { harness = it }.start()
        "xi".forEach { h.tap(h.key("$it")) }
        h.until("xi and its candidates") { h.shownText(character(0)) }
        h.tap(h.described(h.service.getString(R.string.expand_candidates_list)))
        h.until("the grid") { h.shownText(character(20)) }
        h.tap(h.text(character(20)).let { (it.parent as? View)?.takeIf { p -> p.hasOnClickListeners() } ?: it })
        h.until("a word put in") { h.field.text.isNotEmpty() }
        assertEquals(character(20), h.field.text.toString())
    }
}
