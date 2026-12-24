/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import android.text.InputType
import android.view.View
import android.view.ViewGroup
import android.widget.HorizontalScrollView
import android.widget.ScrollView
import android.widget.TextView
import androidx.core.view.children
import androidx.core.view.isVisible
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.CandidateWord
import org.fcitx.fcitx5.android.core.EngineState
import org.fcitx.fcitx5.android.core.FcitxKeyMapping
import org.fcitx.fcitx5.android.core.FormattedText
import org.fcitx.fcitx5.android.core.InputMethodEntry
import org.fcitx.fcitx5.android.core.KeyState
import org.fcitx.fcitx5.android.core.UNICODE
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.prefs.PinyinKeyboard
import org.fcitx.fcitx5.android.data.prefs.ShuangpinKeyboard
import org.fcitx.fcitx5.android.data.theme.TestThemes
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.assertRows
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.host.StatusEntry
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.ShownKey
import org.fcitx.fcitx5.android.input.popup.PopupFocus
import org.fcitx.fcitx5.android.input.preedit.SyllableStrip
import org.fcitx.fcitx5.android.scene.look.Gap
import org.fcitx.fcitx5.android.uat.PrefsRule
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

/** uat/06's and 07's 14- and 18-key cases over a fake engine; what the engine makes of the keys is KeyboardHalvesUatTest's. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class GroupedKeyboardUatTest {

    @get:Rule
    val prefs = PrefsRule()

    private var harness: KeyboardHarness? = null
    private val h: KeyboardHarness get() = harness!!

    @After
    fun close() {
        harness?.close()
        EngineState.syllablesState.value = EngineState.SyllableState()
    }

    private val shuangpin = InputMethodEntry(InputMethodCatalog.SHUANGPIN, "双拼", "", "双", "zh_CN")
    private val wubi = InputMethodEntry(InputMethodCatalog.WUBI, "五笔", "", "五", "zh_CN")

    private fun keys14(im: InputMethodEntry = KeyboardHarness.PINYIN, theme: Theme = TestThemes.PixelLight): KeyboardHarness {
        prefs.set(AppPrefs.getInstance().keyboard.pinyinKeyboard, PinyinKeyboard.Keys14)
        return KeyboardHarness(theme, im).also {
            harness = it
            it.api.availableIme = arrayOf(KeyboardHarness.PINYIN, KeyboardHarness.ENGLISH)
            it.api.enabledIme = it.api.availableIme
        }
    }

    private fun group(face: String): ShownKey = h.key(face)

    private fun sent() = h.api.calls.filter { it.startsWith("sendKey") && "up=false" in it }

    private fun keypad(d: Int) = "sym=${FcitxKeyMapping.FcitxKey_KP_0 + d},"

    private fun switchTo(im: InputMethodEntry) {
        h.api.inputMethodEntryCached = im
        h.emit(HostEvent.InputMethodChanged(im))
        h.relayout()
    }

    private fun typing(im: String, vararg syllables: String, code: String = "bn ui") {
        val typed = FormattedText(arrayOf(code), intArrayOf(0), code.length)
        h.api.inputPanelCached = HostEvent.InputPanel(typed, FormattedText.Empty, FormattedText.Empty)
        h.emit(h.api.inputPanelCached)
        h.api.candidates = arrayOf(CandidateWord("", "不", ""), CandidateWord("", "你", ""), CandidateWord("", "补", ""))
        h.emit(HostEvent.Candidates(3, h.api.candidates.toList()))
        EngineState.syllablesState.value = EngineState.SyllableState(im, composing = true, syllables = syllables.toList(), id = 1)
        h.idle()
        h.relayout()
    }

    private fun chinesePunctuation(im: InputMethodEntry, vararg marks: Pair<String, String>) {
        val active = listOf(StatusEntry(1, "punctuation", "fcitx-punc-active", "", true))
        // cached as the real host caches it: an input view made anew replays these
        h.api.statusAreaCached = active
        h.api.punctuationCached = marks.toMap()
        h.emit(HostEvent.StatusArea(active, im, marks.toMap()))
    }

    @Test
    @Uat("PY-84")
    fun theFourteenKeysAsIFlytekLaysThemOut() {
        keys14().start()
        chinesePunctuation(KeyboardHarness.PINYIN, "~" to "～", "!" to "！", "?" to "？", "," to "，", "." to "。")
        val corners = listOf("QW", "ER", "TY", "UI", "OP", "AS", "DF", "GH", "JK", "L", "ZX", "CV", "BN", "M")
            .associateWith { group(it).alt }
        assertEquals("1 2 3 4 5 6 7 8 9 0 ～ ！ @ ？".split(" "), corners.values.toList())
        val rows = listOf(listOf("QW", "OP"), listOf("AS", "L"), listOf("ZX", "M")).map { (a, b) -> h.box(group(a)) to h.box(group(b)) }
        assertTrue("$rows", rows.zipWithNext().all { (a, b) -> a.first.top < b.first.top })
        val width = h.box(h.keyboard).width()
        assertTrue("$rows of $width", rows.take(2).all { (a, b) -> b.right - a.left > width * 0.95 })
        val labels = h.texts()
        for (l in listOf("分词", "符", "123", "，", "。")) assertTrue("$l in $labels", l in labels)
        listOf(R.id.button_space, R.id.button_lang, R.id.button_return, R.id.button_backspace).forEach {
            assertTrue(h.keyWithId(it) != null)
        }
        assertFalse(labels.toString(), "中/英" in labels)
        assertFalse(h.keys().any { it.description == "Shift" })
        h.captureBoard("GroupedKeyboardUatTest/keys14_chinese")
    }

    @Test
    @Uat("PY-88")
    fun aSwipeUpIsSentAsPicked() {
        keys14().start()
        h.swipe(group("QW"), 0f, -group("QW").height * 1.3f)
        h.swipe(group("BN"), 0f, -group("BN").height * 1.3f)
        val idle = sent()
        assertEquals(idle.toString(), 2, idle.size)
        assertTrue(idle[0], keypad(1) in idle[0])
        assertTrue(idle[1], "key=@," in idle[1])
        typing(InputMethodCatalog.PINYIN, "ni", "bu")
        h.swipe(group("ER"), 0f, -group("ER").height * 1.3f)
        // the engine puts the first candidate in, then the 2
        assertTrue(sent().toString(), keypad(2) in sent().last() && sent().size == 3)
        val picked = sent().map { call -> Regex("states=(\\d+)").find(call)!!.groupValues[1].toInt() and KeyState.Picked.state.toInt() != 0 }
        assertEquals(sent().toString(), listOf(true, true, true), picked)
    }

    @Test
    @Uat("PY-89", "PY-89b")
    fun theLongPressIsTheGroupsLettersAroundTheCornerWithTheLettersSymbolsAbove() {
        keys14().start()
        // at the screen's left the corner is first, the rest in order inward
        h.api.calls.clear()
        assertEquals(listOf("1", "Q", "W", "q", "w"), h.longPress(group("QW")))
        // let go where it opened, on the corner: the keypad's 1
        assertTrue(sent().toString(), keypad(1) in sent().single())
        h.field.setText("")
        val asRow = h.longPress(group("AS"))
        assertEquals(listOf("6", "A", "S", "a", "s"), asRow.takeLast(5))
        val above = asRow.dropLast(5)
        assertTrue("$above", "@" in above && "*" in above && above.none { it.length == 1 && it[0].isLetterOrDigit() && it[0].code < 128 })
        h.field.setText("")
        typing(InputMethodCatalog.PINYIN, "ni", "bu")
        h.api.calls.clear()
        // the harness slides by distance: two cells over lands short of q
        h.longPress(group("QW"), "w")
        // what was typed ended first (the engine puts its first candidate in on reset), then the letter
        assertTrue(h.api.calls.toString(), "reset()" in h.api.calls)
        assertTrue(h.field.text.toString(), h.field.text.toString().endsWith("w"))
        assertTrue(sent().toString(), sent().isEmpty())
        // L at the screen's right, under wider symbols: its corner last, the rest inward; a move left of a key's step picks L
        h.field.setText("")
        typing(InputMethodCatalog.PINYIN, "ni", "bu")
        val l = group("L")
        val f = h.finger(l, KeyboardHarness.Touch(l.bounds.width() / 2f, l.bounds.height() / 2f))
        h.after(AppPrefs.getInstance().keyboard.longPressDelay.getValue() + 100L)
        val shown = h.popupChoices().associate { it.text to it.box }
        assertEquals("$shown", shown.values.maxOf { it.right }, shown["0"]!!.right)
        assertTrue("$shown", shown["L"]!!.right <= shown["0"]!!.left && shown["l"]!!.right <= shown["L"]!!.left)
        val step = shown["0"]!!.width() * PopupFocus.STEP
        // the popup's first move is where its focus starts from
        f.move(KeyboardHarness.Touch(l.bounds.width() / 2f, l.bounds.height() / 2f))
        f.move(KeyboardHarness.Touch(l.bounds.width() / 2f - step, l.bounds.height() / 2f))
        f.up(KeyboardHarness.Touch(l.bounds.width() / 2f - step, l.bounds.height() / 2f))
        assertTrue(h.field.text.toString(), h.field.text.toString().endsWith("L"))
    }

    // QW at the screen's left with loose keys: 1 Q W q w, the finger slides only inward
    @Test
    @Uat("PY-89")
    fun aLooseKeyAtTheLeftReachesItsFirstLetterAtTheEdge() {
        val loose = Theme.Custom("loose", false, TestThemes.PixelLight.look.let { it.copy(keys = it.keys.copy(gap = Gap(5, 9, 5, 6))) })
        keys14(theme = loose).start()
        typing(InputMethodCatalog.PINYIN, "ni", "bu")
        val qw = group("QW")
        val density = h.inputView.resources.displayMetrics.density
        val y = qw.bounds.height() / 2f
        val x = (25 * density).toInt() - qw.bounds.left
        // [steps] right, or to the screen's edge (null)
        fun slide(steps: Int?): String {
            h.field.setText("")
            val f = h.finger(qw, KeyboardHarness.Touch(x.toFloat(), y))
            h.after(AppPrefs.getInstance().keyboard.longPressDelay.getValue() + 100L)
            val shown = h.popupChoices().associate { it.text to it.box }
            assertEquals("$shown", shown.values.minOf { it.left }, shown["1"]!!.left)
            val dx = steps?.let { it * shown["1"]!!.width() * PopupFocus.STEP + 2 } ?: (-x - qw.bounds.left).toFloat()
            f.move(KeyboardHarness.Touch(x.toFloat(), y))
            f.move(KeyboardHarness.Touch(x + dx, y))
            f.up(KeyboardHarness.Touch(x + dx, y))
            return h.field.text.toString()
        }
        h.api.calls.clear()
        slide(null)
        assertTrue(sent().toString(), keypad(1) in sent().single())
        assertTrue(h.field.text.toString(), slide(1).endsWith("Q"))
        assertTrue(h.field.text.toString(), slide(4).endsWith("w"))
    }

    // a grouped keyboard with no 中/英 key: the globe asks the host for the next input method, and back
    private class Globe(val why: String, val make: () -> KeyboardHarness, val im: InputMethodEntry, val probe: String)

    @Test
    @Uat("PY-91", "SP-20")
    fun theGlobeGoesToTheEnglishKeyboardAndBack() = assertRows(
        listOf(
            Globe("PY-91: the fourteen keys' pinyin", { keys14() }, KeyboardHarness.PINYIN, "QW"),
            Globe("SP-20: the eighteen keys' shuangpin", ::keys18Shuangpin, shuangpin, "WE"),
        ),
        { it.why },
    ) { row ->
        harness?.close()
        row.make().start()
        assertTrue(h.texts().toString(), row.probe in h.texts() && "中/英" !in h.texts())
        h.tap(h.keyWithId(R.id.button_lang)!!)
        assertTrue(h.api.calls.toString(), h.api.calls.any { it.startsWith("switchIme") || it == "toggleIme()" })
        switchTo(KeyboardHarness.ENGLISH)
        val english = h.texts()
        assertTrue(english.toString(), "q" in english && row.probe !in english && "中/英" !in english)
        switchTo(row.im)
        assertTrue(h.texts().toString(), row.probe in h.texts())
    }

    private fun keys18Shuangpin(): KeyboardHarness {
        // a row before may have left it fourteen keys, which the globe's switch back would show
        prefs.set(AppPrefs.getInstance().keyboard.pinyinKeyboard, PinyinKeyboard.Full)
        prefs.set(AppPrefs.getInstance().keyboard.shuangpinKeyboard, ShuangpinKeyboard.Keys18)
        return KeyboardHarness(TestThemes.PixelLight, shuangpin).also {
            harness = it
            it.api.availableIme = arrayOf(KeyboardHarness.PINYIN, shuangpin, KeyboardHarness.ENGLISH)
            it.api.enabledIme = it.api.availableIme
        }
    }

    // a password field: androidengine puts English up for it, the full keyboard
    @Test
    @Uat("PY-91")
    fun aPasswordOnTheFourteenKeysIsEnglishsFullKeyboard() {
        keys14().start(InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD)
        switchTo(KeyboardHarness.ENGLISH)
        val password = h.texts()
        assertTrue(password.toString(), "q" in password && "QW" !in password)
    }

    @Test
    @Uat("PY-93")
    fun anAddressFieldsDotComAndAtGoInAsTheyAre() {
        keys14().start(InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_URI)
        h.tap(group("BN"))
        h.tap(group("UI"))
        assertEquals(sent().toString(), 2, sent().size)
        h.tap(h.key(".com"))
        assertTrue(h.field.text.toString(), h.field.text.toString().endsWith(".com"))
        assertFalse("中/英" in h.texts())
        h.start(InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_EMAIL_ADDRESS)
        h.tap(h.key("@"))
        assertTrue(h.field.text.toString(), h.field.text.toString().endsWith("@"))
        assertTrue(h.field.text.toString(), h.field.text.codePoints().noneMatch { Character.getType(it) == Character.PRIVATE_USE.toInt() })
        assertFalse("中/英" in h.texts())
    }

    @Test
    @Uat("PY-87")
    fun theSeparatorWithNothingTypedIsPairedQuotes() {
        keys14().start()
        h.tap(h.key("分词"))
        // however it is spelled (its keysym is its code)
        assertTrue(sent().toString(), sent().any { "key='," in it || "char='," in it || "sym=${'\''.code}," in it })
        // fcitx's Chinese punctuation commits ' as ‘; the app pairs it
        h.emit(HostEvent.Commit("‘", -1))
        h.idle()
        assertEquals("‘’", h.field.text.toString())
        assertEquals(1, h.field.selectionStart)
    }

    @Test
    @Uat("PY-98")
    fun theFourteenKeysDoNotGlide() {
        prefs.set(AppPrefs.getInstance().keyboard.keyDrawing, KeyDrawing.Glide)
        keys14().start()
        val ui = h.box(group("UI"))
        val gh = h.box(group("GH"))
        h.drag(group("BN"), ui.exactCenterX(), ui.exactCenterY(), lift = false)
        h.move(gh.exactCenterX(), gh.exactCenterY())
        h.captureBoard("GroupedKeyboardUatTest/keys14_dragged")
        h.release()
        assertFalse(h.api.calls.toString(), "offerGlide" in h.api.calls)
        assertTrue(sent().toString(), sent().size <= 1)
    }

    @Test
    @Uat("ST-41")
    fun theCodeRowIsTallOnlyInPinyinOnTheFourteenKeys() {
        fun density() = h.inputView.resources.displayMetrics.density
        fun row() = h.box(h.inputView.findViewById<View>(R.id.code_row_text)).height() / density()
        fun area() = h.box(h.board).bottom - h.box(h.inputView.findViewById<View>(R.id.code_row_text)).top
        fun keys() = h.box(h.board).height()
        harness = KeyboardHarness(TestThemes.PixelLight, KeyboardHarness.PINYIN)
        h.start()
        h.relayout()
        assertEquals(CodeRowHeight.THIN_DP.toFloat(), row(), 1f)
        val fullArea = area()
        h.close()
        harness = null
        keys14().start()
        h.relayout()
        assertEquals(CodeRowHeight.STRIP_DP.toFloat(), row(), 1f)
        val keysHigh = keys()
        assertEquals(14f, (area() - fullArea) / density(), 1f)
        typing(InputMethodCatalog.PINYIN, "ni", "bu")
        assertEquals(CodeRowHeight.STRIP_DP.toFloat(), row(), 1f)
        for (other in listOf(KeyboardHarness.ENGLISH, wubi)) {
            switchTo(other)
            assertEquals("${other.uniqueName}", CodeRowHeight.THIN_DP.toFloat(), row(), 1f)
            assertEquals("${other.uniqueName}", fullArea.toFloat(), area().toFloat(), density())
        }
        switchTo(KeyboardHarness.PINYIN)
        assertEquals(CodeRowHeight.STRIP_DP.toFloat(), row(), 1f)
        assertEquals(keysHigh, keys())
        h.close()
        harness = null
        prefs.set(AppPrefs.getInstance().keyboard.pinyinKeyboard, PinyinKeyboard.Full)
        prefs.set(AppPrefs.getInstance().keyboard.shuangpinKeyboard, ShuangpinKeyboard.Keys18)
        harness = KeyboardHarness(TestThemes.PixelLight, shuangpin)
        h.start()
        h.relayout()
        assertEquals(CodeRowHeight.STRIP_DP.toFloat(), row(), 1f)
        for (other in listOf(KeyboardHarness.ENGLISH, wubi, KeyboardHarness.PINYIN)) {
            switchTo(other)
            assertEquals("${other.uniqueName}", CodeRowHeight.THIN_DP.toFloat(), row(), 1f)
        }
        h.close()
        harness = null
        harness = KeyboardHarness(TestThemes.PixelLight, KeyboardHarness.PINYIN, keyboards = ImKeyboards.Chosen(pinyin = ImKeyboard.NINE_KEYS, shuangpin = ImKeyboard.KEYS18))
        h.start()
        h.relayout()
        assertEquals(CodeRowHeight.THIN_DP.toFloat(), row(), 1f)
        switchTo(shuangpin)
        assertEquals(CodeRowHeight.STRIP_DP.toFloat(), row(), 1f)
        switchTo(KeyboardHarness.PINYIN)
        assertEquals(CodeRowHeight.THIN_DP.toFloat(), row(), 1f)
    }

    @Test
    @Uat("SP-03")
    fun microsoftsSemicolonKeyBesideL() {
        val scheme = EngineState.shuangpinScheme
        EngineState.shuangpinScheme = ShuangpinScheme.MICROSOFT
        prefs.later { EngineState.shuangpinScheme = scheme }
        harness = KeyboardHarness(TestThemes.PixelLight, shuangpin)
        h.start()
        val semicolon = h.keyWithId(R.id.button_semicolon)!!
        val l = h.key("l").bounds
        assertTrue("${semicolon.bounds} after $l", semicolon.bounds.left >= l.right - 2)
        val s = h.key("s").width
        for (k in listOf("a", "l")) assertEquals(k, s, h.key(k).width)
        assertEquals(s, semicolon.width)
        h.captureBoard("GroupedKeyboardUatTest/shuangpin_microsoft")
        h.api.calls.clear()
        h.tap(semicolon)
        // the engine reads it as a final or a mark
        assertTrue(sent().toString(), sent().size == 1 && "key=;," in sent().single())
    }

    private fun strip() = h.inputView.findViewById<SyllableStrip>(R.id.code_row_syllables)

    private fun stripItems() = (strip().getChildAt(0) as ViewGroup).children.filterIsInstance<TextView>().filter { it.isVisible }.toList()

    private fun syllableSent(i: Int, id: Int = 1) = "sym=${UNICODE + Keyboard.syllableKey(i, id).code},"

    @Test
    @Uat("PY-86")
    fun theCodeRowsSyllablesBesideTheCodeTheirWidthsAndTheirCap() {
        keys14().start()
        h.relayout()
        assertFalse("nothing typed", h.shown(strip()))
        typing(InputMethodCatalog.PINYIN, "ni", "bu", "nu", "bi")
        val dp = h.inputView.resources.displayMetrics.density
        val row = h.box(h.inputView.findViewById<View>(R.id.code_row_text))
        assertTrue(h.shown(strip()))
        assertEquals(listOf("ni", "bu", "nu", "bi"), stripItems().map { it.text.toString() })
        assertTrue("${h.box(strip())} after $row", h.box(strip()).left >= row.right - 1)
        for (b in stripItems()) {
            assertTrue("${b.text} ${b.width / dp}dp", b.width / dp >= 40f)
            assertEquals("${b.text}", 32f, b.height / dp, 1f)
        }
        assertEquals(32f, row.height() / dp, 1f)
        h.captureBoard("GroupedKeyboardUatTest/keys14_strip")
        h.api.calls.clear()
        h.tap(stripItems().first())
        assertTrue(sent().toString(), sent().size == 1 && syllableSent(0) in sent().single())
        val many = arrayOf("zhuang", "zhuan", "zhua", "zhu", "zh", "z", "xu", "xi", "cu", "ci", "ce", "ca")
        typing(InputMethodCatalog.PINYIN, *many, code = "zx gh ui as bn gh")
        val text = h.box(h.inputView.findViewById<View>(R.id.code_row_text))
        val share = h.box(strip()).width().toFloat() / (h.box(strip()).right - text.left)
        assertTrue("$share", share in 0.55f..0.61f)
        assertTrue("more than shown", strip().getChildAt(0).width > strip().width)
        typing(InputMethodCatalog.PINYIN, *many, code = "zhuang bu hao kuo ni hao a ni hao a ni hao a ni hao")
        h.idle()
        h.relayout()
        val codeRow = h.inputView.findViewById<HorizontalScrollView>(R.id.code_row_text)
        val content = codeRow.getChildAt(0)
        assertTrue("${content.width} in ${codeRow.width}", content.width > codeRow.width)
        assertTrue("scrolled ${codeRow.scrollX}", codeRow.scrollX + codeRow.width >= content.width - 32 * dp)
    }

    private fun nineSp(type: Int = InputType.TYPE_CLASS_TEXT): KeyboardHarness {
        prefs.set(AppPrefs.getInstance().keyboard.shuangpinKeyboard, ShuangpinKeyboard.NineKeys)
        return KeyboardHarness(TestThemes.PixelLight, shuangpin).also {
            harness = it
            it.start(type)
            it.relayout()
        }
    }

    private fun column(): List<String> = KeyboardHarness.all(h.keyboard).filterIsInstance<ScrollView>().first { h.shown(it) }
        .let { it.getChildAt(0) as ViewGroup }.children.filterIsInstance<TextView>().filter { it.isVisible }.map { it.text.toString() }.toList()

    private fun noPrivateUse() =
        assertTrue(h.field.text.toString(), h.field.text.codePoints().noneMatch { Character.getType(it) == Character.PRIVATE_USE.toInt() })

    @Test
    @Uat("SP-21")
    fun theEighteenAndNineKeysInAnAddressField() {
        prefs.set(AppPrefs.getInstance().keyboard.shuangpinKeyboard, ShuangpinKeyboard.Keys18)
        harness = KeyboardHarness(TestThemes.PixelLight, shuangpin)
        for ((type, tail) in listOf(InputType.TYPE_TEXT_VARIATION_URI to ".com", InputType.TYPE_TEXT_VARIATION_EMAIL_ADDRESS to "@")) {
            h.start(InputType.TYPE_CLASS_TEXT or type)
            h.relayout()
            assertFalse(h.texts().toString(), "中/英" in h.texts())
            h.api.calls.clear()
            h.tap(group("BN"))
            h.tap(group("IO"))
            assertEquals(sent().toString(), 2, sent().size)
            h.tap(h.key(tail))
            assertTrue(h.field.text.toString(), h.field.text.toString().endsWith(tail))
            noPrivateUse()
        }
        h.close()
        harness = null
        nineSp(InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_URI)
        EngineState.syllablesState.value = EngineState.SyllableState(InputMethodCatalog.SHUANGPIN, composing = true, syllables = listOf("ni", "mi"), id = 1)
        h.idle()
        val typingColumn = column()
        assertTrue("$typingColumn", "ni" in typingColumn && ".com" !in typingColumn)
        h.field.setText("你")
        h.field.setSelection(1)
        EngineState.syllablesState.value = EngineState.SyllableState(InputMethodCatalog.SHUANGPIN, composing = false, id = 2)
        h.idle()
        h.relayout()
        val committed = column()
        assertTrue("$committed", ".com" in committed)
        h.tap(KeyboardHarness.all(h.keyboard).first { h.shown(it) && it is TextView && it.text.toString() == ".com" })
        assertEquals("你.com", h.field.text.toString())
        noPrivateUse()
    }

    // 九键's right side, pushed in from a narrow screen's edge: steps right are shorter where the room is, so the
    // screen's last pixel picks the last letter. This screen leaves room for whole steps, so it passes either way;
    @Test
    @Uat("SP-24")
    fun aNineKeyAtTheRightReachesItsLastLetterOnScreen() {
        nineSp()
        val six = h.nineKey("6")
        val middle = KeyboardHarness.Touch(six.bounds.width() / 2f, six.bounds.height() / 2f)
        val f = h.finger(six, middle)
        h.after(AppPrefs.getInstance().keyboard.longPressDelay.getValue() + 100L)
        val shown = h.popupChoices()
        val row = shown.filter { it.box.bottom == shown.maxOf { k -> k.box.bottom } }.sortedBy { it.box.left }
        // the popup's first move is where its focus starts from; then to the screen's last pixel
        f.move(middle)
        val edge = KeyboardHarness.Touch(h.box(h.inputView).right - 1f - six.bounds.left, six.bounds.height() / 2f)
        f.move(edge)
        f.up(edge)
        assertEquals("${row.map { it.text }}", row.last().text, h.field.text.toString())
    }

    @Test
    @Uat("SP-24")
    fun nineKeyShuangpinsLongPressesCodeRowAndTheNumbersStrip() {
        val scheme = EngineState.shuangpinScheme
        EngineState.shuangpinScheme = ShuangpinScheme.MICROSOFT
        prefs.later { EngineState.shuangpinScheme = scheme }
        prefs.setList("t9/2", listOf("~"))
        nineSp()
        chinesePunctuation(shuangpin, ";" to "；", ":" to "：", "~" to "～")
        h.relayout()
        val five = h.longPress(h.nineKey("5"))
        h.field.setText("")
        // 微软's ; is 1's: none of ; : on 5's long press
        assertTrue("$five", listOf("j", "k", "l").all { l -> five.any { it.lowercase() == l } })
        assertTrue("$five", five.none { it == "；" || it == ";" || it == "：" || it == ":" })
        val two = h.longPress(h.nineKey("2"), "～")
        assertTrue("$two", "～" in two)
        assertTrue(sent().toString(), "key=~," in sent().last())
        h.field.setText("")
        fun row() = h.box(h.inputView.findViewById<View>(R.id.code_row_text)).height() / h.inputView.resources.displayMetrics.density
        assertEquals(32f, row(), 1f)
        typing(InputMethodCatalog.SHUANGPIN, "mi", "ni")
        assertFalse("the column's on the letters", h.shown(strip()))
        assertTrue(column().toString(), "ni" in column())
        h.tap(h.key("123"))
        h.relayout()
        assertTrue("the strip on 123", h.shown(strip()))
        assertEquals(listOf("mi", "ni"), stripItems().map { it.text.toString() })
        h.api.calls.clear()
        h.tap(stripItems().first())
        assertTrue(sent().toString(), sent().size == 1 && syllableSent(0) in sent().single())
        EngineState.syllablesState.value = EngineState.SyllableState()
        h.close()
        harness = KeyboardHarness(TestThemes.PixelLight, KeyboardHarness.PINYIN, keyboards = KeyboardHarness.NINE_KEYS).also { it.start() }
        chinesePunctuation(KeyboardHarness.PINYIN, "~" to "～")
        h.relayout()
        assertTrue("～" in h.longPress(h.nineKey("2")))
        h.close()
        harness = KeyboardHarness(TestThemes.PixelLight, KeyboardHarness.PINYIN).also { it.start() }
        typing(InputMethodCatalog.PINYIN, code = "ni")
        assertEquals(18f, row(), 1f)
    }
}
