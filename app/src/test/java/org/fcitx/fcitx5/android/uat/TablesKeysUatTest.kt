/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.content.res.Configuration
import android.graphics.Rect
import android.view.MotionEvent
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.EngineState
import org.fcitx.fcitx5.android.core.FormattedText
import org.fcitx.fcitx5.android.core.InputMethodEntry
import org.fcitx.fcitx5.android.core.UNICODE
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.assertRows
import org.fcitx.fcitx5.android.engine.rs.RustTables
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.fcitx.fcitx5.android.engine.runtime.TableBoard
import org.fcitx.fcitx5.android.engine.table.KeyLabels
import org.fcitx.fcitx5.android.engine.table.TableKeyboard
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.ShownKey
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboard
import org.fcitx.fcitx5.android.input.keyboard.KeyboardStyle
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlot
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlots
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNotSame
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** What a table's letters keyboard shows as the engine tells it (EngineState.tableKeyboard): its roots, 拼, 确定. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class TablesKeysUatTest {

    private var h: KeyboardHarness? = null

    private fun entry(im: String, name: String) = InputMethodEntry(im, name, "", name.take(1), "zh_CN")

    private fun harness(im: String, name: String, state: TableKeyboard?): KeyboardHarness =
        KeyboardHarness(im = entry(im, name)).also { h = it }.start().apply { told(state) }

    private fun letterKey(h: KeyboardHarness, letter: String) = h.keys().first { it.alt == letter }

    private fun KeyboardHarness.shortcutIcons(letter: String) = letterKey(this, letter).drawnIcons

    @get:Rule
    val prefs = PrefsRule()

    private fun KeyboardHarness.told(state: TableKeyboard?) {
        EngineState.tableKeyboardState.value = state
        idle()
        relayout()
    }

    @After
    fun close() {
        h?.close()
        EngineState.tableKeyboardState.value = null
    }

    private fun KeyboardHarness.switchTo(im: InputMethodEntry) {
        api.inputMethodEntryCached = im
        emit(HostEvent.InputMethodChanged(im))
    }

    private fun KeyboardHarness.typed(code: String, auxUp: String = "") {
        emit(HostEvent.InputPanel(FormattedText(arrayOf(code), intArrayOf(0), code.length), FormattedText(arrayOf(auxUp), intArrayOf(0), -1), FormattedText.Empty))
    }

    private fun KeyboardHarness.sentSyms() = api.calls.filter { it.startsWith("sendKey(sym=") && "up=false" in it }

    private val cangjie = TableKeyboard(InputMethodCatalog.CANGJIE, setOf('*'), false, KeyLabels.NAMES, RustTables.roots(InputMethodCatalog.CANGJIE))

    private fun wubi(labels: KeyLabels = KeyLabels.NONE, on: Boolean = false) =
        TableKeyboard(InputMethodCatalog.WUBI, emptySet(), on, labels, RustTables.roots(InputMethodCatalog.WUBI), lookUpKey = false)

    private fun erbi(on: Boolean = false) = TableKeyboard(InputMethodCatalog.ERBI, setOf(';'), on, KeyLabels.NONE, null)

    @Test
    @Uat("TBL-46")
    fun cangjieKeysShowItsRoots() {
        val h = harness(InputMethodCatalog.CANGJIE, "仓颉", cangjie)
        val labels = h.texts()
        for (root in listOf("日", "月", "金", "難", "重")) assertTrue("$root in $labels", root in labels)
        assertFalse("no capital: $labels", labels.any { it.length == 1 && it[0] in 'A'..'Z' })
        assertTrue(labels.toString(), "a" in labels && "z" in labels)
        assertNotNull(h.keyWithId(R.id.button_star))
        assertNull(h.keyWithId(R.id.button_caps))
        h.capture("TablesKeysUatTest/cangjie_roots", h.inputView)
        h.told(cangjie.copy(labels = KeyLabels.NONE))
        assertTrue(h.texts().toString(), "a" in h.texts() && "日" !in h.texts())
        // l's corner has a * too, but types it as it is: the wildcard keeps its key
        assertNotNull(h.keyWithId(R.id.button_star))
    }

    @Test
    @Uat("TBL-47")
    fun theLookUpKeyIsInShiftsPlaceAndDarkWhileOn() {
        val h = harness(InputMethodCatalog.ERBI, "二笔", erbi())
        assertNull(h.keyWithId(R.id.button_caps))
        assertNotNull(h.keyWithId(R.id.button_lookup))
        assertNull(h.keyWithId(R.id.button_lookup_on))
        h.tap(h.keyWithId(R.id.button_lookup)!!)
        assertEquals(h.api.calls.toString(), "sym=${UNICODE + Keyboard.LOOKUP}", h.sentSyms().last().substringAfter('(').substringBefore(','))
        h.told(erbi(on = true))
        assertNull(h.keyWithId(R.id.button_lookup))
        assertNotNull(h.keyWithId(R.id.button_lookup_on))
        h.typed("hao", auxUp = "拼")
        h.capture("TablesKeysUatTest/erbi_lookup_on", h.inputView)
        h.tap(h.keyWithId(R.id.button_lookup_on)!!)
        assertEquals(2, h.sentSyms().count { "${UNICODE + Keyboard.LOOKUP}" in it })
        h.switchTo(entry(InputMethodCatalog.PINYIN, "拼音"))
        assertNotNull(h.keyWithId(R.id.button_caps))
        assertTrue(h.keyWithId(R.id.button_lookup) == null && h.keyWithId(R.id.button_lookup_on) == null)
    }

    @Test
    fun beforeTheEngineTellsTheTableItsOwnLookUpKeyIsShown() {
        val rows = listOf(
            Triple("仓颉: 拼, no ⇧ first", InputMethodCatalog.CANGJIE, true),
            Triple("五笔: ⇧, it looks up with z", InputMethodCatalog.WUBI, false),
        )
        assertRows(rows, { it.first }) { (why, im, lookUp) ->
            h?.close()
            val h = harness(im, why.take(2), null)
            assertEquals(why, lookUp, h.keyWithId(R.id.button_lookup) != null)
            assertEquals(why, !lookUp, h.keyWithId(R.id.button_caps) != null)
        }
    }

    // 五笔 looks up with z: ⇧ where 拼 was, while a code is typed too, and shifted the keys show the letters
    @Test
    @Uat("TBL-47a")
    fun wubiHasShiftWhereTheLookUpKeyWas() {
        val h = harness(InputMethodCatalog.WUBI, "五笔", wubi(KeyLabels.NAMES))
        assertNull(h.keyWithId(R.id.button_lookup))
        assertNotNull(h.keyWithId(R.id.button_caps))
        h.typed("ig")
        assertNotNull(h.keyWithId(R.id.button_caps))
        assertNull(h.keyWithId(R.id.button_lookup))
        h.tap(h.keyWithId(R.id.button_caps)!!)
        assertEquals("A", letterKey(h, "a").label)
        h.capture("TablesKeysUatTest/wubi_shifted", h.inputView)
    }

    @Test
    @Uat("TBL-464")
    fun wubiTypedInSentencesHasSeparatorInShiftsPlace() {
        val h = harness(InputMethodCatalog.WUBI, "五笔", TableKeyboard(InputMethodCatalog.WUBI, setOf('\''), false, KeyLabels.NONE, null, lookUpKey = false))
        fun leftKey() = h.keys().map { it.id }.filter { it == "shift" || it == "apostrophe" }
        try {
            assertEquals(listOf("shift"), leftKey())
            h.api.inputPanelCached = HostEvent.InputPanel(FormattedText(arrayOf("wqvb"), intArrayOf(0), 4), FormattedText.Empty, FormattedText.Empty)
            EngineState.syllablesState.value = EngineState.SyllableState(InputMethodCatalog.WUBI, composing = true)
            h.typed("wqvb")
            h.idle()
            assertEquals(listOf("apostrophe"), leftKey())
            val from = h.api.calls.size
            h.tap(h.keyNamed("apostrophe"))
            h.idle()
            assertTrue(h.api.calls.drop(from).toString(), h.api.calls.drop(from).any { it.startsWith("sendKey") && "'" in it })
            // 整句连打 off again: ⇧ stays while a code is typed
            h.told(TableKeyboard(InputMethodCatalog.WUBI, emptySet(), false, KeyLabels.NONE, null, lookUpKey = false))
            assertEquals(listOf("shift"), leftKey())
        } finally {
            EngineState.syllablesState.value = EngineState.SyllableState()
        }
    }

    // the table's keys come with its first answer, after the word was said to be typed
    @Test
    @Uat("TBL-464")
    fun shiftDownBeforeTheTablesFirstAnswerIsTheSeparatorOnceThatIsInItsPlace() {
        val h = harness(InputMethodCatalog.WUBI, "五笔", null)
        try {
            val shift = h.describedKey("Shift")
            val place = Rect(shift.bounds)
            val upAt = h.at(shift)
            val finger = h.Finger { intArrayOf(place.left, place.top) }
            finger.send(MotionEvent.ACTION_DOWN, upAt)
            h.api.inputPanelCached = HostEvent.InputPanel(FormattedText(arrayOf("wqvb"), intArrayOf(0), 4), FormattedText.Empty, FormattedText.Empty)
            EngineState.syllablesState.value = EngineState.SyllableState(InputMethodCatalog.WUBI, composing = true)
            h.typed("wqvb")
            h.told(TableKeyboard(InputMethodCatalog.WUBI, setOf('\''), false, KeyLabels.NONE, null, lookUpKey = false))
            h.keyNamed("apostrophe")
            val from = h.api.calls.size
            finger.up(upAt)
            h.idle()
            val sent = h.api.calls.drop(from)
            assertTrue(sent.toString(), sent.any { it.startsWith("sendKey") && "'" in it })
        } finally {
            EngineState.syllablesState.value = EngineState.SyllableState()
        }
    }

    @Test
    @Uat("TBL-464")
    fun wubiTypedInSentencesHasSeparatorInTheLookUpKeysPlaceOnKeysOfSeveralLetters() {
        val rows = listOf(
            Triple(ImKeyboard.KEYS14, TableBoard.KEYS14, "apostrophe"),
            Triple(ImKeyboard.KEYS18, TableBoard.KEYS18, "apostrophe"),
            Triple(ImKeyboard.NINE_KEYS, TableBoard.NINE, "lookup"),
        )
        try {
            assertRows(rows, { "${it.first}" }) { (keyboard, board, id) ->
                h?.close()
                AppPrefs.getInstance().keyboard.setImKeyboard(InputMethodCatalog.WUBI, keyboard)
                val h = harness(InputMethodCatalog.WUBI, "五笔", null)
                fun told(vararg keys: Char) = h.told(TableKeyboard(InputMethodCatalog.WUBI, keys.toSet(), false, KeyLabels.NONE, null, board = board))
                fun leftKey() = h.keyNamed(id).label
                EngineState.syllablesState.value = EngineState.SyllableState(InputMethodCatalog.WUBI)
                told('\'')
                assertEquals("拼", leftKey())
                EngineState.syllablesState.value = EngineState.SyllableState(InputMethodCatalog.WUBI, composing = true)
                h.typed("wqvb")
                assertEquals("分词", leftKey())
                told()
                assertEquals("整句连打 off", "拼", leftKey())
            }
        } finally {
            EngineState.syllablesState.value = EngineState.SyllableState()
        }
    }

    // it has no 拼 to give its place back to
    @Test
    @Uat("TBL-467")
    fun wubiPinyinTypedInSentencesHasSeparatorOnKeysOfSeveralLetters() {
        val rows = listOf(
            Triple(ImKeyboard.KEYS14, TableBoard.KEYS14, "apostrophe"),
            Triple(ImKeyboard.KEYS18, TableBoard.KEYS18, "apostrophe"),
            Triple(ImKeyboard.NINE_KEYS, TableBoard.NINE, "lookup"),
        )
        try {
            assertRows(rows, { "${it.first}" }) { (keyboard, board, id) ->
                h?.close()
                AppPrefs.getInstance().keyboard.setImKeyboard(InputMethodCatalog.WUBI_PINYIN, keyboard)
                val h = harness(InputMethodCatalog.WUBI_PINYIN, "五笔拼音", null)
                h.told(TableKeyboard(InputMethodCatalog.WUBI_PINYIN, setOf('\''), false, KeyLabels.NONE, null, lookUpKey = false, board = board))
                val idle = Rect(h.keyNamed(id).bounds)
                EngineState.syllablesState.value = EngineState.SyllableState(InputMethodCatalog.WUBI_PINYIN, composing = true)
                h.typed("wqvb")
                val key = h.keyNamed(id)
                assertEquals("分词", key.label)
                assertEquals(idle, Rect(key.bounds))
                val from = h.api.calls.size
                h.tap(key)
                h.idle()
                assertTrue(h.api.calls.drop(from).any { it.startsWith("sendKey") && "'" in it })
            }
        } finally {
            EngineState.syllablesState.value = EngineState.SyllableState()
        }
    }

    @Test
    @Uat("TBL-48")
    fun returnSaysConfirmWhileATableHasACode() {
        val h = harness(InputMethodCatalog.WUBI, "五笔", wubi())
        assertNotNull(h.keyWithId(R.id.button_return))
        assertNull(h.keyWithId(R.id.button_confirm))
        h.typed("ggg")
        assertNotNull(h.keyWithId(R.id.button_confirm))
        assertNull(h.keyWithId(R.id.button_return))
        // in the app's words, key_confirm, not the layout's Chinese
        assertEquals(h.service.getString(R.string.key_confirm), h.keyWithId(R.id.button_confirm)!!.label)
        h.capture("TablesKeysUatTest/wubi_confirm", h.inputView)
        h.tap(h.keyWithId(R.id.button_confirm)!!)
        assertTrue(h.api.calls.toString(), h.sentSyms().last().startsWith("sendKey(sym=${0xff0d},"))
        h.typed("")
        assertNotNull(h.keyWithId(R.id.button_return))
    }

    // the keyboard made anew under a code kept: told the field again, it is still typing
    @Test
    @Uat("TBL-48")
    fun confirmStaysThroughAFoldWithTheCode() {
        val h = harness(InputMethodCatalog.WUBI, "五笔", wubi())
        val code = HostEvent.InputPanel(FormattedText(arrayOf("ggg"), intArrayOf(0), 3), FormattedText.Empty, FormattedText.Empty)
        h.api.inputPanelCached = code
        h.emit(code)
        assertNotNull(h.keyWithId(R.id.button_confirm))
        val was = h.inputView
        RuntimeEnvironment.setQualifiers("w337dp-h841dp-port-420dpi")
        h.service.onConfigurationChanged(Configuration(h.service.resources.configuration))
        h.idle()
        h.relayout()
        assertNotSame("made anew", was, h.inputView)
        assertNotNull(h.keyWithId(R.id.button_confirm))
        h.api.inputPanelCached = HostEvent.InputPanel.EMPTY
        h.emit(HostEvent.InputPanel.EMPTY)
        assertNotNull(h.keyWithId(R.id.button_return))
    }

    @Test
    @Uat("TBL-49")
    fun wubiKeysShowNamesOrAllRoots() {
        val h = harness(InputMethodCatalog.WUBI, "五笔", wubi())
        assertTrue(h.texts().toString(), "g" in h.texts())
        h.told(wubi(KeyLabels.NAMES))
        val names = h.texts()
        for (n in listOf("王", "土", "大", "木", "工", "纟", "z")) assertTrue("$n in $names", n in names)
        assertEquals("a's select all marked beside its name", 1, h.shortcutIcons("a"))
        h.capture("TablesKeysUatTest/wubi_names", h.inputView)
        h.told(wubi(KeyLabels.ROOTS))
        assertTrue(h.texts().toString(), "王龶戋\n五一" in h.texts())
        assertEquals(0, h.shortcutIcons("a"))
        h.capture("TablesKeysUatTest/wubi_roots", h.inputView)
        h.field.setText("你好")
        val a = letterKey(h, "a")
        h.swipe(a, 0f, a.height.toFloat())
        assertEquals(0 to 2, h.field.selectionStart to h.field.selectionEnd)
        val before = h.api.calls.size
        val shown = h.longPress(h.key("王龶戋\n五一"))
        assertTrue(shown.toString(), "王 龶 戋 五 一" in shown)
        assertTrue(h.api.calls.drop(before).toString(), h.api.calls.drop(before).none { it.startsWith("sendKey") && "up=false" in it })
    }

    @Test
    @Uat("TBL-51")
    fun wubisAllRootsAreItsNamesAtCompact() {
        val keyboard = AppPrefs.getInstance().keyboard
        fun level(portrait: Int, landscape: Int) {
            prefs.set(keyboard.keyboardHeightPercent, portrait)
            prefs.set(keyboard.keyboardHeightPercentLandscape, landscape)
        }
        val h = harness(InputMethodCatalog.WUBI, "五笔", wubi(KeyLabels.NAMES))
        level(20, 34)
        h.idle()
        h.relayout()
        val names = h.texts()
        val namesMarks = h.shortcutIcons("a")
        h.told(wubi(KeyLabels.ROOTS))
        assertEquals(names, h.texts())
        assertTrue(names.toString(), "王" in names && "王龶戋\n五一" !in names)
        assertEquals(namesMarks, h.shortcutIcons("a"))
        h.capture("TablesKeysUatTest/wubi_roots_compact", h.inputView)
        val shown = h.longPress(h.key("王"))
        assertFalse(shown.toString(), "王 龶 戋 五 一" in shown)
        h.idle()
        level(38, 60)
        h.idle()
        h.relayout()
        assertTrue(h.texts().toString(), "王龶戋\n五一" in h.texts())
        assertEquals(0, h.shortcutIcons("a"))
    }

    @Test
    @Uat("TBL-50")
    fun erbisSemicolonHasAKey() {
        val erbi = TableKeyboard(InputMethodCatalog.ERBI, setOf(';', '\'', ',', '.', '/', '*'), false, KeyLabels.NONE, null)
        val h = harness(InputMethodCatalog.ERBI, "二笔", erbi)
        val semicolon = h.keyWithId(R.id.button_semicolon)!!
        assertNull(h.keyWithId(R.id.button_star))
        h.capture("TablesKeysUatTest/erbi_semicolon", h.inputView)
        h.tap(semicolon)
        assertTrue(h.api.calls.toString(), h.api.calls.any { it.startsWith("sendKey") && ";" in it })
        h.switchTo(entry(InputMethodCatalog.WUBI, "五笔"))
        h.told(wubi())
        assertNull(h.keyWithId(R.id.button_semicolon))
    }

    // no list to pick from: a finger that stirs after the delay still types it
    @Test
    @Uat("TBL-50")
    fun aKeyOfNoListHeldTypesItself() {
        val erbi = TableKeyboard(InputMethodCatalog.ERBI, setOf(';', '\'', ',', '.', '/', '*'), false, KeyLabels.NONE, null)
        val h = harness(InputMethodCatalog.ERBI, "二笔", erbi)
        val b = h.keyWithId(R.id.button_semicolon)!!.bounds
        h.drag(b, b.exactCenterX() + 1, b.exactCenterY(), holdMs = AppPrefs.getInstance().keyboard.longPressDelay.getValue() + 100L, steps = 1)
        assertTrue(h.popupChoices().isEmpty())
        assertTrue(h.api.calls.toString(), h.api.calls.any { it.startsWith("sendKey") && ";" in it })
    }

    // a swipe that types the mark is no code: the key stays, but where one is set to press it
    @Test
    @Uat("TBL-131")
    fun aTablesOwnMarkKeepsItsKeyWhateverASwipeTypes() {
        val erbi = TableKeyboard(InputMethodCatalog.ERBI, setOf(';', '\'', ',', '.', '/'), false, KeyLabels.NONE, null)
        fun shown(im: String, name: String, table: TableKeyboard, slot: SwipeSlot): List<Boolean> {
            prefs.set(AppPrefs.getInstance().internal.keySwipes, SwipeSlots.Default.with("full/m", up = true, slot).serialize())
            val h = harness(im, name, table)
            return listOf(R.id.button_semicolon, R.id.button_star).map { h.keyWithId(it) != null }.also { h.close() }
        }
        assertEquals(listOf(true, false), shown(InputMethodCatalog.ERBI, "二笔", erbi, SwipeSlot.Text(";")))
        assertEquals(listOf(false, true), shown(InputMethodCatalog.CANGJIE, "仓颉", cangjie, SwipeSlot.Text("*")))
        assertEquals(listOf(false, false), shown(InputMethodCatalog.ERBI, "二笔", erbi, SwipeSlot.Press(';')))
        h = null
    }

    // the key after L in the right half, the room between the halves giving way, the keyboard no wider
    @Test
    @Config(qualifiers = "w800dp-h360dp-land")
    fun theSplitHalvesHaveTheKeyAfterLToo() {
        TestStyles.set(KeyboardStyle.SPLIT)
        try {
            val erbi = TableKeyboard(InputMethodCatalog.ERBI, setOf(';', '\'', ',', '.', '/', '*'), false, KeyLabels.NONE, null)
            val h = harness(InputMethodCatalog.ERBI, "二笔", erbi)
            fun left(k: ShownKey) = k.bounds.left
            val semicolon = h.keyWithId(R.id.button_semicolon)!!
            val l = h.key("l")
            assertTrue("${left(semicolon)} after ${left(l)}", left(semicolon) >= left(l) + l.width - 1)
            assertTrue(left(semicolon) + semicolon.width <= h.service.resources.displayMetrics.widthPixels + 1)
            val p = h.key("p")
            assertEquals((left(p) + p.width).toFloat(), (left(semicolon) + semicolon.width).toFloat(), 2f)
            h.capture("TablesKeysUatTest/erbi_split", h.inputView)
            h.switchTo(entry(InputMethodCatalog.CANGJIE, "仓颉"))
            h.told(cangjie)
            assertNotNull(h.keyWithId(R.id.button_star))
            assertNull(h.keyWithId(R.id.button_semicolon))
        } finally {
            TestStyles.clear()
        }
    }

    // 五笔's 键名, then 仓颉 told before the switch shows: 仓颉's roots, not 五笔's names
    @Test
    @Uat("TBL-49")
    fun anotherTablesRootsRelabelTheKeys() {
        val h = harness(InputMethodCatalog.WUBI, "五笔", wubi(KeyLabels.NAMES))
        assertTrue(h.texts().toString(), "王" in h.texts())
        EngineState.tableKeyboardState.value = cangjie
        h.switchTo(entry(InputMethodCatalog.CANGJIE, "仓颉"))
        h.idle()
        h.relayout()
        val labels = h.texts()
        assertTrue(labels.toString(), "日" in labels && "王" !in labels)
    }
}
