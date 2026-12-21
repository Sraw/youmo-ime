/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.content.Intent
import android.view.View
import android.widget.CheckBox
import android.widget.EditText
import android.widget.TextView
import androidx.navigation.fragment.NavHostFragment
import androidx.recyclerview.widget.ConcatAdapter
import androidx.recyclerview.widget.RecyclerView
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.core.FcitxKeyMapping
import org.fcitx.fcitx5.android.core.KeyStates
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.CandidateWord
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.rs.RustBarRules
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.bar.ToolbarButton
import org.fcitx.fcitx5.android.input.bar.ToolbarButtonLooks
import org.fcitx.fcitx5.android.input.bar.ToolbarConfig
import org.fcitx.fcitx5.android.input.bar.ui.ToolButton
import org.fcitx.fcitx5.android.input.keyboard.KeyboardStyle
import org.fcitx.fcitx5.android.input.keyboard.OneHanded
import org.fcitx.fcitx5.android.ui.common.DynamicListAdapter
import org.fcitx.fcitx5.android.ui.common.drag
import org.fcitx.fcitx5.android.ui.main.ClipboardEditActivity
import org.fcitx.fcitx5.android.ui.main.MainActivity
import org.fcitx.fcitx5.android.ui.main.settings.SettingsRoute
import org.fcitx.fcitx5.android.ui.main.settings.ToolbarButtonsFragment
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import org.robolectric.shadows.ShadowPopupMenu

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi", shadows = [HideRecordingShadow::class])
class ToolbarUatTest {

    private var harness: KeyboardHarness? = null
    private val h: KeyboardHarness get() = harness ?: KeyboardHarness().also { harness = it }

    @get:Rule
    val prefs = PrefsRule()

    @After
    fun close() {
        harness?.close()
    }

    private fun s(id: Int) = h.service.getString(id)

    private fun has(description: Int) = KeyboardHarness.all(h.inputView).any { h.shown(it) && it.contentDescription == s(description) }

    private fun expand() {
        if (has(R.string.hide_toolbar)) return
        h.tap(h.described(s(R.string.expand_toolbar)))
        h.after(500)
        h.relayout()
    }

    private fun button(text: String): View {
        val t = KeyboardHarness.all(h.inputView).firstOrNull { h.shown(it) && it is TextView && it.text.toString() == text }
            ?: error("no $text in ${h.texts(h.inputView)}")
        return generateSequence(t) { it.parent as? View }.first { it.hasOnClickListeners() }
    }

    private fun editing() {
        expand()
        h.tap(h.described(s(R.string.text_editing)))
    }

    private fun typed(text: String, cursor: Int = text.length) {
        h.field.setText(text)
        h.field.setSelection(cursor)
        h.idle()
    }

    private fun piece(text: String): View =
        generateSequence(h.entry(text)!!) { it.parent as? View }.first { it.isClickable }

    private fun place(text: String): String? = KeyboardHarness.all(piece(text)).filterIsInstance<TextView>()
        .firstOrNull { it.visibility == View.VISIBLE && it.text.toString() != text }?.text?.toString()

    private fun menu(entry: String, item: Int) {
        h.entry(entry)!!.performLongClick()
        h.idle()
        h.menuPick(s(item))
    }

    @Test
    @Uat("TB-02")
    fun expandingTheToolbar() {
        h.start()
        expand()
        val order = listOf(R.string.undo, R.string.redo, R.string.text_editing, R.string.clipboard, R.string.status_area).map(::s)
        val shown = KeyboardHarness.all(h.inputView).filter { h.shown(it) && it.contentDescription?.toString() in order }
            .sortedBy { h.box(it).left }.map { it.contentDescription.toString() }.toList()
        assertEquals(order, shown)
    }

    @Test
    @Uat("TB-03")
    fun undoAndRedo() {
        h.start()
        h.field.text.clear()
        h.service.currentInputConnection!!.commitText("你好", 1)
        h.idle()
        expand()
        h.tap(h.described(s(R.string.undo)))
        assertEquals("", h.field.text.toString())
        h.tap(h.described(s(R.string.redo)))
        assertEquals("你好", h.field.text.toString())
    }

    @Test
    @Uat("TB-06")
    fun editingPanelMovesAndSelects() {
        h.start()
        val text = "今天天气很好，我们去公园散步吧。"
        typed(text)
        editing()
        h.tap(h.described(s(R.string.move_cursor_to_start)))
        assertEquals(0, h.field.selectionStart)
        h.tap(button(s(R.string.select)))
        repeat(3) { h.tap(h.described(s(R.string.move_cursor_right))) }
        assertEquals("今天天", h.field.text.substring(h.field.selectionStart, h.field.selectionEnd))
        h.tap(button(h.service.getString(android.R.string.copy)))
        h.tap(h.described(s(R.string.move_cursor_to_end)))
        assertEquals(h.field.selectionStart, h.field.selectionEnd)
        assertEquals(text.length, h.field.selectionStart)
        h.tap(button(h.service.getString(android.R.string.paste)))
        assertEquals(text + "今天天", h.field.text.toString())
    }

    @Test
    @Uat("TB-07")
    fun editingPanelSelectAllCutBack() {
        h.start()
        typed("你好")
        editing()
        h.tap(button(h.service.getString(android.R.string.selectAll)))
        assertEquals(0 to 2, h.field.selectionStart to h.field.selectionEnd)
        h.tap(button(h.service.getString(android.R.string.cut)))
        assertEquals("", h.field.text.toString())
        h.tap(h.described(s(R.string.back_to_keyboard)))
        assertTrue(h.texts().toString(), "q" in h.texts())
    }

    @Test
    @Uat("TB-09")
    fun justCopiedOnTheBar() {
        h.start()
        h.copied("散步")
        h.start()
        h.tap(button("散步"))
        assertEquals("散步", h.field.text.toString())
    }

    @Test
    @Uat("TB-40")
    fun justCopiedGoneAfterThirtySeconds() {
        h.start()
        h.copied("散步")
        h.start()
        assertTrue(h.texts().toString(), "散步" in h.texts())
        h.after(31_000)
        h.relayout()
        assertFalse(h.texts().toString(), "散步" in h.texts())
    }

    @Test
    @Uat("TB-10")
    fun aFavoriteOutlivesTheLimit() {
        prefs.set(AppPrefs.getInstance().clipboard.clipboardHistoryLimit, 3)
        h.start()
        h.copied("公园")
        h.clipboard("公园")
        menu("公园", R.string.clipboard_favorite)
        h.tap(h.described(s(R.string.back_to_keyboard)))
        for (w in listOf("今天", "天气", "我们", "一起")) h.copied(w)
        h.clipboard("一起")
        // its copy in 最近 the oldest, gone with 今天
        h.waitFor("the limit kept") { h.entry("今天") == null && h.entry("公园") == null }
        assertEquals(listOf("天气", "我们", "一起"), listOf("今天", "天气", "我们", "一起").filter { h.entry(it) != null })
        h.tap(h.entry(s(R.string.clipboard_favorites))!!)
        h.waitFor("公园 in 收藏") { h.entry("公园") != null }
    }

    @Test
    @Uat("TB-44")
    fun aPieceOfAnEntryCommittedAlone() {
        h.start()
        h.copied("发到 li@x.com 看看")
        h.clipboard("发到 li@x.com 看看")
        menu("发到 li@x.com 看看", R.string.clipboard_split)
        h.waitFor("the pieces shown") { h.entry("x.com") != null }
        assertNotNull(h.entry("@"))
        assertNotNull(h.entry("li"))
        h.tap(h.described(s(R.string.back_to_clipboard)))
        h.waitFor("the list back") { h.entry("发到 li@x.com 看看") != null && h.entry("x.com") == null }
        menu("发到 li@x.com 看看", R.string.clipboard_split)
        h.waitFor("the pieces shown again") { h.entry("x.com") != null }
        assertFalse(h.entry(s(R.string.clipboard_split_commit))!!.isEnabled)
        h.tap(piece("x.com"))
        assertEquals("1", place("x.com"))
        assertEquals("", h.field.text.toString())
        h.tap(h.entry(s(R.string.clipboard_split_commit))!!)
        assertEquals("x.com", h.field.text.toString())
        h.waitFor("the keyboard back") { h.entry("li") == null }
    }

    @Test
    @Uat("TB-46")
    fun piecesPickedByTapsCommittedInTapOrder() {
        h.start()
        h.copied("发到 li@x.com 看看")
        h.clipboard("发到 li@x.com 看看")
        menu("发到 li@x.com 看看", R.string.clipboard_split)
        h.waitFor("the pieces shown") { h.entry("x.com") != null }
        h.tap(piece("x.com"))
        h.tap(piece("li"))
        h.tap(piece("@"))
        assertEquals(listOf("1", "2", "3"), listOf("x.com", "li", "@").map(::place))
        h.tap(piece("li"))
        assertEquals(listOf("1", null, "2"), listOf("x.com", "li", "@").map(::place))
        h.tap(piece("li"))
        assertEquals(listOf("1", "3", "2"), listOf("x.com", "li", "@").map(::place))
        h.tap(h.entry(s(R.string.clipboard_split_commit))!!)
        // x.com then @ are not neighbours and @ is no letter: nothing between; @ then li neither, nothing again
        assertEquals("x.com@li", h.field.text.toString())
        // x.com then li, not neighbours but both Latin, a space; li then @, neighbours, the text between (none)
        h.field.setText("")
        // the bar no longer offers the clip, let go when the toolbar was expanded to open it
        h.clipboard("发到 li@x.com 看看")
        menu("发到 li@x.com 看看", R.string.clipboard_split)
        h.waitFor("the pieces shown again") { h.entry("x.com") != null }
        h.tap(piece("li"))
        h.tap(h.entry(s(R.string.clipboard_split_reset))!!)
        assertEquals(listOf(null, null, null), listOf("x.com", "li", "@").map(::place))
        assertFalse(h.entry(s(R.string.clipboard_split_commit))!!.isEnabled)
        h.tap(piece("x.com"))
        h.tap(piece("li"))
        h.tap(piece("@"))
        h.tap(h.entry(s(R.string.clipboard_split_commit))!!)
        assertEquals("x.com li@", h.field.text.toString())
        h.waitFor("the keyboard back") { h.entry("li") == null && h.entry(s(R.string.clipboard_split_commit)) == null }
    }

    @Test
    @Uat("TB-11")
    fun editingAndDeletingAnEntry() {
        h.start()
        h.copied("公园")
        h.clipboard("公园")
        menu("公园", R.string.edit)
        val started = shadowOf(h.service).nextStartedActivity ?: shadowOf(RuntimeEnvironment.getApplication()).nextStartedActivity
        val edit = Robolectric.buildActivity(ClipboardEditActivity::class.java, started).setup().get()
        h.idle()
        val box = edit.findViewById<EditText>(R.id.clipboard_edit_text)
        h.waitFor("the entry read: ${started.extras?.keySet()}, ${box.text}") { box.text.toString() == "公园" }
        box.setText("公园门口")
        edit.findViewById<View>(R.id.clipboard_edit_ok).performClick()
        h.waitFor("saved") { h.entry("公园门口") != null }
        menu("公园门口", R.string.delete)
        // as long as the machine takes, not a fixed half second
        h.waitFor("deleted") { h.relayout(); h.entry("公园门口") == null }
    }

    private fun deleteAll(confirm: Boolean = true): String {
        val before = ShadowPopupMenu.getLatestPopupMenu()
        h.tap(h.described(s(R.string.delete_all_recent_description)))
        h.waitFor("the question") { ShadowPopupMenu.getLatestPopupMenu() !== before }
        val question = ShadowPopupMenu.getLatestPopupMenu().menu.getItem(0).title.toString()
        if (confirm) h.menuPick(h.service.getString(android.R.string.ok))
        h.after(500)
        h.relayout()
        return question
    }

    @Test
    @Uat("TB-33")
    fun clearingRecentAskedUndoneFavoritesStay() {
        h.start()
        h.copied("公园")
        h.clipboard("公园")
        menu("公园", R.string.clipboard_favorite)
        h.tap(h.described(s(R.string.back_to_keyboard)))
        h.copied("散步")
        h.clipboard("散步")
        assertEquals(s(R.string.delete_all_recent), deleteAll())
        h.waitFor("the notice") { h.notice() != null }
        // the list drops 散步 after the notice says so: else, still listed, it passes "back" below before the undo is in
        h.waitFor("散步 gone") { h.entry("散步") == null && h.entry("公园") == null }
        h.noticeTexts().let { assertTrue(it.toString(), h.service.resources.getString(R.string.num_items_deleted, 2) in it) }
        val undo = KeyboardHarness.all(h.notice()!!.contentView).filterIsInstance<TextView>().last { it.text.toString() == s(R.string.undo) }
        assertTrue(undo.performClick())
        h.waitFor("散步 back") { h.entry("散步") != null && h.entry("公园") != null }
        deleteAll()
        h.waitFor("empty") { h.entry("散步") == null && h.entry("公园") == null }
        h.tap(h.entry(s(R.string.clipboard_favorites))!!)
        h.waitFor("公园 in 收藏") { h.entry("公园") != null }
        assertFalse("no trash on 收藏", has(R.string.delete_all_recent_description))
    }

    private fun opened(entry: String?, description: Int? = null): Intent {
        expand()
        h.tap(h.described(s(R.string.status_area)))
        if (entry != null) h.tap(button(entry)) else h.tap(h.described(s(description!!)))
        return shadowOf(RuntimeEnvironment.getApplication()).nextStartedActivity ?: error("nothing opened")
    }

    private fun page(intent: Intent): String = SettingsHarness(intent = intent).use { st ->
        val nav = st.activity.supportFragmentManager.findFragmentById(R.id.nav_host_fragment) as NavHostFragment
        nav.navController.currentDestination?.route.orEmpty()
    }

    @Test
    @Uat("TB-18")
    fun theStatusAreasWaysIntoTheSettings() {
        h.start()
        val theme = opened(s(R.string.theme))
        page(theme).let { assertTrue(it, it.contains(SettingsRoute.Theme::class.qualifiedName!!.substringAfterLast('.'))) }
        h.start()
        val im = opened(s(R.string.input_method_options))
        page(im).let { assertTrue(it, it.contains("InputMethodConfig")) }
        h.start()
        val keys = opened(s(R.string.virtual_keyboard))
        page(keys).let { assertTrue(it, it.contains("Keys")) }
        h.start()
        val gear = opened(null, R.string.open_input_method_settings)
        assertEquals(MainActivity::class.java.name, gear.component?.className)
        assertNull(gear.getParcelableExtra<SettingsRoute>(MainActivity.EXTRA_SETTINGS_ROUTE))
    }

    private fun keyboardBox() = h.box(h.board)

    @Test
    @Uat("TB-20")
    fun oneHandedToASideAcrossAndBack() {
        prefs.setStyleDefault()
        val width = h.service.resources.displayMetrics.widthPixels
        h.start()
        expand()
        h.tap(h.described(s(R.string.status_area)))
        h.tap(button(s(R.string.one_handed)))
        h.start()
        val right = keyboardBox()
        assertTrue("$right", right.width() in (width * 0.7).toInt()..(width * 0.9).toInt() && right.right >= width - 2)
        assertTrue(h.box(h.bar).left >= right.left - 4)
        h.tap(h.described(s(R.string.split_dock_move_left)))
        val left = keyboardBox()
        assertTrue("$left", left.left <= 2)
        assertTrue(has(R.string.split_dock_move_right))
        h.tap(KeyboardHarness.all(h.inputView).first { h.shown(it) && it.contentDescription?.toString() == s(R.string.one_handed_exit) })
        assertTrue("${keyboardBox()}", keyboardBox().width() >= width - 2)
        expand()
        h.tap(h.described(s(R.string.status_area)))
        h.tap(button(s(R.string.one_handed)))
        h.start()
        assertTrue("${keyboardBox()}", keyboardBox().left <= 2 && keyboardBox().width() < width * 0.9)
        h.tap(h.key("n"))
        assertTrue(h.api.calls.toString(), h.api.calls.any { it.startsWith("sendKey(key=n") })
    }

    @Test
    @Uat("TB-21")
    fun oneHandedPanelsAsNarrow() {
        prefs.setStyle(KeyboardStyle.ONE_HANDED, side = OneHanded.Right)
        h.start()
        val kb = keyboardBox()
        h.tap(h.key("符"))
        assertEquals(kb, keyboardBox())
        h.tap(h.key(s(R.string.picker_back)))
        h.tap(h.described(s(R.string.a11y_key_emoji)))
        assertEquals(kb, keyboardBox())
        h.tap(h.key(s(R.string.picker_back)))
        h.copied("公园")
        h.clipboard("公园")
        assertEquals(kb, keyboardBox())
    }

    @Test
    @Uat("TB-25")
    fun aSumsResultOnTheBar() {
        harness = KeyboardHarness(im = KeyboardHarness.ENGLISH)
        h.start()
        typed("3+")
        // English passes keys on as they are
        h.emit(HostEvent.Commit("3", -1))
        button("6")
        fun six() = KeyboardHarness.all(h.inputView).firstOrNull { h.shown(it) && it is TextView && it.text == "6" }
        h.emit(HostEvent.Commit(" ", -1))
        assertEquals("a space typed, never the result", "3+3 ", h.field.text.toString())
        assertNull("gone after the space", six())
        h.tap(h.keyWithId(R.id.button_backspace)!!)
        h.emit(HostEvent.Key(FcitxKeyMapping.FcitxKey_BackSpace, KeyStates.Virtual.states.toInt(), 0, false, 0))
        h.idle()
        assertEquals("3+3", h.field.text.toString())
        button("6")
        h.emit(HostEvent.Key(FcitxKeyMapping.FcitxKey_Return, KeyStates.Virtual.states.toInt(), 0, false, 0))
        h.idle()
        assertFalse("Enter does what it does, never types the result: ${h.field.text}", h.field.text.contains('6'))
        typed("3+34")
        assertNull("3+34 is no sum without its =", six())
        h.tap(h.keyWithId(R.id.button_backspace)!!)
        h.emit(HostEvent.Key(FcitxKeyMapping.FcitxKey_BackSpace, KeyStates.Virtual.states.toInt(), 0, false, 0))
        h.idle()
        assertEquals("3+3", h.field.text.toString())
        h.tap(button("3+3=6"))
        assertEquals("3+3=6", h.field.text.toString())
        assertNull("gone once typed", KeyboardHarness.all(h.inputView).firstOrNull { h.shown(it) && it is TextView && it.text == "6" })
        typed("12*3.5")
        h.emit(HostEvent.Commit("=", -1))
        button("42")
        h.tap(button("12*3.5=42"))
        assertEquals("12*3.5=42", h.field.text.toString())
    }

    // without the `=`, what may be a date, a time, a phone number, a range or an id offers nothing; with it, it does
    @Test
    @Uat("TB-97")
    fun aDateOrAPhoneNumberOffersNoSumWithoutItsEquals() {
        harness = KeyboardHarness(im = KeyboardHarness.ENGLISH)
        h.start()
        fun shown() = KeyboardHarness.all(h.inputView).filter { h.shown(it) && it is TextView && it.text.contains('=') }.toList()
        for (text in listOf("2024-12-1", "12/1", "138-0013-800", "3-", "007+", "A12*", "12.18-12.2", "1.5-", "50%-6", "3·1", "1920*108", "10:30+")) {
            typed(text)
            h.emit(HostEvent.Commit("8", -1))
            assertEquals(text, emptyList<View>(), shown())
        }
        typed("2024-12-18")
        h.emit(HostEvent.Commit("=", -1))
        h.tap(button("1994"))
        assertEquals("1994", h.field.text.toString())
    }

    // a copy's suggestion under a sum's result: the toolbar expanded by hand keeps it, offered once the result goes
    @Test
    fun aClipUnderASumsResultOutlivesTheToolbarExpanded() {
        harness = KeyboardHarness(im = KeyboardHarness.ENGLISH)
        h.start()
        h.copied("公园")
        fun offered() = KeyboardHarness.all(h.inputView).any { h.shown(it) && it is TextView && it.text == "公园" }
        h.waitFor("公园 offered") { offered() }
        typed("12*3")
        h.emit(HostEvent.Commit("=", -1))
        button("12*3=36")
        assertFalse("under the result", offered())
        h.tap(h.described(s(R.string.expand_toolbar)))
        h.relayout()
        h.field.setSelection(0)
        h.idle()
        h.relayout()
        assertTrue("offered again: ${h.texts()}", offered())
    }

    @Test
    @Uat("TB-28")
    fun copyingNothingLeavesTheCursor() {
        h.start()
        typed("今天天气很好")
        editing()
        h.tap(h.described(s(R.string.move_cursor_to_start)))
        val select = button(s(R.string.select))
        h.tap(select)
        h.tap(button(h.service.getString(android.R.string.copy)))
        assertEquals(0 to 0, h.field.selectionStart to h.field.selectionEnd)
        // nothing copied, nothing done: 选择 stays on as it shows, → selects
        h.noticeTexts().let { assertTrue(it.toString(), s(R.string.nothing_to_copy) in it) }
        assertTrue(select.isActivated)
        h.tap(h.described(s(R.string.move_cursor_right)))
        assertEquals(0 to 1, h.field.selectionStart to h.field.selectionEnd)
    }

    @Test
    @Uat("TB-30")
    fun copyAndCutSaidNothingToCopySaid() {
        h.start()
        typed("今天天气很好")
        editing()
        h.tap(button(h.service.getString(android.R.string.selectAll)))
        h.tap(button(h.service.getString(android.R.string.copy)))
        h.noticeTexts().let { assertTrue(it.toString(), s(R.string.text_copied) in it) }
        h.tap(button(h.service.getString(android.R.string.selectAll)))
        h.tap(button(h.service.getString(android.R.string.cut)))
        h.noticeTexts().let { assertTrue(it.toString(), s(R.string.text_cut) in it) }
        h.after(3000)
        assertNull(h.notice())
        h.tap(button(h.service.getString(android.R.string.copy)))
        h.noticeTexts().let { assertTrue(it.toString(), s(R.string.nothing_to_copy) in it) }
    }

    @Test
    @Uat("TB-31")
    fun pasteStaysInTheClipboardWhenSoSet() {
        prefs.set(AppPrefs.getInstance().clipboard.clipboardReturnAfterPaste, false)
        h.start()
        h.copied("公园")
        h.clipboard("公园")
        h.tap(h.entry("公园")!!)
        assertEquals("公园", h.field.text.toString())
        h.tap(h.entry("公园")!!)
        assertEquals("公园公园", h.field.text.toString())
    }

    // the list goes on filling as the test runs, not a snapshot
    private fun startRecordingHides(): List<Int> = HideRecordingShadow.hides.also { it.clear() }

    private fun hiddenThenTappedAgain() {
        h.service.hideWindow()
        h.idle()
        h.start()
    }

    @Test
    @Uat("TB-04")
    fun theHideButtonPutsTheKeyboardAway() {
        h.start()
        val asked = startRecordingHides()
        h.tap(h.described(s(R.string.hide_keyboard)))
        assertEquals(asked.toString(), 1, asked.size)
        hiddenThenTappedAgain()
        assertTrue(h.texts().toString(), h.keysLabelled("q").isNotEmpty() && has(R.string.hide_keyboard))
    }

    private fun candidates(vararg words: String) {
        h.api.candidates = Array(words.size) { CandidateWord("", words[it], "") }
        h.emit(HostEvent.Candidates(words.size, h.api.candidates.toList()))
    }

    @Test
    @Uat("TB-29")
    fun holdingTheCandidatesExpandButtonHides() {
        h.start()
        val asked = startRecordingHides()
        candidates(*Array(60) { "字$it" })
        h.longPress(h.described(s(R.string.expand_candidates_list)))
        assertEquals(asked.toString(), 1, asked.size)
        assertFalse(h.texts(h.inputView).toString(), "字20" in h.texts(h.inputView) || has(R.string.hide_candidates_list))
        hiddenThenTappedAgain()
        candidates()
        h.service.currentInputConnection!!.commitText("你", 1)
        candidates(*Array(60) { "联$it" })
        h.tap(h.described(s(R.string.expand_candidates_list)))
        assertTrue(h.texts(h.inputView).toString(), "联20" in h.texts(h.inputView))
        h.tap(h.described(s(R.string.hide_candidates_list)))
        h.after(1000)
        assertFalse(h.texts(h.inputView).toString(), "联20" in h.texts(h.inputView))
        h.longPress(h.described(s(R.string.expand_candidates_list)))
        assertEquals(asked.toString(), 2, asked.size)
        assertFalse(has(R.string.hide_candidates_list))
    }

    private fun barButtons(): List<String> {
        val names = ToolbarButton.entries.map { s(ToolbarButtonLooks.of(it).label) }.toSet() +
            listOf(R.string.status_simplified, R.string.status_traditional, R.string.learning_habits_on).map(::s)
        return KeyboardHarness.all(h.bar).filter { h.shown(it) && it.contentDescription?.toString() in names }
            .sortedBy { h.box(it).left }.map { it.contentDescription.toString() }.toList()
    }

    private fun lit(description: Int) = (h.described(s(description)) as ToolButton).iconTint == h.inputView.theme.accentKeyBackgroundColor

    private val toolbarButtons get() = AppPrefs.getInstance().internal.toolbarButtons

    private val everywhere = ToolbarConfig.Situation(voice = true, tradSimp = false, oneHanded = true, keyboards = true)

    private fun DynamicListAdapter<ToolbarConfig.Item>.indexOf(button: ToolbarButton) =
        entries.indexOfFirst { it is ToolbarConfig.Item.Button && it.button == button }

    private fun page(st: SettingsHarness): DynamicListAdapter<ToolbarConfig.Item> {
        st.open(SettingsRoute.ToolbarButtons)
        val rows = KeyboardHarness.all(st.activity.window.decorView).filterIsInstance<RecyclerView>().first().adapter as ConcatAdapter
        @Suppress("UNCHECKED_CAST")
        return rows.adapters.single { it is DynamicListAdapter<*> } as DynamicListAdapter<ToolbarConfig.Item>
    }

    // the whole list on the screen at once, none scrolled out of reach
    @Test
    @Uat("TB-42", "TB-68")
    @Config(qualifiers = "+h2000dp")
    fun theToolbarButtonsPageSetsTheBar() {
        prefs.set(toolbarButtons, "")
        SettingsHarness().use { st ->
            val adapter = page(st)
            val list = KeyboardHarness.all(st.activity.window.decorView).filterIsInstance<RecyclerView>().first()
            fun row(name: String): View = KeyboardHarness.all(list).first { it is TextView && it.text.toString() == name }.parent as View
            fun check(name: String) {
                KeyboardHarness.all(row(name)).filterIsInstance<CheckBox>().first { it.isShown }.performClick()
                st.idle()
            }
            assertTrue(st.texts().containsAll(listOf(st.s(R.string.undo), st.s(R.string.theme)) + listOf(R.string.toolbar_section_left, R.string.toolbar_section_toolbar, R.string.toolbar_section_right).map(st::s)))
            assertFalse(st.texts().contains(st.s(R.string.status_area)))
            check(st.s(R.string.undo))
            check(st.s(R.string.theme))
            check(st.s(R.string.quick_phrases))
            val divider = adapter.entries.indexOf(ToolbarConfig.Item.Section(ToolbarConfig.Place.Right))
            adapter.drag(adapter.indexOf(ToolbarButton.Theme), divider)
            st.idle()
        }
        assertEquals(
            ToolbarConfig.Layout(
                listOf(ToolbarButton.Redo, ToolbarButton.CursorMove, ToolbarButton.Clipboard, ToolbarButton.Globe, ToolbarButton.QuickPhrase, ToolbarButton.More),
                listOf(ToolbarButton.Theme, ToolbarButton.Emoji, ToolbarButton.Handwriting, ToolbarButton.Voice, ToolbarButton.Hide)
            ),
            RustBarRules.toolbar(toolbarButtons.getValue(), everywhere)
        )
        h.start()
        val pinned = listOf(R.string.theme, R.string.a11y_key_emoji, R.string.handwriting, R.string.voice_input, R.string.hide_keyboard)
        assertEquals(pinned.map(::s), barButtons())
        expand()
        assertEquals((listOf(R.string.redo, R.string.text_editing, R.string.clipboard, R.string.status_area) + pinned).map(::s), barButtons())
        // the globe, put in for a bar arranged before it, and 快速输入 have no room: ⋯'s first, in order
        assertEquals(listOf(R.string.toolbar_globe, R.string.quick_phrases).map(::s), ToolbarSpacingUatTest.openMore(h).take(2))
    }

    @Test
    @Uat("TB-42")
    fun theToolbarButtonsPageResetsAndKeepsTheVoice() {
        prefs.set(toolbarButtons, "undo,|,voice,emoji,hide")
        SettingsHarness().use { st ->
            val adapter = page(st)
            assertTrue(adapter.entries.any { it is ToolbarConfig.Item.Button && it.button == ToolbarButton.Voice })
            val emoji = adapter.indexOf(ToolbarButton.Emoji)
            adapter.drag(emoji, emoji + 1)
            st.idle()
            val pinned = RustBarRules.toolbar(toolbarButtons.getValue(), everywhere).pinned
            assertEquals(listOf(ToolbarButton.Voice, ToolbarButton.Hide, ToolbarButton.Emoji), pinned)
            (st.page as ToolbarButtonsFragment).reset()
            st.idle()
            for (b in listOf(ToolbarButton.Emoji, ToolbarButton.Handwriting, ToolbarButton.Hide)) {
                adapter.drag(adapter.indexOf(b), adapter.entries.indexOf(ToolbarConfig.Item.Section(ToolbarConfig.Place.Right)))
                st.idle()
            }
            val moved = RustBarRules.toolbar(toolbarButtons.getValue(), everywhere)
            assertEquals(listOf(ToolbarButton.Voice), moved.pinned)
            (st.page as ToolbarButtonsFragment).reset()
            st.idle()
            assertEquals("", toolbarButtons.getValue())
            assertEquals(RustBarRules.toolbarConfig("").items, adapter.entries)
        }
    }

    @Test
    @Uat("TB-43")
    fun thePanelsOthersOnTheBar() {
        prefs.set(toolbarButtons, "theme,input_method_settings,clear_recent,|,floating,one_handed,hide")
        prefs.setStyleDefault()
        h.start()
        expand()
        h.tap(h.described(s(R.string.theme)))
        assertNotNull(shadowOf(RuntimeEnvironment.getApplication()).nextStartedActivity)
        h.tap(h.described(s(R.string.input_method_options)))
        assertNotNull(shadowOf(RuntimeEnvironment.getApplication()).nextStartedActivity)
        val before = ShadowPopupMenu.getLatestPopupMenu()
        h.tap(h.described(s(R.string.learning_clear_recent)))
        assertTrue(ShadowPopupMenu.getLatestPopupMenu() !== before)
        assertEquals(s(R.string.learning_span_ten_minutes), ShadowPopupMenu.getLatestPopupMenu().menu.getItem(0).title.toString())
        assertFalse(lit(R.string.floating_keyboard))
        val spans = ShadowPopupMenu.getLatestPopupMenu()
        assertTrue(shadowOf(spans).isShowing)
        // the input view made anew for it: the spans gone with the old one
        h.tap(h.described(s(R.string.floating_keyboard)))
        assertEquals(KeyboardStyle.FLOATING, TestStyles.stored(landscape = false))
        h.after(500)
        assertFalse(shadowOf(spans).isShowing)
    }

    @Test
    @Uat("TB-43")
    fun floatingTheBarFitsAndHasNoOneHanded() {
        // more at the right than a floating bar holds at a button's width: all there, narrower, none over the menu key
        prefs.set(toolbarButtons, "undo,|,emoji,voice,hide,theme,floating,one_handed,habits,clear_recent,input_method_settings,redo")
        prefs.setStyle(KeyboardStyle.FLOATING)
        h.start()
        h.relayout()
        val menu = h.box(h.described(s(R.string.expand_toolbar)))
        val bar = h.box(h.bar)
        val right = barButtons()
        assertEquals(right.toString(), 9, right.size)
        for (name in right) {
            val b = h.box(h.described(name))
            assertTrue("$name $b over the menu key $menu", b.left >= menu.right && b.right <= bar.right)
        }
        assertFalse(s(R.string.one_handed) in right)
        expand()
        assertTrue(lit(R.string.floating_keyboard))
        val all = barButtons()
        assertTrue(all.toString(), s(R.string.status_area) in all && s(R.string.input_method_options) in all)
        assertFalse(all.toString(), s(R.string.one_handed) in all)
    }
}
