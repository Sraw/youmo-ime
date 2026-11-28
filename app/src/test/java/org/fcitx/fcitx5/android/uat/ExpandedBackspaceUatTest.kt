/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.CandidateWord
import org.fcitx.fcitx5.android.core.InputMethodEntry
import org.fcitx.fcitx5.android.data.layout.CustomKeyboards
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.prefs.PinyinKeyboard
import org.fcitx.fcitx5.android.data.theme.TestThemes
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.candidates.expanded.ExpandedCandidateLayout
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboard
import org.fcitx.fcitx5.android.input.keyboard.KeyboardStyle
import org.fcitx.fcitx5.android.input.keyboard.OneHanded
import org.fcitx.fcitx5.android.input.keyboard.canvas.BuiltInLayouts
import org.fcitx.fcitx5.android.input.keyboard.forgetTheTestsLayouts
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** 展开候选's ⌫ is where the keyboard it opens over has its own: on top over 九键, third as before over 26 keys. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class ExpandedBackspaceUatTest {

    @get:Rule
    val prefs = PrefsRule()

    @get:Rule
    val folder = TemporaryFolder()

    private val top = listOf("backspace", "page-up", "page-down", "enter")
    private val below = listOf("page-up", "page-down", "backspace", "enter")

    private fun KeyboardHarness.column(): List<String> {
        api.candidates = Array(80) { CandidateWord("", "字$it", "") }
        emit(HostEvent.Candidates(api.candidates.size, api.candidates.toList()))
        tap(described(service.getString(R.string.expand_candidates_list)))
        val side = KeyboardHarness.find<ExpandedCandidateLayout.Keyboard>(inputView)!!
        return keys(side).sortedBy { it.bounds.top }.map { it.id.orEmpty() }
    }

    private fun column(board: PinyinKeyboard): List<String> {
        prefs.set(AppPrefs.getInstance().keyboard.pinyinKeyboard, board)
        return KeyboardHarness(TestThemes.PixelLight, KeyboardHarness.PINYIN).start().use { it.column() }
    }

    @Test
    @Uat("KB-132")
    fun overTheNineKeysTheColumnHasBackspaceOnTopAndItDeletes() {
        prefs.set(AppPrefs.getInstance().internal.zhuyinTraditionalTold, true)
        assertEquals(top, column(PinyinKeyboard.NineKeys))
        assertEquals("注音九键: its ⌫ is on top too", top, column(PinyinKeyboard.ZhuyinNine))
        prefs.set(AppPrefs.getInstance().keyboard.pinyinKeyboard, PinyinKeyboard.NineKeys)
        val sent = KeyboardHarness(TestThemes.PixelLight, KeyboardHarness.PINYIN).start().use { h ->
            h.column()
            val side = KeyboardHarness.find<ExpandedCandidateLayout.Keyboard>(h.inputView)!!
            h.api.calls.clear()
            h.tap(h.keys(side).minBy { it.bounds.top })
            h.api.calls.filter { it.startsWith("sendKey") && "up=false" in it }.map { it.substringAfter("sym=").substringBefore(',') }
        }
        // XK BackSpace
        assertEquals(listOf("${0xff08}"), sent)
    }

    @Test
    @Uat("KB-133")
    fun overTheOtherKeyboardsTheColumnIsAsBefore() {
        prefs.set(AppPrefs.getInstance().internal.zhuyinTraditionalTold, true)
        for (board in listOf(PinyinKeyboard.Full, PinyinKeyboard.Keys14, PinyinKeyboard.Keys18, PinyinKeyboard.ZhuyinFull)) {
            assertEquals(board.name, below, column(board))
        }
    }

    // one service throughout: each opening reads the keyboard shown then
    @Test
    @Uat("KB-133")
    fun eachOpeningFollowsTheKeyboardShownThen() {
        prefs.set(AppPrefs.getInstance().keyboard.pinyinKeyboard, PinyinKeyboard.NineKeys)
        KeyboardHarness(TestThemes.PixelLight, KeyboardHarness.PINYIN).start().use { h ->
            fun collapse() {
                h.tap(h.described(h.service.getString(R.string.hide_candidates_list)))
                h.idle()
                assertTrue("back on the keyboard", KeyboardHarness.find<ExpandedCandidateLayout.Keyboard>(h.inputView)?.let(h::shown) != true)
            }
            fun switchTo(im: InputMethodEntry) {
                h.api.inputMethodEntryCached = im
                h.emit(HostEvent.InputMethodChanged(im))
                h.idle()
                h.relayout()
            }
            assertEquals("九键", top, h.column())
            collapse()
            switchTo(KeyboardHarness.ENGLISH)
            assertEquals("English's 26 keys", below, h.column())
            collapse()
            switchTo(KeyboardHarness.PINYIN)
            assertEquals("九键 again", top, h.column())
            collapse()
            prefs.set(AppPrefs.getInstance().keyboard.pinyinKeyboard, PinyinKeyboard.Full)
            h.idle()
            h.relayout()
            assertEquals("拼音 set to 26 keys", below, h.column())
        }
    }

    @Test
    @Uat("KB-134")
    fun floatingAndOneHandedAlike() {
        for (style in listOf(KeyboardStyle.FLOATING, KeyboardStyle.ONE_HANDED)) {
            prefs.setStyle(style, side = OneHanded.Right)
            assertEquals("$style 九键", top, column(PinyinKeyboard.NineKeys))
            assertEquals("$style 26 键", below, column(PinyinKeyboard.Full))
        }
        prefs.setStyleDefault()
    }

    @Test
    @Uat("KB-134")
    @Config(qualifiers = "w851dp-h393dp-land-440dpi")
    fun splitAlike() {
        prefs.setStyle(KeyboardStyle.SPLIT)
        assertEquals("split 九键", top, column(PinyinKeyboard.NineKeys))
        prefs.set(AppPrefs.getInstance().keyboard.pinyinKeyboard, PinyinKeyboard.Full)
        KeyboardHarness(TestThemes.PixelLight, KeyboardHarness.PINYIN).start().use { h ->
            assertEquals("split: g on each half", 2, h.keysLabelled("g").size)
            assertEquals("split 26 键", below, h.column())
        }
        prefs.setStyleDefault()
    }

    @Test
    @Uat("KB-134")
    @Config(qualifiers = "w851dp-h393dp-land-440dpi")
    fun turnedAlike() {
        // turned but whole (851 dp splits by default)
        prefs.setStyle(KeyboardStyle.NORMAL, landscape = true)
        assertEquals(top, column(PinyinKeyboard.NineKeys))
        prefs.set(AppPrefs.getInstance().keyboard.pinyinKeyboard, PinyinKeyboard.Full)
        KeyboardHarness(TestThemes.PixelLight, KeyboardHarness.PINYIN).start().use { h ->
            assertEquals("whole: one g", 1, h.keysLabelled("g").size)
            assertEquals(below, h.column())
        }
        prefs.setStyleDefault()
    }

    /** [board] made the user's own as my-[board], [a] and [b] (whole elements) swapped. */
    private fun ownSwapped(board: String, a: Regex, b: Regex, widths: (String) -> String = { it }): Pair<List<String>, List<String>> {
        val dir = java.io.File(folder.root, "layouts").apply { mkdirs() }
        val dirWas = CustomKeyboards.dir
        CustomKeyboards.dir = { dir }
        try {
            val text = BuiltInLayouts(RuntimeEnvironment.getApplication()).text(board)!!
            val first = a.find(text)!!.value
            val second = b.find(text)!!.value
            val moved = widths(text.replace(first, "@A@").replace(second, first).replace("@A@", second))
                .replaceFirst(Regex("id=\"$board\" name=\"[^\"]*\""), "id=\"my-$board\" name=\"我的\" based-on=\"$board\"")
            assertTrue(moved != text)
            java.io.File(dir, "my-$board.xml").writeText(moved)
            CustomKeyboards.forget("my-$board")
            val k = AppPrefs.getInstance().keyboard
            prefs.set(k.pinyinKeyboard, k.pinyinKeyboard.getValue())
            prefs.set(k.pinyinKeyboardLayout, "")
            k.setImKeyboard(InputMethodCatalog.PINYIN, ImKeyboard.CUSTOM, "my-$board")
            return KeyboardHarness(TestThemes.PixelLight, KeyboardHarness.PINYIN).start().use { h ->
                val ids = setOf("backspace", "0", "q")
                h.keys(h.keyboard).filter { it.id in ids }.sortedBy { it.bounds.top }.map { it.id.orEmpty() } to h.column()
            }
        } finally {
            forgetTheTestsLayouts(dirWas)
        }
    }

    // a layout of the user's own: its ⌫ moved down to 0's place, the column's goes back below
    @Test
    @Uat("KB-135")
    fun anOwnLayoutIsFollowedWhereItsBackspaceIs() {
        val (board, column) = ownSwapped("nine", Regex("""<key id="backspace"[^>]*/>"""), Regex("""<key id="0"[^>]*/>"""))
        assertEquals("the own board's ⌫ below its 0", listOf("0", "backspace"), board)
        assertEquals(below, column)
    }

    // the other way: a 26 keys of one's own with ⌫ in q's place has the column's on top
    @Test
    @Uat("KB-135")
    fun anOwnTwentySixKeysWithBackspaceOnTopHasTheColumnsOnTop() {
        // the widths swapped too: each row as wide as before
        val (board, column) = ownSwapped(
            "qwerty", Regex("""<key id="backspace"[^>]*/>"""), Regex("""<key id="q".*?</key>""", RegexOption.DOT_MATCHES_ALL),
        ) { it.replace("<key id=\"backspace\" role=\"backspace\" kind=\"function\" width=\"1.5\"", "<key id=\"backspace\" role=\"backspace\" kind=\"function\"")
            .replace("<key id=\"q\" label", "<key id=\"q\" width=\"1.5\" label") }
        assertEquals("the own board's ⌫ above its q", listOf("backspace", "q"), board)
        assertEquals(top, column)
    }
}
