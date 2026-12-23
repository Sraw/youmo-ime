/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.content.ClipData
import android.os.PersistableBundle
import androidx.recyclerview.widget.RecyclerView
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.data.clipboard.ClipboardManager
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import org.robolectric.shadows.ShadowPopupMenu

/** 「全部 号码 链接 地址」 over the clipboard panel's cards. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class ClipboardKindsUatTest {

    private val h = KeyboardHarness()

    @get:Rule
    val prefs = PrefsRule()

    @After
    fun close() = h.close()

    private fun s(id: Int) = h.service.getString(id)

    private fun kinds() = KINDS.filter { h.entry(s(it)) != null }

    private fun waitForKinds(vararg of: Int) = h.waitFor("the row is ${of.map(::s)}") { h.relayout(); kinds() == of.toList() }

    private fun choose(kind: Int) = h.tap(h.entry(s(kind))!!)

    private fun waitFor(vararg shown: String) = h.waitFor("${shown.toList()} shown") { h.relayout(); ALL.filter { h.entry(it) != null } == shown.toList() }

    private fun menu(entry: String, item: Int) {
        h.entry(entry)!!.performLongClick()
        h.idle()
        h.menuPick(s(item))
    }

    private fun copiedSensitive(text: String) {
        ClipboardManager.lastClipTimestamp = -1L
        ClipboardManager.lastEntry = null
        val clip = ClipData.newPlainText("", text)
        clip.description.extras = PersistableBundle().apply { putBoolean("android.content.extra.IS_SENSITIVE", true) }
        h.service.getSystemService(android.content.ClipboardManager::class.java).setPrimaryClip(clip)
        h.waitFor("$text stored") { ClipboardManager.lastEntry?.text == text }
        h.idle()
    }

    @Test
    @Uat("TB-430")
    fun eachKindShowsItsEntriesAndPastesThemWhole() {
        h.start()
        ALL.forEach(h::copied)
        h.clipboard(CHAT)
        waitForKinds(*KINDS)
        assertTrue(h.entry(s(R.string.clipboard_kind_all))!!.isSelected)
        assertEquals(
            h.service.getString(R.string.clipboard_kind_description, s(R.string.clipboard_kind_number)),
            h.entry(s(R.string.clipboard_kind_number))!!.contentDescription,
        )
        choose(R.string.clipboard_kind_number)
        waitFor(NUMBER, PARCEL)
        assertTrue(h.entry(s(R.string.clipboard_kind_number))!!.isSelected)
        assertFalse(h.entry(s(R.string.clipboard_kind_all))!!.isSelected)
        choose(R.string.clipboard_kind_link)
        waitFor(LINK)
        choose(R.string.clipboard_kind_address)
        waitFor(PARCEL)
        h.tap(h.entry(PARCEL)!!)
        assertEquals(PARCEL, h.field.text.toString())
        // opened again it is on 全部
        h.clipboard(CHAT)
        waitForKinds(*KINDS)
        waitFor(*ALL.toTypedArray())
    }

    @Test
    @Uat("TB-431")
    fun theRowComesWithTheFirstOfAKindAndGoesWithTheLast() {
        h.start()
        h.copied(CHAT)
        h.clipboard(CHAT)
        h.idle()
        assertEquals(emptyList<Int>(), kinds())
        h.copied(LINK)
        waitForKinds(R.string.clipboard_kind_all, R.string.clipboard_kind_link)
        choose(R.string.clipboard_kind_link)
        waitFor(LINK)
        menu(LINK, R.string.clipboard_favorite)
        menu(LINK, R.string.delete)
        waitForKinds()
        waitFor(CHAT)
        h.tap(h.entry(s(R.string.clipboard_favorites))!!)
        waitForKinds(R.string.clipboard_kind_all, R.string.clipboard_kind_link)
        waitFor(LINK)
    }

    // each delete reads the page anew: one that did not say how many are before it began again at its 48 first
    @Test
    fun oneDeletedInTheMiddleOfALongFilteredPageLeavesTheRestInPlace() {
        prefs.set(AppPrefs.getInstance().clipboard.clipboardHistoryLimit, 500)
        h.start()
        h.copied(CHAT)
        val links = List(120) { "https://example.com/$it" }
        links.forEach(h::copied)
        h.clipboard(links.last())
        waitForKinds(R.string.clipboard_kind_all, R.string.clipboard_kind_link)
        choose(R.string.clipboard_kind_link)
        h.idle()
        val list = generateSequence(h.entry(links.last())!!.parent) { it.parent }.filterIsInstance<RecyclerView>().first()
        h.waitFor("the links alone") { h.relayout(); list.adapter!!.itemCount == links.size }
        val at = links.size / 2
        h.waitFor("the middle read") {
            list.scrollToPosition(at)
            h.relayout()
            h.entry(links[links.size - 1 - at]) != null
        }
        val top = list.getChildAt(0).top
        menu(links[links.size - 1 - at], R.string.delete)
        h.waitFor("one less") { h.relayout(); list.adapter!!.itemCount == links.size - 1 }
        h.after(500)
        h.relayout()
        assertTrue("${links[links.size - 2 - at]} gone from sight", h.entry(links[links.size - 2 - at]) != null)
        assertTrue("moved from $top to ${list.getChildAt(0).top}", list.computeVerticalScrollOffset() > 0)
    }

    @Test
    @Uat("TB-432")
    fun oneShownAsDotsIsOfNoKind() {
        h.start()
        AppPrefs.getInstance().clipboard.clipboardMaskSensitive.setValue(true)
        h.copied(LINK)
        copiedSensitive(NUMBER)
        h.clipboard(LINK)
        waitForKinds(R.string.clipboard_kind_all, R.string.clipboard_kind_link)
    }

    @Test
    @Uat("TB-433")
    fun theSearchIsOfAllAndClearingSaysSo() {
        h.start()
        ALL.forEach(h::copied)
        h.clipboard(CHAT)
        waitForKinds(*KINDS)
        choose(R.string.clipboard_kind_link)
        waitFor(LINK)
        h.tap(h.described(s(R.string.clipboard_search)))
        h.idle()
        assertEquals(emptyList<Int>(), kinds())
        h.tap(h.described(s(R.string.clipboard_search)))
        waitForKinds(*KINDS)
        waitFor(LINK)
        h.tap(h.described(s(R.string.delete_all_recent_description)))
        val menu = ShadowPopupMenu.getLatestPopupMenu().menu
        assertEquals(s(R.string.delete_all_recent_filtered), menu.getItem(0).title.toString())
        h.menuPick(s(android.R.string.ok))
        waitForKinds()
        waitFor()
    }

    private companion object {
        const val NUMBER = "SF0000000000012"
        const val LINK = "https://example.com/a"
        const val PARCEL = "张三 13800000002 小熊路18号"
        const val CHAT = "明天见"
        val ALL = listOf(NUMBER, LINK, PARCEL, CHAT)
        val KINDS = intArrayOf(R.string.clipboard_kind_all, R.string.clipboard_kind_number, R.string.clipboard_kind_link, R.string.clipboard_kind_address)
    }
}
