/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.content.ClipData
import android.os.PersistableBundle
import android.text.InputType
import android.view.View
import android.view.ViewConfiguration
import android.view.inputmethod.EditorInfo
import android.widget.CheckedTextView
import android.widget.TextView
import androidx.core.view.accessibility.AccessibilityNodeInfoCompat
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.core.FcitxKeyMapping
import org.fcitx.fcitx5.android.core.KeyStates
import org.fcitx.fcitx5.android.data.clipboard.ClipboardManager
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.syllable
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.SceneShownKey
import org.fcitx.fcitx5.android.input.clipboard.ClipboardSearchUi
import org.fcitx.fcitx5.android.input.clipboard.ClipboardWindow
import org.fcitx.fcitx5.android.input.menuTitles
import org.fcitx.fcitx5.android.input.menuPopup
import org.fcitx.fcitx5.android.input.inLandscape
import org.fcitx.fcitx5.android.input.keyboard.KeyboardStyle
import org.fcitx.fcitx5.android.input.keyboard.OneHanded
import org.fcitx.fcitx5.android.input.onClipboard
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlot
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlots
import org.fcitx.fcitx5.android.scene.keys.KeyId
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** The clipboard panel's lock (a paste stays in the panel) and its search by letters over both pages. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class ClipboardSearchUatTest {

    private val h = KeyboardHarness()

    @get:Rule
    val prefs = PrefsRule()

    @After
    fun close() {
        h.close()
        // in memory, as the keys' session: not carried into the next test
        ClipboardWindow.inputFinished()
    }

    private fun s(id: Int) = h.service.getString(id)

    private val lock get() = h.described(s(R.string.clipboard_lock))

    private val unlock get() = h.described(s(R.string.clipboard_unlock))

    private fun lockShown() = KeyboardHarness.all(h.inputView).any { h.shown(it) && it.contentDescription?.toString() in setOf(s(R.string.clipboard_lock), s(R.string.clipboard_unlock)) }

    // the panel's bar gone
    private fun enterShown() = KeyboardHarness.all(h.inputView).any { h.shown(it) && it.contentDescription?.toString() == s(R.string.clipboard_new_line) }

    private fun onKeys() = KeyboardHarness.all(h.inputView).none { h.shown(it) && it.contentDescription?.toString() == s(R.string.clipboard_search) }

    private fun search() = KeyboardHarness.find<ClipboardSearchUi>(h.inputView)

    private fun searching() = search()?.let { h.shown(it) } == true

    private fun openSearch() {
        h.tap(h.described(s(R.string.clipboard_search)))
        h.relayout()
    }

    private fun type(letters: String) = letters.forEach { h.tap(h.key(it.toString())) }

    private fun results(): List<String> = search()!!.let { ui ->
        KeyboardHarness.all(ui).filterIsInstance<TextView>().filter { it.hasOnClickListeners() }.map { it.text.toString() }.toList()
    }

    private fun found(what: String, wanted: List<String>) = h.waitFor("$what: $wanted") { results() == wanted }

    private fun result(text: String): View = KeyboardHarness.all(search()!!).filterIsInstance<TextView>().first { it.hasOnClickListeners() && it.text.toString() == text }

    // the engine's readings of the characters used here: the fake host reads none
    private fun readings() {
        h.api.charSyllables = mapOf(
            '公' to "gong", '园' to "yuan", '散' to "san", '步' to "bu", '北' to "bei", '京' to "jing", '行' to "xing",
        ).entries.associate { (c, s) -> c.code to intArrayOf(syllable(s)) } + ('行'.code to intArrayOf(syllable("xing"), syllable("hang")))
    }

    private fun favorite(text: String) {
        h.entry(text)!!.performLongClick()
        h.idle()
        h.menuPick(s(R.string.clipboard_favorite))
        h.waitFor("$text a favourite") { ClipboardManager.favoriteCount > 0 }
    }

    @Test
    @Uat("KB-511")
    fun theWordBeforeInTheSearchIsItsQuery() {
        val slots = SwipeSlots.Default.with("fn/backspace", up = true, SwipeSlot.Command(KeyCommand.DeleteWord))
        prefs.set(AppPrefs.getInstance().internal.keySwipes, slots.serialize())
        prefs.setWays(up = true, down = true)
        readings()
        h.start(prefill = { it.setText("two words"); it.setSelection(9) })
        h.copied("公园")
        h.clipboard("公园")
        openSearch()
        type("gy")
        found("gy", listOf("公园"))
        val backspace = h.keys(search()!!.keyboard).filterIsInstance<SceneShownKey>().single { k -> k.node.shortcut?.let { KeyId.of(it).name } == "fn/backspace" }
        h.swipe(backspace, 0f, -backspace.height * 1.3f)
        found("nothing searched for", emptyList())
        assertEquals("two words", h.field.text.toString())
    }

    @Test
    @Uat("KB-512")
    fun aNewLineInTheSearchIsNobodys() {
        prefs.set(AppPrefs.getInstance().internal.keySwipes, SwipeSlots.Default.with("fn/backspace", up = true, SwipeSlot.Command(KeyCommand.NewLine)).serialize())
        prefs.setWays(up = true, down = true)
        readings()
        h.start(inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_MULTI_LINE, prefill = { it.setText("two words"); it.setSelection(9) })
        h.copied("公园")
        h.clipboard("公园")
        openSearch()
        type("gy")
        val backspace = h.keys(search()!!.keyboard).filterIsInstance<SceneShownKey>().single { k -> k.node.shortcut?.let { KeyId.of(it).name } == "fn/backspace" }
        h.swipe(backspace, 0f, -backspace.height * 1.3f)
        h.idle()
        found("gy", listOf("公园"))
        assertEquals("two words", h.field.text.toString())
    }

    @Test
    @Uat("TB-77", "TB-85")
    fun lockedSeveralPasteInARowUnlockedATapGoesBack() {
        h.start()
        h.copied("甲")
        h.copied("乙")
        h.clipboard("乙")
        assertTrue("an open lock while a paste goes back", h.shown(lock))
        h.capture("ClipboardSearchUatTest/unlocked")
        h.tap(lock)
        h.capture("ClipboardSearchUatTest/locked")
        h.tap(h.entry("乙")!!)
        h.tap(h.entry("甲")!!)
        assertEquals("乙甲", h.field.text.toString())
        assertTrue("still on the panel", h.entry("甲") != null)
        h.tap(unlock)
        h.tap(h.entry("甲")!!)
        assertEquals("乙甲甲", h.field.text.toString())
        assertTrue("back on the keys", onKeys())
    }

    @Test
    @Uat("TB-352")
    fun lockedTheEnterKeyPutsPastesOnLinesOfTheirOwn() {
        h.start(inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_MULTI_LINE, imeOptions = EditorInfo.IME_ACTION_SEND)
        h.copied("甲")
        h.copied("乙")
        h.clipboard("乙")
        assertFalse("no ⏎ while a paste goes back", enterShown())
        h.tap(lock)
        assertTrue("⏎ once locked", enterShown())
        h.capture("ClipboardSearchUatTest/enter")
        h.tap(h.entry("乙")!!)
        h.tap(h.described(s(R.string.clipboard_new_line)))
        h.tap(h.entry("甲")!!)
        // a new line, not the field's 发送
        assertEquals("乙\n甲", h.field.text.toString())
        h.tap(unlock)
        assertFalse("gone once unlocked", enterShown())
    }

    @Test
    @Uat("TB-352")
    fun aFieldOfOneLinesEnterKeyIsReturn() {
        h.start(inputType = InputType.TYPE_CLASS_TEXT, imeOptions = EditorInfo.IME_ACTION_SEARCH)
        val done = mutableListOf<Int>()
        h.field.setOnEditorActionListener { _, action, _ -> done += action; true }
        h.copied("甲")
        h.clipboard("甲")
        h.tap(lock)
        assertTrue("locked, in every field", enterShown())
        h.tap(h.described(s(R.string.clipboard_new_line)))
        // long-press Return's 换行 there: Return, which the engine gives back and the service runs as the field's search
        assertTrue(h.api.calls.toString(), h.api.calls.any { it.startsWith("sendKey") && "sym=${FcitxKeyMapping.FcitxKey_Return}," in it })
        h.emit(HostEvent.Key(FcitxKeyMapping.FcitxKey_Return, KeyStates.Virtual.states.toInt(), 0, false, 0))
        assertEquals(listOf(EditorInfo.IME_ACTION_SEARCH), done)
        assertFalse(h.field.text.contains("\n"))
    }

    @Test
    @Uat("TB-78")
    fun theLockLastsWhileTheKeysAreUpAndOpensAgainUnlockedOnceHidden() {
        h.start()
        h.copied("甲")
        h.clipboard("甲")
        h.tap(lock)
        h.tap(h.described(s(R.string.back_to_keyboard)))
        h.clipboard("甲")
        val keptOnReopen = h.shown(unlock)
        h.hide()
        h.restart()
        h.clipboard("甲")
        val afterHidden = h.shown(lock)
        h.tap(lock)
        h.tap(h.described(s(R.string.back_to_keyboard)))
        h.another()
        h.clipboard("甲")
        val anotherField = h.shown(lock)
        h.tap(lock)
        h.tap(h.described(s(R.string.back_to_keyboard)))
        // as the service does once a hardware keyboard takes over: the keys out of view without finishing
        h.inputView.keyboardHidden()
        h.clipboard("甲")
        assertRows(
            "kept as the panel is opened again" to { assertTrue(keptOnReopen) },
            "the keys hidden: unlocked" to { assertTrue(afterHidden) },
            "another field: unlocked" to { assertTrue(anotherField) },
            "a hardware keyboard took over: unlocked" to { assertTrue(h.shown(lock)) },
        )
    }

    @Test
    @Uat("TB-79")
    fun noLockWith粘贴后回到键盘Off() {
        prefs.set(AppPrefs.getInstance().clipboard.clipboardReturnAfterPaste, false)
        h.start()
        h.copied("甲")
        h.clipboard("甲")
        assertFalse(lockShown())
        h.tap(h.entry("甲")!!)
        assertTrue("stays, as before", h.entry("甲") != null)
    }

    @Test
    @Uat("TB-80", "TB-85")
    fun aSearchByPinyinFindsInBothPagesAndATapPastesAndGoesBack() {
        h.start()
        readings()
        h.copied("去公园散步")
        h.copied("北京")
        h.copied("my Gmail")
        h.copied("散会")
        h.clipboard("北京")
        favorite("北京")
        openSearch()
        assertTrue(searching())
        assertFalse("no trash over a search", KeyboardHarness.all(h.inputView).any { h.shown(it) && it.contentDescription == s(R.string.delete_all_recent_description) })
        type("gy")
        found("initials", listOf("去公园散步"))
        h.capture("ClipboardSearchUatTest/search_gy")
        h.tap(h.keyNamed("backspace"))
        h.tap(h.keyNamed("backspace"))
        type("bj")
        found("a favourite, starred", listOf("北京"))
        val starred = result("北京").contentDescription?.toString()
        h.tap(h.keyNamed("backspace"))
        h.tap(h.keyNamed("backspace"))
        type("gmail")
        found("Latin letters as written", listOf("my Gmail"))
        h.tap(result("my Gmail"))
        assertRows(
            "a favourite said so" to { assertEquals(s(R.string.clipboard_search_favorite).format("北京"), starred) },
            "pasted" to { assertEquals("my Gmail", h.field.text.toString()) },
            "back on the keys" to { assertTrue(onKeys()) },
        )
    }

    @Test
    @Uat("TB-81", "TB-85")
    fun nothingFoundSaidBackspaceOnAnEmptyQueryDeletesInTheField返回Closes() {
        h.start()
        readings()
        h.copied("公园")
        h.clipboard("公园")
        openSearch()
        type("zz")
        // the second z's search ends after the first's "none found"
        h.waitFor("none found for zz") { KeyboardHarness.all(search()!!).any { it.contentDescription?.contains("zz") == true } }
        val said = KeyboardHarness.all(search()!!).first { it.contentDescription?.contains("zz") == true }.contentDescription.toString()
        h.capture("ClipboardSearchUatTest/search_none")
        fun backspacesSent() = h.api.calls.count { "sym=65288," in it && "up=false" in it }
        val before = backspacesSent()
        repeat(3) { h.tap(h.keyNamed("backspace")) }
        // the fake host deletes nothing: the key sent on is what the field gets
        val sent = backspacesSent() - before
        h.tap(h.keyNamed("back"))
        assertRows(
            "the count said" to { assertEquals(s(R.string.clipboard_search_found).format("zz", 0), said) },
            "two letters taken, then one ⌫ sent to the field" to { assertEquals(1, sent) },
            "返回: the list again" to { assertFalse(searching()); assertTrue(h.entry("公园") != null) },
        )
    }

    private fun menuItems(entry: View): List<String> {
        entry.performLongClick()
        h.idle()
        h.menuUp()
        return h.menuTitles().also { h.inputView.dismissMenu() }
    }

    private fun menu(entry: View, item: Int) {
        assertTrue("a menu by a long press", entry.performLongClick())
        h.idle()
        h.menuPick(s(item))
    }

    private fun starred(text: String) = results().contains(text) && result(text).contentDescription?.toString() == s(R.string.clipboard_search_favorite).format(text)

    // a screen reader's
    private fun offered(text: String): List<String> =
        AccessibilityNodeInfoCompat.wrap(result(text).createAccessibilityNodeInfo()).actionList.mapNotNull { it.label?.toString() }

    // the fake clock held, or the notice could lapse unseen
    private fun said(text: String) = h.waitFor("said $text") { h.notice()?.let { text in h.texts(it.contentView) } == true }

    private fun undo() {
        assertTrue(KeyboardHarness.all(h.notice()!!.contentView).filterIsInstance<TextView>().last { it.text.toString() == s(R.string.undo) }.performClick())
        h.idle()
    }

    private fun tab(page: Int) = h.entry(s(page))!!

    // 最近's own entry of that text is in no folder
    @Test
    @Uat("TB-440")
    fun aResultMovesItsFavouriteAndTheSearchStays() {
        // else 收藏's own notice is up first
        prefs.set(AppPrefs.getInstance().internal.clipboardPinsMovedTold, true)
        h.start()
        readings()
        h.copied("公园")
        onClipboard {
            for (name in listOf("上班", "在家")) ClipboardManager.newFolder(name)
            ClipboardManager.favoriteTo(ClipboardManager.lastEntry!!.id, "上班")
        }
        h.clipboard("公园")
        openSearch()
        type("g")
        h.waitFor("starred") { starred("公园") }
        assertTrue(result("公园").performLongClick())
        h.idle()
        val first = h.menuTitles()
        h.menuPick(s(R.string.clipboard_move_to) + " ▸")
        val ticked = h.menuPopup()!!.listView!!.let { list -> (0 until list.childCount).map { list.getChildAt(it) }.filter { it is CheckedTextView && it.isChecked }.map { (it as TextView).text.toString() } }
        h.menuPick("在家")
        said(s(R.string.clipboard_moved_to).format("在家"))
        val shelf = onClipboard { ClipboardManager.shelf() }
        assertEquals(listOf(R.string.clipboard_unfavorite, R.string.clipboard_move_to).map(::s), first.take(2).map { it.removeSuffix(" ▸") })
        assertEquals(listOf("上班"), ticked)
        assertEquals(listOf("在家"), shelf.of.values.toList())
        h.waitFor("the search as it was") { starred("公园") && results().size == 1 }
    }

    @Test
    @Uat("TB-379")
    fun aResultsMenuIsItsCardsAndTheSearchStaysUpToDate() {
        h.start()
        readings()
        h.copied("公司")
        h.copied("公园")
        h.clipboard("公园")
        val card = menuItems(h.entry("公园")!!)
        openSearch()
        type("g")
        found("both", listOf("公园", "公司"))
        val plain = menuItems(result("公园"))
        menu(result("公园"), R.string.clipboard_favorite)
        said(s(R.string.clipboard_favorited))
        h.waitFor("starred") { starred("公园") }
        val afterFavorite = results()
        val star = menuItems(result("公园"))
        h.capture("ClipboardSearchUatTest/search_starred")
        menu(result("公园"), R.string.clipboard_unfavorite)
        said(s(R.string.clipboard_unfavorited))
        h.waitFor("the star gone") { results().size == 2 && !starred("公园") }
        val unstarred = offered("公园")
        undo()
        h.waitFor("the star back") { starred("公园") }
        menu(result("公司"), R.string.delete)
        said(h.service.resources.getString(R.string.num_items_deleted, 1))
        found("the deleted one gone", listOf("公园"))
        undo()
        found("back in its place", listOf("公园", "公司"))
        // its copy on 最近 deleted: the favourite is found, with its own page's menu
        menu(result("公园"), R.string.delete)
        h.waitFor("the favourite alone") { results() == listOf("公司", "公园") && starred("公园") }
        val favorite = menuItems(result("公园"))
        fun list(vararg ids: Int) = ids.map(::s)
        assertRows(
            "a card's menu" to { assertEquals(card, plain) },
            "in its place with the letters typed" to { assertEquals(listOf("公园", "公司"), afterFavorite) },
            "starred: 取消收藏 for 收藏, the rest as on 最近" to {
                val instead = listOf(R.string.clipboard_favorite to R.string.clipboard_unfavorite, R.string.clipboard_favorite_to to R.string.clipboard_move_to)
                assertEquals(card.map { line -> instead.fold(line) { was, (of, now) -> if (was.removeSuffix(" ▸") == s(of)) was.replace(s(of), s(now)) else was } }, star)
            },
            "the favourite itself: no 删除, the only one nowhere to move" to {
                assertEquals(
                    list(R.string.clipboard_unfavorite, R.string.clipboard_move_to, R.string.clipboard_split, R.string.edit, R.string.clipboard_save_quick_phrase, R.string.share),
                    favorite.map { it.removeSuffix(" ▸") },
                )
            },
            "unstarred in its place, read out as it is now" to {
                assertTrue(unstarred.toString(), s(R.string.clipboard_favorite) in unstarred && s(R.string.clipboard_unfavorite) !in unstarred)
            },
            "still searching" to { assertTrue(searching()) },
            "nothing typed in the field" to { assertEquals("", h.field.text.toString()) },
        )
    }

    @Test
    @Uat("TB-379")
    fun aFavouriteFoundMovesFirstAndItsPiecesComeBackToTheListsPage() {
        h.start()
        readings()
        h.copied("公园")
        h.copied("公司")
        h.clipboard("公司")
        favorite("公司")
        h.entry("公园")!!.performLongClick()
        h.idle()
        h.menuPick(s(R.string.clipboard_favorite))
        h.waitFor("both favourites") { ClipboardManager.favoriteCount == 2 }
        h.tap(tab(R.string.clipboard_favorites))
        openSearch()
        type("g")
        found("as 收藏 lists them", listOf("公园", "公司"))
        val (first, second) = menuItems(result("公园")) to menuItems(result("公司"))
        menu(result("公司"), R.string.clipboard_move_first)
        found("moved first", listOf("公司", "公园"))
        val offered = offered("公园")
        menu(result("公司"), R.string.clipboard_split)
        h.relayout()
        val split = !searching() && h.entry(s(R.string.clipboard_split_commit)) != null
        h.tap(h.described(s(R.string.back_to_clipboard)))
        h.waitFor("收藏 again") { h.entry("公园") != null }
        assertRows(
            "the first has nowhere to move" to { assertFalse(s(R.string.clipboard_move_first) in first) },
            "the second has" to { assertTrue(s(R.string.clipboard_move_first) in second) },
            "read out as a card's" to {
                assertTrue(offered.toString(), offered.containsAll(listOf(R.string.clipboard_unfavorite, R.string.clipboard_move_first).map(::s)))
            },
            "切词 in the panel's place" to { assertTrue(split) },
            "back on the page it was opened from, the search closed" to { assertFalse(searching()); assertTrue(tab(R.string.clipboard_favorites).isSelected) },
        )
    }

    // 公园 (a favourite too) and 公司 found, then cleaned up on 最近 by the limit as another app copies
    private fun foundThenCleanedUp() {
        prefs.set(AppPrefs.getInstance().clipboard.clipboardHistoryLimit, 2)
        h.start()
        readings()
        h.copied("公司")
        h.copied("公园")
        h.clipboard("公园")
        menu(h.entry("公园")!!, R.string.clipboard_favorite)
        said(s(R.string.clipboard_favorited))
        openSearch()
        type("g")
        found("both", listOf("公园", "公司"))
        h.copied("今天")
        h.copied("天气")
        h.waitFor("cleaned up") { onClipboard { ClipboardManager.entries(false) }.none { it.text in results() } }
        // the cards behind move as 最近 reads the copies: that still to come, it ran the clock past a notice of a second
        h.waitFor("the copies listed") { h.entry("天气") != null }
        h.idle()
        assertEquals("still shown", listOf("公园", "公司"), results())
    }

    @Test
    @Uat("TB-379")
    fun aStarredResultTheLimitCleanedUpIsStillUnfavourited() {
        foundThenCleanedUp()
        menu(result("公园"), R.string.clipboard_unfavorite)
        said(s(R.string.clipboard_unfavorited_moved))
        found("the one gone left out", listOf("公园"))
        assertFalse("no star left", starred("公园"))
    }

    @Test
    @Uat("TB-379")
    fun aResultTheLimitCleanedUpSaysSoAndGoes() {
        foundThenCleanedUp()
        menu(result("公司"), R.string.delete)
        said(s(R.string.clipboard_entry_gone))
        found("searched again", listOf("公园"))
        assertTrue("still searching", searching())
    }

    // the window under it goes or its result does: left up, it would act on what is no longer there
    @Test
    @Uat("TB-379")
    fun aResultsMenuGoesWithTheLettersThePanelOrTheKeyboard() {
        h.start()
        readings()
        // the second letter leaves one of them: its results are told from those before
        h.copied("公行")
        h.copied("公园")
        h.clipboard("公园")
        openSearch()
        type("g")
        found("both", listOf("公园", "公行"))
        fun openAfter(leave: () -> Unit): Boolean {
            result("公园").performLongClick()
            h.idle()
            h.menuUp()
            val menu = h.menuPopup()!!
            assertTrue("open", menu.isShowing)
            leave()
            h.idle()
            return menu.isShowing
        }
        val typed = openAfter { type("y") }
        found("one", listOf("公园"))
        val hidden = openAfter { h.hide() }
        h.restart()
        h.clipboard("公园")
        openSearch()
        type("g")
        found("again", listOf("公园", "公行"))
        val closed = openAfter { h.tap(h.described(s(R.string.clipboard_search))) }
        assertEquals("still up after a letter, the keys hidden, the search closed", listOf(false, false, false), listOf(typed, hidden, closed))
    }

    // the last letter's results come a moment after it
    @Test
    @Uat("TB-80")
    fun aResultReplacedUnderTheFingerIsNotPasted() {
        h.start()
        readings()
        h.copied("公园散步")
        h.copied("公园")
        h.clipboard("公园")
        openSearch()
        type("gy")
        found("both", listOf("公园", "公园散步"))
        val chip = result("公园")
        val finger = h.finger(chip, h.at(chip))
        type("s")
        found("narrowed under it", listOf("公园散步"))
        h.advance(ViewConfiguration.getLongPressTimeout() + 100L)
        assertNull("held on, no menu of the one now there", h.menuPopup())
        finger.up(h.at(chip))
        assertEquals("", h.field.text.toString())
        assertTrue("still searching", searching())
        h.finger(chip, h.at(chip)).up(h.at(chip))
        assertEquals("the next tap is its own", "公园散步", h.field.text.toString())
    }

    @Test
    @Uat("TB-82")
    fun lockedTheSearchStaysOpenForTheNextResult() {
        h.start()
        readings()
        h.copied("公园")
        h.copied("公司")
        h.clipboard("公司")
        h.tap(lock)
        openSearch()
        type("g")
        h.waitFor("both found") { results().size == 2 }
        h.tap(result("公园"))
        h.tap(result("公司"))
        assertRows(
            "both pasted" to { assertEquals("公园公司", h.field.text.toString()) },
            "the search still open with its letters" to { assertTrue(searching()); assertEquals(listOf("公司", "公园"), results()) },
        )
    }

    @Test
    @Uat("TB-83")
    fun hiddenSensitiveOnesAndWithTheHistoryOff最近AreNotSearched() {
        h.start()
        readings()
        h.copied("公园")
        h.clipboard("公园")
        favorite("公园")
        h.tap(h.described(s(R.string.back_to_keyboard)))
        h.copied("公司")
        copiedSensitive("gongsimima")
        h.clipboard("公司")
        openSearch()
        type("g")
        h.waitFor("found") { results().isNotEmpty() }
        val withHistory = results()
        h.tap(h.keyNamed("back"))
        prefs.set(AppPrefs.getInstance().clipboard.clipboardListening, false)
        openSearch()
        type("g")
        h.waitFor("found") { results().isNotEmpty() }
        assertRows(
            "both pages, not the dots; one 公园 though it is on both" to { assertEquals(listOf("公司", "公园"), withHistory) },
            "history off: the favourites alone" to { assertEquals(listOf("公园"), results()) },
        )
    }

    // English: the longest tabs (Recent, Favorites); the bar as drawn is ClipboardFavoritesUatTest's one_handed
    @Test
    @Uat("TB-84")
    @Config(qualifiers = "en-w393dp-h851dp-port-440dpi")
    fun oneHandedInEnglishTheBarHoldsTheTabsSearchTrashAndLock() {
        prefs.setStyle(KeyboardStyle.ONE_HANDED, side = OneHanded.Right)
        h.start()
        readings()
        h.copied("公园")
        h.clipboard("公园")
        val tabs = listOf(R.string.clipboard_recent, R.string.clipboard_favorites).map { h.entry(s(it)) as TextView }
        assertRows(
            "English" to { assertEquals("Favorites", tabs[1].text.toString()) },
            "no tab cut short" to { assertTrue(tabs.all { it.layout.getEllipsisCount(0) == 0 }) },
            "search and lock shown" to { assertTrue(h.shown(lock) && h.shown(h.described(s(R.string.clipboard_search)))) },
            "the lock inside the bar, not clipped at its right" to { assertTrue(within(lock)) },
        )
        openSearch()
        type("gy")
        found("one-handed", listOf("公园"))
        h.capture("ClipboardSearchUatTest/one_handed_search")
        h.tap(result("公园"))
        assertEquals("公园", h.field.text.toString())
    }

    @Test
    @Uat("TB-84")
    fun inLandscapeAResultFitsTheRow() {
        h.start()
        readings()
        h.copied("公园\n散步")
        h.inLandscape(relayout = true) {
            h.clipboard()
            openSearch()
            type("gy")
            h.waitFor("found") { results() == listOf("公园 散步") }
            h.capture("ClipboardSearchUatTest/landscape_search")
            val chip = result("公园 散步")
            assertTrue("not cut off at the row's foot", chip.height <= (chip.parent as View).height)
        }
    }

    // a reading the matcher cannot spell: left out, the character's other readings and Latin letters still found
    @Test
    @Uat("TB-80")
    fun readingsThatCannotBeSpelledLeaveTheLatinLettersToFind() {
        h.start()
        h.api.charSyllables = mapOf('公'.code to intArrayOf(Int.MAX_VALUE, syllable("gong")), '园'.code to intArrayOf(syllable("yuan")))
        h.copied("公园")
        h.copied("my Gmail")
        h.clipboard("my Gmail")
        openSearch()
        type("gmail")
        found("Latin letters as written", listOf("my Gmail"))
        repeat(5) { h.tap(h.keyNamed("backspace")) }
        type("gy")
        found("the other readings", listOf("公园"))
    }

    // each of [view]'s parents up to the input view holds it whole: nothing of it drawn past an edge
    private fun within(view: View): Boolean {
        var v = view
        while (v !== h.inputView) {
            val parent = v.parent as? View ?: return false
            if (v.left < 0 || v.right > parent.width) return false
            v = parent
        }
        return true
    }

    // as KeyboardHarness.copied, the clip marked as a password manager marks it
    private fun copiedSensitive(text: String) {
        ClipboardManager.lastClipTimestamp = -1L
        ClipboardManager.lastEntry = null
        val clip = ClipData.newPlainText("", text)
        clip.description.extras = PersistableBundle().apply { putBoolean("android.content.extra.IS_SENSITIVE", true) }
        h.service.getSystemService(android.content.ClipboardManager::class.java).setPrimaryClip(clip)
        h.waitFor("$text stored") { ClipboardManager.lastEntry?.text == text }
        h.idle()
    }
}
