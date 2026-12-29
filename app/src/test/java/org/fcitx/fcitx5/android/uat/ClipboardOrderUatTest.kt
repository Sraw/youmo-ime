/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.view.View
import android.widget.TextView
import androidx.paging.PagingSource
import kotlinx.coroutines.job
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.data.clipboard.ClipboardManager
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.inLandscape
import org.fcitx.fcitx5.android.input.onClipboard
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class ClipboardOrderUatTest {

    private val h = KeyboardHarness()

    @get:Rule
    val prefs = PrefsRule()

    @After
    fun close() = h.close()

    private fun s(id: Int) = h.service.getString(id)

    private fun order(favorites: Boolean = false) = onClipboard {
        ClipboardManager.coroutineContext.job.children.forEach { it.join() }
        val source = if (favorites) ClipboardManager.favoriteEntries() else ClipboardManager.recentEntries()
        val page = source.load(PagingSource.LoadParams.Refresh(null, 50, false))
        (page as PagingSource.LoadResult.Page).data.map { it.text }
    }

    @Test
    @Uat("TB-50")
    fun entriesPastedFromThePanelMoveFirstWhenItCloses() {
        prefs.set(AppPrefs.getInstance().clipboard.clipboardReturnAfterPaste, false)
        h.start()
        for (w in listOf("钉", "甲", "乙", "丙")) {
            h.copied(w)
            h.after(1000)
        }
        h.clipboard("丙")
        h.entry("钉")!!.performLongClick()
        h.idle()
        h.menuPick(s(R.string.clipboard_favorite))
        h.waitFor("a favourite") { order(favorites = true) == listOf("钉") }
        h.tap(h.entry("甲")!!)
        h.tap(h.entry("乙")!!)
        // nothing moves while the panel is open: the next tap lands where the finger is
        h.after(500)
        assertEquals(listOf("丙", "乙", "甲", "钉"), order())
        h.tap(h.entry(s(R.string.clipboard_favorites))!!)
        h.waitFor("钉 in 收藏") { h.entry("钉") != null }
        h.tap(h.entry("钉")!!)
        assertEquals("甲乙钉", h.field.text.toString())
        h.tap(h.described(s(R.string.back_to_keyboard)))
        // a favourite pasted stays where it is, and its copy in 最近 with it
        h.waitFor("moved") { order() == listOf("乙", "甲", "丙", "钉") }
        assertEquals(listOf("钉"), order(favorites = true))
    }

    private val moveUsedFirst get() = AppPrefs.getInstance().clipboard.clipboardMoveUsedFirst

    private fun copiedAll(vararg words: String): Map<String, Int> = words.associateWith {
        h.copied(it)
        h.after(1000)
        ClipboardManager.lastEntry!!.id
    }

    private fun suggestion(text: String): View {
        val t = KeyboardHarness.all(h.inputView).firstOrNull { h.shown(it) && it is TextView && it.text.toString() == text }
            ?: error("no $text in ${h.texts(h.inputView)}")
        return generateSequence(t) { it.parent as? View }.first { it.hasOnClickListeners() }
    }

    private fun piece(text: String): View = generateSequence(h.entry(text)!!) { it.parent as? View }.first { it.isClickable }

    private fun split(entry: String, pick: String) {
        h.entry(entry)!!.performLongClick()
        h.idle()
        h.menuPick(s(R.string.clipboard_split))
        h.waitFor("the pieces shown") { h.entry(s(R.string.clipboard_split_commit)) != null }
        h.tap(piece(pick))
        h.tap(h.entry(s(R.string.clipboard_split_commit))!!)
    }

    @Test
    @Uat("TB-50a")
    fun withTheSwitchOffNothingPastedMoves() {
        prefs.set(moveUsedFirst, false)
        prefs.set(AppPrefs.getInstance().clipboard.clipboardReturnAfterPaste, false)
        h.start()
        val ids = copiedAll("甲", "乙", "丙")
        h.clipboard("丙")
        h.tap(h.entry("甲")!!)
        split("乙", "乙")
        assertEquals("甲乙", h.field.text.toString())
        h.tap(h.described(s(R.string.back_to_clipboard)))
        h.waitFor("the list back") { h.entry("丙") != null }
        h.tap(h.described(s(R.string.back_to_keyboard)))
        h.after(500)
        assertEquals(listOf("丙", "乙", "甲"), order())
        // the bar's suggestion of 丁 under 甲, as a paste from before the switch went off would leave it
        h.copied("丁")
        h.after(1000)
        onClipboard { ClipboardManager.used(listOf(ids.getValue("甲"))) }
        h.start()
        h.tap(suggestion("丁"))
        assertEquals("丁", h.field.text.toString())
        h.after(500)
        assertEquals(listOf("甲", "丁", "丙", "乙"), order())
    }

    @Test
    @Uat("TB-50a")
    fun theBarsSuggestionAndTheSplitsCommitMoveFirstToo() {
        h.start()
        val ids = copiedAll("甲", "乙", "丙")
        h.clipboard("丙")
        split("甲", "甲")
        assertEquals("甲", h.field.text.toString())
        h.waitFor("切词 moved") { order() == listOf("甲", "丙", "乙") }
        // a paste from the panel put 乙 over the bar's 丙
        h.after(1000)
        h.copied("丙")
        h.after(1000)
        onClipboard { ClipboardManager.used(listOf(ids.getValue("乙"))) }
        h.start()
        h.tap(suggestion("丙"))
        assertEquals("丙", h.field.text.toString())
        h.waitFor("the suggestion moved") { order() == listOf("丙", "乙", "甲") }
    }

    @Test
    @Uat("TB-50")
    fun entriesPastedBeforeTheScreenTurnsMoveFirstToo() {
        prefs.set(AppPrefs.getInstance().clipboard.clipboardReturnAfterPaste, false)
        h.start()
        for (w in listOf("甲", "乙", "丙")) {
            h.copied(w)
            h.after(1000)
        }
        h.clipboard("丙")
        h.tap(h.entry("甲")!!)
        assertEquals(listOf("丙", "乙", "甲"), order())
        // the input view made anew: its windows never detached
        h.inLandscape { h.waitFor("moved") { order() == listOf("甲", "丙", "乙") } }
    }
}
