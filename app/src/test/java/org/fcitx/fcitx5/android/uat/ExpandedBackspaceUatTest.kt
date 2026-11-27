/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.CandidateWord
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
        // made anew at each opening: back on 九键 the ⌫ is on top again
        assertEquals(top, column(PinyinKeyboard.NineKeys))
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
    fun turnedAlike() {
        assertEquals(top, column(PinyinKeyboard.NineKeys))
        assertEquals(below, column(PinyinKeyboard.Full))
    }

    // a layout of the user's own: its ⌫ moved down to 0's place, the column's goes back below
    @Test
    @Uat("KB-135")
    fun anOwnLayoutIsFollowedWhereItsBackspaceIs() {
        val dir = java.io.File(folder.root, "layouts").apply { mkdirs() }
        val dirWas = CustomKeyboards.dir
        CustomKeyboards.dir = { dir }
        try {
            val nine = BuiltInLayouts(RuntimeEnvironment.getApplication()).text("nine")!!
            val bksp = Regex("""<key id="backspace"[^>]*/>""").find(nine)!!.value
            val zero = Regex("""<key id="0"[^>]*/>""").find(nine)!!.value
            val moved = nine.replace(bksp, "@B@").replace(zero, bksp).replace("@B@", zero)
                .replaceFirst("id=\"nine\" name=\"九键\"", "id=\"my-nine\" name=\"我的九键\" based-on=\"nine\"")
            assertTrue(moved != nine)
            java.io.File(dir, "my-nine.xml").writeText(moved)
            CustomKeyboards.forget("my-nine")
            val k = AppPrefs.getInstance().keyboard
            prefs.set(k.pinyinKeyboard, k.pinyinKeyboard.getValue())
            prefs.set(k.pinyinKeyboardLayout, "")
            k.setImKeyboard(InputMethodCatalog.PINYIN, ImKeyboard.CUSTOM, "my-nine")
            val shown = KeyboardHarness(TestThemes.PixelLight, KeyboardHarness.PINYIN).start().use { h ->
                val board = h.keys(h.keyboard).filter { it.id == "backspace" || it.id == "0" }.sortedBy { it.bounds.top }.map { it.id }
                board to h.column()
            }
            assertEquals("the own board's ⌫ below its 0", listOf("0", "backspace"), shown.first)
            assertEquals(below, shown.second)
        } finally {
            forgetTheTestsLayouts(dirWas)
        }
    }
}
