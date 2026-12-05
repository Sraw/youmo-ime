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
import org.fcitx.fcitx5.android.core.HostConfig
import org.fcitx.fcitx5.android.core.KotlinHost
import org.fcitx.fcitx5.android.core.keyboardOn
import org.fcitx.fcitx5.android.core.startedHost
import org.fcitx.fcitx5.android.engine.runtime.EngineEvent
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.engine.session.Action
import org.fcitx.fcitx5.android.engine.session.Choice
import org.fcitx.fcitx5.android.engine.session.Offer
import org.fcitx.fcitx5.android.engine.session.Snapshot
import org.fcitx.fcitx5.android.host.EngineHost
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.until as waitUntil
import org.fcitx.fcitx5.android.utils.appContext
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.File

/**
 * The real KotlinHost and the app's bar and expanded grid over an engine that re-orders what it handed out once read
 * further (as PinyinSession once did): tapping a grid cell puts in the word the cell shows.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class GridPickReadOnUatTest {

    // 词0..词99; read past 39, 相反 goes in at 6 and the rest move on by one
    private class ReorderingEngine(private val home: File) : KotlinHost.EngineSide, EngineHost {
        private val list = MutableList(100) { "词$it" }
        private var read = 0
        private var inserted = false
        private var typed = ""

        override val host: EngineHost get() = this
        override fun data() = HostConfig(File(home, "data"), writable = true)
        override fun config() = HostConfig(File(home, "config"), writable = true)
        override fun start() = Unit
        override fun close(waits: Boolean) = Unit

        private fun readUntil(n: Int) {
            if (n > read) read = n
            if (read > STABLE && !inserted) {
                list.add(6, ALONE)
                inserted = true
            }
        }

        @Synchronized
        override fun event(im: String, event: Int, arg: Int, learning: Boolean, payload: Action?): Snapshot {
            var commit = ""
            when (event) {
                EngineEvent.CHAR -> if (arg in 'a'.code..'z'.code) typed += arg.toChar() else return idle()
                EngineEvent.PICK -> if (typed.isNotEmpty()) {
                    commit = list[arg]
                    typed = ""
                }
                EngineEvent.RESET -> typed = ""
                else -> return idle()
            }
            if (typed.isEmpty()) return Snapshot(commit, "", emptyList(), 0, false, false, handled = true, predicting = false)
            readUntil(PAGE)
            return Snapshot(commit, typed, list.take(PAGE), 0, false, true, handled = true, predicting = false, total = -1)
        }

        private fun idle() = Snapshot("", typed, emptyList(), 0, false, false, handled = false, predicting = false)

        @Synchronized
        override fun candidates(im: String, from: Int, count: Int): List<Choice> {
            if (typed.isEmpty()) return emptyList()
            readUntil(from + count)
            return list.drop(from).take(count).map { Choice(it) }
        }

        override fun offers(im: String, index: Int) = emptySet<Offer>()
        override fun settings(settings: EngineSettings) = Unit
    }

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
        val host = startedHost(ReorderingEngine(dir)).also { fcitx = it }
        val h = keyboardOn(host).also { harness = it }.start()
        h.tap(h.key("x"))
        h.until("x and its candidates") { h.shownText("词0") }
        h.tap(h.described(h.service.getString(R.string.expand_candidates_list)))
        h.until("the grid") { h.shownText("词20") }
        h.tap(h.text("词20").let { (it.parent as? View)?.takeIf { p -> p.hasOnClickListeners() } ?: it })
        h.until("a word put in") { h.field.text.isNotEmpty() }
        assertEquals("词20", h.field.text.toString())
    }

    private companion object {
        const val PAGE = 7
        const val STABLE = 39
        const val ALONE = "相反"
    }
}
