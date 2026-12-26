/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.KeyStates
import org.fcitx.fcitx5.android.core.KeySym
import org.fcitx.fcitx5.android.core.UNICODE
import org.fcitx.fcitx5.android.data.theme.TestThemes
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.rs.RustLetterBoard
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.fcitx.fcitx5.android.input.SceneShownKey
import org.fcitx.fcitx5.android.input.keyboard.canvas.BuiltInLayouts
import org.fcitx.fcitx5.android.input.keyboard.canvas.LayoutSource
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneLayouts
import org.fcitx.fcitx5.android.scene.KeyNode
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config

/** 双拼's 18 keys: a tap sends the group's code, never a letter. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class GroupedKeyboard18Test {

    private val context = RuntimeEnvironment.getApplication()

    private fun board(kind: ImKeyboards.Layout, id: String, edit: (String) -> String = { it }): Pair<RustLetterBoard, (String) -> KeyNode> {
        val before = SceneLayouts.source
        SceneLayouts.source = { ctx ->
            val own = BuiltInLayouts(ctx)
            object : LayoutSource {
                override val key = "edited"

                override fun text(id: String) = own.text(id)?.let(edit)
            }
        }
        try {
            check(SceneLayouts.of(context, id) != null)
            val keyboard = GroupedKeyboard(context, TestThemes.PixelDark, kind).laidOut()
            val nodes = keyboard.shownKeys().filterIsInstance<SceneShownKey>().mapNotNull { it.canvas.keyAt(it.id!!) }
            return keyboard.board to { group -> nodes.single { it.letters?.group == group } }
        } finally {
            SceneLayouts.source = before
        }
    }

    private fun sym(code: Int) = KeyAction.SymAction(KeySym(UNICODE + code), KeyStates.Virtual)

    @Test
    @Uat("PY-152")
    fun aTapGoesWithWhereItFellInItsInputMethodsCode() {
        val (b18, k18) = board(ImKeyboards.Layout.SHUANGPIN18, "k18")
        val (b14, k14) = board(ImKeyboards.Layout.SHUANGPIN14, "k14")
        assertEquals(sym(Keyboard.shuangpinTap(NineKeyLetters.G18.key('b'), 0.9f)), b18.press(k18("bn"), 0.9f, 0.5f)?.action())
        assertEquals(sym(NineKeyLetters.G18.key('b').code), b18.press(k18("bn"))?.action())
        assertEquals(sym(Keyboard.shuangpinTap(NineKeyLetters.G14.key('b'), 0.9f)), b14.press(k14("bn"), 0.9f, 0.5f)?.action())
        assertEquals(sym(Keyboard.shuangpin14Key(NineKeyLetters.G14.key('b'))), b14.press(k14("bn"))?.action())
        val (pinyin, key) = board(ImKeyboards.Layout.PINYIN18, "k18")
        val we = NineKeyLetters.G18.key('w')
        for (at in listOf(0f, 0.1f, 0.9f, 1f)) {
            val sent = pinyin.press(key("we"), at, 0.5f)?.action()
            assertEquals(sym(Keyboard.pinyin18Tap(we, at)), sent)
            assertEquals(we, Keyboard.tappedCode((sent as KeyAction.SymAction).sym.sym - UNICODE))
        }
        // no place: TalkBack's click
        assertEquals(sym(Keyboard.pinyin18Key(we)), pinyin.press(key("we"))?.action())
        // a one-letter key has its place too, for a slip from it onto a key of two
        assertEquals(sym(Keyboard.pinyin18Tap(NineKeyLetters.G18.key('q'), 0.9f)), pinyin.press(key("q"), 0.9f, 0.5f)?.action())
    }

    // a layout stacking a key's two letters (W over E): a tap's place goes by down, the top letter first; in one row, across
    @Test
    fun aStackedKeysTapGoesByWhereDownItFell() {
        val (stacked, key) = board(ImKeyboards.Layout.PINYIN18, "k18") { it.replace("letters=\"we\"", "letters=\"w e\"") }
        val (flat, flatKey) = board(ImKeyboards.Layout.PINYIN18, "k18")
        fun typed(sent: KeyAction?) = Keyboard.typedLetter((sent as KeyAction.SymAction).sym.sym - UNICODE)
        assertEquals('w', typed(stacked.press(key("we"), 0.9f, 0.1f)?.action()))
        assertEquals('e', typed(stacked.press(key("we"), 0.1f, 0.9f)?.action()))
        assertEquals('e', typed(flat.press(flatKey("we"), 0.9f, 0.1f)?.action()))
        val (k14, qw) = board(ImKeyboards.Layout.PINYIN14, "k14") { it.replace("letters=\"qw\"", "letters=\"q w\"") }
        assertEquals(sym(Keyboard.tapKey(NineKeyLetters.G14.key('q'), 0.9f)), k14.press(qw("qw"), 0.1f, 0.9f)?.action())
    }

    // pinyin's 18 keys have no ;: L alone on the key; 双拼's L;
    @Test
    @Uat("SP-28")
    fun pinyinsEighteenKeysShowLWithoutTheSemicolon() {
        fun faces(k: GroupedKeyboard) = k.laidOut().shownKeys().filter { it.id?.matches(Regex("r[0-9]c[0-9]")) == true }.map { it.label }
        val pinyin = faces(GroupedKeyboard(context, TestThemes.PixelDark, ImKeyboards.Layout.PINYIN18))
        assertTrue(pinyin.toString(), "L" in pinyin && "L;" !in pinyin)
        assertTrue("L;" in faces(GroupedKeyboard(context, TestThemes.PixelDark, ImKeyboards.Layout.SHUANGPIN18, semicolon = true)))
    }

    @Test
    @Uat("SP-21")
    fun theSpaceIsAtLeast15PercentOfTheRowInEveryField() {
        assertSpaceAtLeast15Percent(GroupedKeyboard(context, TestThemes.PixelDark, ImKeyboards.Layout.SHUANGPIN18, semicolon = true))
    }

    @Test
    fun theKeyboardHasItsBottomRowAndTalkBackReadsEachGroup() {
        val keyboard = GroupedKeyboard(context, TestThemes.PixelDark, ImKeyboards.Layout.SHUANGPIN18, semicolon = true).laidOut()
        listOf(R.id.button_lang, R.id.button_space, R.id.button_return, R.id.button_comma, R.id.button_backspace).forEach {
            assertTrue(keyboard.resources.getResourceEntryName(it), keyboard.shownKeyWithId(it) != null)
        }
        val described = keyboard.shownKeys().filter { it.id?.matches(Regex("r[0-9]c[0-9]")) == true }.associate { it.label to it.description }
        assertEquals(18, described.size)
        assertEquals(context.getString(R.string.a11y_key_grouped, "W E", "2"), described["WE"])
        assertEquals(context.getString(R.string.a11y_key_grouped, "Y", "4"), described["Y"])
    }
}
