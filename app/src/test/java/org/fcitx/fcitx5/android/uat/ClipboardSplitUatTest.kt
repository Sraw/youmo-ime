/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.content.ClipData
import android.content.ClipDescription
import android.os.PersistableBundle
import android.view.View
import android.widget.TextView
import androidx.core.view.accessibility.AccessibilityNodeInfoCompat
import androidx.recyclerview.widget.RecyclerView
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.data.clipboard.ClipboardManager
import org.fcitx.fcitx5.android.data.clipboard.db.ClipboardEntry
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.clipboard.ClipboardWindow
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

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi", shadows = [HideRecordingShadow::class])
class ClipboardSplitUatTest {

    private var harness: KeyboardHarness? = null
    private val h: KeyboardHarness get() = harness ?: KeyboardHarness().also { harness = it }

    @get:Rule
    val prefs = PrefsRule()

    @After
    fun close() {
        harness?.close()
        // in memory, as the keys' session: not carried into the next test
        ClipboardWindow.inputFinished()
    }

    private fun s(id: Int) = h.service.getString(id)

    private fun held(text: View) {
        generateSequence(text) { it.parent as? View }.first { it.isLongClickable }.performLongClick()
        h.idle()
    }

    @Test
    @Uat("TB-48")
    fun aLongEntrySplitsItsStartAndADottedOneNotAtAll() {
        h.start()
        // past ClipboardChunksWindow.MAX_CHARS: its start split, the last cell saying how much
        val long = "看看 abc ".repeat(800)
        h.copied(long)
        h.clipboard()
        fun startingWith(prefix: String) = KeyboardHarness.all(h.inputView)
            .firstOrNull { h.shown(it) && it is TextView && it.text.startsWith(prefix) }
        h.waitFor("the long entry listed") { startingWith("看看 abc") != null }
        held(startingWith("看看 abc")!!)
        h.menuPick(s(R.string.clipboard_split))
        h.waitFor("the pieces shown") { h.entry("abc") != null }
        val cut = h.service.getString(R.string.clipboard_split_cut, 5000)
        val list = generateSequence(h.entry("abc")!!) { it.parent as? View }.filterIsInstance<RecyclerView>().first()
        list.scrollToPosition(list.adapter!!.itemCount - 1)
        h.waitFor("the note at the end") { cut in h.texts(h.inputView) }
        h.tap(h.described(s(R.string.back_to_clipboard)))
        // one stored while the first page loads may miss its invalidation and never be listed
        h.waitFor("the clipboard again") { startingWith("看看 abc") != null }
        // a password shown as dots: its pieces would show it
        ClipboardManager.lastClipTimestamp = -1L
        ClipboardManager.lastEntry = null
        val clip = ClipData.newPlainText("", "mima1234").apply {
            description.extras = PersistableBundle().apply { putBoolean(ClipDescription.EXTRA_IS_SENSITIVE, true) }
        }
        h.service.getSystemService(android.content.ClipboardManager::class.java).setPrimaryClip(clip)
        h.waitFor("stored") { ClipboardManager.lastEntry?.text == "mima1234" }
        h.waitFor("dots listed") { startingWith("•") != null }
        held(startingWith("•")!!)
        val menu = ShadowPopupMenu.getLatestPopupMenu().menu
        val titles = (0 until menu.size()).map { menu.getItem(it).title.toString() }
        assertTrue(titles.toString(), s(R.string.delete) in titles)
        assertFalse(titles.toString(), s(R.string.clipboard_split) in titles)
    }

    private fun piece(text: String): View =
        generateSequence(h.entry(text)!!) { it.parent as? View }.first { it.isClickable }

    private fun place(text: String): String? = KeyboardHarness.all(piece(text)).filterIsInstance<TextView>()
        .firstOrNull { it.visibility == View.VISIBLE && it.text.toString() != text }?.text?.toString()

    @Test
    @Uat("TB-49")
    fun piecesPickedBySweepingAcross() {
        h.start()
        h.copied("发到 li@x.com 看看")
        h.clipboard("发到 li@x.com 看看")
        held(h.entry("发到 li@x.com 看看")!!)
        h.menuPick(s(R.string.clipboard_split))
        h.waitFor("the pieces shown") { h.entry("x.com") != null }
        fun over(text: String) = h.box(piece(text)).let { it.exactCenterX() to it.exactCenterY() }
        fun sweep(from: String, to: String) = over(to).let { (x, y) -> h.drag(piece(from), x, y) }
        sweep("li", "li")
        assertEquals(listOf("1", null, null), listOf("li", "@", "x.com").map(::place))
        over("@").let { (x, y) -> h.drag(piece("@"), x, y + h.box(piece("@")).height() * 2) }
        assertEquals(listOf("1", null, null), listOf("li", "@", "x.com").map(::place))
        sweep("li", "@")
        assertEquals(listOf(null, null, null), listOf("li", "@", "x.com").map(::place))
        sweep("x.com", "li")
        assertEquals(listOf("1", "2", "3"), listOf("li", "@", "x.com").map(::place))
        h.tap(h.entry(s(R.string.clipboard_split_commit))!!)
        assertEquals("li@x.com", h.field.text.toString())
    }

    private fun suggestion(prefix: String): View {
        val t = KeyboardHarness.all(h.inputView).firstOrNull { h.shown(it) && it is TextView && it.text.startsWith(prefix) }
            ?: error("no $prefix in ${h.texts(h.inputView)}")
        return generateSequence(t) { it.parent as? View }.first { it.hasOnClickListeners() }
    }

    private fun longClickLabel(v: View): String? = AccessibilityNodeInfoCompat.wrap(v.createAccessibilityNodeInfo()).actionList
        .firstOrNull { it.id == AccessibilityNodeInfoCompat.ACTION_LONG_CLICK }?.label?.toString()

    @Test
    @Uat("TB-09a")
    fun theBarsSuggestionHeldIsSplitAndGoesBackToTheKeys() {
        h.start()
        h.copied("发到 li@x.com 看看")
        h.start()
        assertEquals(s(R.string.clipboard_split), longClickLabel(suggestion("发到")))
        held(suggestion("发到"))
        h.waitFor("the pieces shown") { h.entry("x.com") != null }
        // back to the keys, not the clipboard's list
        h.tap(h.described(s(R.string.back_to_keyboard)))
        h.waitFor("the keys back") { h.entry("x.com") == null }
        assertTrue(h.texts().toString(), h.texts(h.inputView).none { it.startsWith("发到") })
        assertTrue("no list", h.entry(s(R.string.clipboard_recent)) == null)
        h.copied("发到 li@x.com 看看")
        h.start()
        held(suggestion("发到"))
        h.waitFor("the pieces shown") { h.entry("x.com") != null }
        h.tap(piece("li"))
        h.tap(h.entry(s(R.string.clipboard_split_commit))!!)
        assertEquals("li", h.field.text.toString())
        h.waitFor("the keys back") { h.entry("x.com") == null }
        assertTrue(h.texts(h.inputView).none { it.startsWith("发到") })
    }

    @Test
    @Uat("TB-09a")
    fun theBarsSuggestionOfDotsIsNotSplit() {
        h.start()
        ClipboardManager.lastClipTimestamp = -1L
        ClipboardManager.lastEntry = null
        val clip = ClipData.newPlainText("", "mima1234").apply {
            description.extras = PersistableBundle().apply { putBoolean(ClipDescription.EXTRA_IS_SENSITIVE, true) }
        }
        h.service.getSystemService(android.content.ClipboardManager::class.java).setPrimaryClip(clip)
        h.waitFor("stored") { ClipboardManager.lastEntry?.text == "mima1234" }
        h.start()
        val dots = suggestion("•")
        assertFalse("not held", dots.isLongClickable)
        assertEquals(null, longClickLabel(dots))
        // a press held long and let go pastes, as a tap
        h.longPress(dots)
        assertEquals("mima1234", h.field.text.toString())
        assertTrue("no pieces", h.entry(s(R.string.clipboard_split_commit)) == null)
    }

    // the panel's lock holds for its 切词 too: 上屏 stays on the pieces for the next
    @Test
    @Uat("TB-77")
    fun lockedTheSplitsCommitStaysOnItsPieces() {
        h.start()
        h.copied("发到 li@x.com 看看")
        h.clipboard("发到 li@x.com 看看")
        h.tap(h.described(s(R.string.clipboard_lock)))
        held(h.entry("发到 li@x.com 看看")!!)
        h.menuPick(s(R.string.clipboard_split))
        h.waitFor("the pieces shown") { h.entry("x.com") != null }
        h.tap(piece("li"))
        h.tap(h.entry(s(R.string.clipboard_split_commit))!!)
        assertEquals("li", h.field.text.toString())
        assertTrue("still on the pieces", h.entry("x.com") != null)
        // unlocked, as the keys hidden leave it: back to the keys
        ClipboardWindow.inputFinished()
        h.tap(piece("x.com"))
        h.tap(h.entry(s(R.string.clipboard_split_commit))!!)
        assertEquals("lix.com", h.field.text.toString())
        assertTrue("back on the keys", h.entry("x.com") == null)
    }

    private fun button(id: Int) = h.entry(s(id))!!

    private fun buttonPlaces() = listOf(R.string.clipboard_split_reset, R.string.clipboard_split_copy, R.string.clipboard_split_commit)
        .map { h.box(button(it)) }

    private val copy get() = h.service.getSystemService(android.content.ClipboardManager::class.java).primaryClip!!

    private fun split(entry: String, piece: String) {
        held(h.entry(entry)!!)
        h.menuPick(s(R.string.clipboard_split))
        h.waitFor("the pieces shown") { h.entry(piece) != null }
    }

    @Test
    @Uat("TB-404")
    fun thePiecesCopiedStayOnThePageAndAreTheHistorysFirst() {
        h.start()
        h.copied("发到 li@x.com 看看")
        h.clipboard("发到 li@x.com 看看")
        split("发到 li@x.com 看看", "x.com")
        val none = buttonPlaces()
        assertFalse(button(R.string.clipboard_split_copy).isEnabled)
        assertEquals(button(R.string.clipboard_split_commit).alpha, button(R.string.clipboard_split_copy).alpha)
        h.tap(piece("x.com"))
        h.tap(piece("li"))
        assertTrue(button(R.string.clipboard_split_copy).isEnabled)
        assertEquals(1f, button(R.string.clipboard_split_copy).alpha)
        assertEquals("no button moves", none, buttonPlaces())
        ClipboardManager.lastClipTimestamp = -1L
        h.tap(button(R.string.clipboard_split_copy))
        // joined as 上屏 joins them
        assertEquals("x.com li", copy.getItemAt(0).text.toString())
        assertEquals(null, copy.description.extras)
        h.waitFor("kept as any copy") { ClipboardManager.lastEntry?.text == "x.com li" }
        h.idle()
        assertEquals(listOf(s(R.string.text_copied)), h.noticeTexts())
        assertEquals("", h.field.text.toString())
        assertEquals(listOf(null, null), listOf("li", "x.com").map(::place))
        assertFalse(button(R.string.clipboard_split_copy).isEnabled)
        assertEquals("no hint over the page", none, buttonPlaces())
        h.tap(h.described(s(R.string.back_to_clipboard)))
        h.waitFor("listed") { h.entry("x.com li") != null }
    }

    /** The title gives way, not the buttons. */
    @Test
    @Uat("TB-404")
    fun largeTextCutsTheTitleNotTheButtons() {
        org.robolectric.RuntimeEnvironment.setFontScale(1.3f)
        h.start()
        h.copied("发到 li@x.com 看看")
        h.clipboard("发到 li@x.com 看看")
        split("发到 li@x.com 看看", "x.com")
        val title = h.box(KeyboardHarness.all(h.inputView).first { h.shown(it) && it is TextView && it.text.toString() == s(R.string.clipboard_split) })
        val places = buttonPlaces()
        assertTrue("$title $places", title.right <= places[0].left)
        places.zipWithNext { a, b -> assertTrue("$places", a.right <= b.left) }
        assertTrue("$places", places.last().right <= h.box(h.inputView).right)
    }

    /** Shown as text with 隐藏敏感信息 off, an entry marked sensitive can be split: what is copied of it is marked too. */
    @Test
    @Uat("TB-404")
    fun aSensitiveEntrysPiecesAreCopiedSensitive() {
        val masks = AppPrefs.getInstance().clipboard.clipboardMaskSensitive
        masks.setValue(false)
        h.start()
        ClipboardManager.lastClipTimestamp = -1L
        ClipboardManager.lastEntry = null
        h.service.getSystemService(android.content.ClipboardManager::class.java).setPrimaryClip(ClipboardEntry.clipOf("mima 1234", sensitive = true))
        h.waitFor("stored") { ClipboardManager.lastEntry?.text == "mima 1234" }
        h.clipboard("mima 1234")
        split("mima 1234", "1234")
        h.tap(piece("1234"))
        ClipboardManager.lastClipTimestamp = -1L
        h.tap(button(R.string.clipboard_split_copy))
        assertTrue(copy.description.extras.getBoolean(ClipDescription.EXTRA_IS_SENSITIVE))
        h.waitFor("kept sensitive") { ClipboardManager.lastEntry?.let { it.text == "1234" && it.sensitive } == true }
    }

    @Test
    @Uat("TB-404")
    fun copiedFromTheBarsSuggestionThePiecesAreItsNextOne() {
        h.start()
        h.copied("发到 li@x.com 看看")
        h.start()
        held(suggestion("发到"))
        h.waitFor("the pieces shown") { h.entry("x.com") != null }
        h.tap(piece("x.com"))
        ClipboardManager.lastClipTimestamp = -1L
        h.tap(button(R.string.clipboard_split_copy))
        h.waitFor("kept") { ClipboardManager.lastEntry?.text == "x.com" }
        assertTrue("still on the pieces", h.entry(s(R.string.clipboard_split_commit)) != null)
        h.tap(h.described(s(R.string.back_to_keyboard)))
        h.waitFor("the keys back") { h.entry(s(R.string.clipboard_split_commit)) == null }
        h.tap(suggestion("x.com"))
        assertEquals("x.com", h.field.text.toString())
    }
}
