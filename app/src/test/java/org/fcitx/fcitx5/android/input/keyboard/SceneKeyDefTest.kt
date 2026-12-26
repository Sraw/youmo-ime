/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import android.view.View
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.FcitxKeyMapping
import org.fcitx.fcitx5.android.core.KeyStates
import org.fcitx.fcitx5.android.core.KeySym
import org.fcitx.fcitx5.android.core.UNICODE
import org.fcitx.fcitx5.android.data.theme.TestThemes
import org.fcitx.fcitx5.android.data.theme.ThemeMakerTestdata
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.rs.RustSceneBehavior
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.keyboard.canvas.BuiltInLayouts
import org.fcitx.fcitx5.android.input.keyboard.canvas.KeyboardCanvasView
import org.fcitx.fcitx5.android.input.keyboard.canvas.LayoutSource
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneLayouts
import org.fcitx.fcitx5.android.input.picker.PickerWindow
import org.fcitx.fcitx5.android.input.scene.SceneAction
import org.fcitx.fcitx5.android.input.scene.SceneBehavior
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.input.shortcut.KeyShortcut
import org.fcitx.fcitx5.android.scene.KeyNode
import org.fcitx.fcitx5.android.scene.Scene
import org.fcitx.fcitx5.android.uat.PrefsRule
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config

/** The `action:` table ([SceneKeyDef.action]), a key's KeyDef made of its node ([SceneKeyDef.Table]), and where layouts are read from ([SceneLayouts]). */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class SceneKeyDefTest {

    @get:Rule
    val prefs = PrefsRule()

    private val context get() = RuntimeEnvironment.getApplication()

    private fun sym(code: Int) = KeyAction.SymAction(KeySym(code), KeyStates.Virtual)

    private fun keypad(code: Int) = KeyAction.SymAction(KeySym(code), NumLockState)

    // the layout maker's `shortcut:` suggestions are written by hand: a command added here is added there
    @Test
    fun theLayoutMakerSuggestsEveryCommandInOrder() {
        val panel = ThemeMakerTestdata.maker("src/layout/layout-edit.js").readText()
        val list = Regex("""\n    shortcut: \[\n(.*?)\n    ],""", RegexOption.DOT_MATCHES_ALL).find(panel)
        assertNotNull("the panel's shortcut list", list)
        val names = Regex("""\['([a-z0-9_]+)',""").findAll(list!!.groupValues[1]).map { it.groupValues[1] }.toList()
        assertEquals(KeyCommand.entries.map { it.key }, names)
    }

    @Test
    @Uat("ST-720")
    fun eachWordIsTheActionTheOldKeysHad() {
        val placeholders = mapOf("zhuyin" to KeyAction.CommitAction("ㄅ"))
        val words = mapOf(
            SceneAction.Key("'") to KeyAction.HostKeyAction("'"),
            SceneAction.Sym("BackSpace") to sym(FcitxKeyMapping.FcitxKey_BackSpace),
            SceneAction.Sym("Return") to sym(FcitxKeyMapping.FcitxKey_Return),
            // the number pad's: the keypad's with NumLock, as NumPadKeys sent them
            SceneAction.Sym("KP_Add") to keypad(FcitxKeyMapping.FcitxKey_KP_Add),
            SceneAction.Sym("KP_0") to keypad(FcitxKeyMapping.FcitxKey_KP_0),
            SceneAction.Sym("KP_9") to keypad(FcitxKeyMapping.FcitxKey_KP_9),
            SceneAction.Sym("KP_Separator") to keypad(0xffac),
            SceneAction.Sym("KP_Equal") to keypad(0xffbd),
            SceneAction.Sym("KP_Decimal") to keypad(FcitxKeyMapping.FcitxKey_KP_Decimal),
            SceneAction.Layout("Symbol") to KeyAction.LayoutSwitchAction("Symbol"),
            SceneAction.Picker(null) to KeyAction.PickerSwitchAction(),
            SceneAction.Picker("Emoji") to KeyAction.PickerSwitchAction(PickerWindow.Key.Emoji),
            SceneAction.Commit(".com") to KeyAction.CommitAction(".com"),
            SceneAction.Code(0xFF0C) to sym(UNICODE + 0xFF0C),
            SceneAction.Keypad(7) to sym(FcitxKeyMapping.FcitxKey_KP_0 + 7),
            SceneAction.Caps(true) to KeyAction.CapsAction(true),
            SceneAction.Shortcut(KeyCommand.entries.first().key) to KeyAction.ShortcutAction(KeyShortcut.Command(KeyCommand.entries.first())),
            SceneAction.EmojiSearch("on") to KeyAction.EmojiSearchAction(true),
            SceneAction.EmojiSearch("off") to KeyAction.EmojiSearchAction(false),
            SceneAction.Command("lang") to KeyAction.LangSwitchAction,
            SceneAction.Command("ime-picker") to KeyAction.ShowInputMethodPickerAction,
            SceneAction.Command("space-long-press") to KeyAction.SpaceLongPressAction(),
            SceneAction.Command("quickphrase") to KeyAction.QuickPhraseAction,
            SceneAction.Command("unicode") to KeyAction.UnicodeAction,
            SceneAction.Placeholder("zhuyin") to KeyAction.CommitAction("ㄅ"),
        )
        words.forEach { (word, action) -> assertEquals("$word", action, SceneKeyDef.action(word) { placeholders[it] }) }
        // what the app has none of: nothing (logged); a group's code is the keyboard's (Table.group)
        val none = listOf(
            SceneAction.Sym("Hyper_L"), SceneAction.Picker("Nope"), SceneAction.Shortcut("nope"),
            SceneAction.Command("launch"), SceneAction.Placeholder("tone-9"),
            SceneAction.Group("qw"),
        )
        none.forEach { assertNull("$it", SceneKeyDef.action(it) { name -> placeholders[name] }) }
    }

    // each lowercase letter keeps its scancode (Linux KEY_Q 16, KEY_A 30, KEY_M 50): ScancodeMapping knows capitals alone
    @Test
    fun aLowercaseSendKeepsItsLettersScancode() {
        mapOf("q" to 16, "Q" to 16, "a" to 30, "m" to 50).forEach { (send, code) ->
            val a = SceneKeyDef.action(SceneAction.Key(send)) { null } as KeyAction.HostKeyAction
            assertEquals(send, send, a.act)
            assertEquals(send, code, a.code)
        }
    }

    // preview="off" popups="off": no bubble nor long press keys, a menu written on a key still its own (the number pad's Return)
    @Test
    fun aBoardsPopupsOffTakeTheBubbleAndTheLongPressNotTheMenu() {
        fun board(preview: Boolean, popups: Boolean) = Scene(1.0, 1.0, emptyList(), emptyList(), emptyList(), preview = preview, popups = popups)
        val all = nodes().values.map(RustSceneBehavior::read).map { it.does }
        assertTrue(all.any { it.bubble != null } && all.any { it.popup != null } && all.any { it.menu.isNotEmpty() })
        for (b in all) {
            assertSame(b, SceneKeyDef.onBoard(b, null))
            assertSame(b, SceneKeyDef.onBoard(b, board(true, true)))
            assertEquals(b.copy(bubble = null, popup = null), SceneKeyDef.onBoard(b, board(false, false)))
            assertEquals(b.copy(bubble = null), SceneKeyDef.onBoard(b, board(false, true)))
            assertEquals(b.copy(popup = null), SceneKeyDef.onBoard(b, board(true, false)))
        }
    }

    // a key's preview="on" on a board of preview="off": no bubble, the board's word the last
    @Test
    fun aKeysPreviewOnGivesWayToItsBoardsOff() {
        val keyboard = ZhuyinKeyboard(context, TestThemes.PixelLight, nine = true).laidOut()
        val canvas = KeyboardHarness.all(keyboard).filterIsInstance<KeyboardCanvasView>().single()
        val question = RustSceneBehavior.read(canvas.scene!!.keys.single { it.id == "r2c5" }).does
        assertEquals(SceneBehavior.Bubble("?", ""), question.bubble)
        val off = Scene(1.0, 1.0, emptyList(), emptyList(), emptyList(), preview = false, popups = true)
        assertNull(SceneKeyDef.onBoard(question, off).bubble)
    }

    private fun nodes(): Map<String, KeyNode> {
        val keyboard = GroupedKeyboard(context, TestThemes.PixelLight).laidOut()
        val canvas = KeyboardHarness.all(keyboard).filterIsInstance<KeyboardCanvasView>().single()
        return canvas.scene!!.keys.associateBy { it.id }
    }

    @Test
    fun aGroupsTapIsTheKeyboardsItsLongPressTheResolvers() {
        val qw = nodes().getValue("r1c1")
        val asked = mutableListOf<String>()
        val code = sym(UNICODE + 0xF8DA)
        val table = object : SceneKeyDef.Table {
            override fun group(letters: String, node: KeyNode) = code.also { asked += "group $letters ${node.id}" }
        }
        val def = SceneKeyDef.of(qw, table)
        assertEquals(listOf("group qw r1c1"), asked)
        assertEquals(code, def.behaviors.filterIsInstance<KeyDef.Behavior.Press>().single().action)
        // its swipe by its name too (KeySwipes asks the resolver): the layout writes none
        assertTrue(def.behaviors.none { it is KeyDef.Behavior.Swipe })
        // named (g14/qw): its long press the resolver's, none made here
        assertTrue(def.popup.orEmpty().none { it is KeyDef.Popup.Keyboard })
        val preview = def.popup.orEmpty().filterIsInstance<KeyDef.Popup.AltPreview>().single()
        assertEquals("QW", preview.content)
        assertEquals("g14/qw", def.shortcut)
        val bare = SceneKeyDef.of(qw, object : SceneKeyDef.Table {})
        assertTrue(bare.behaviors.none { it is KeyDef.Behavior.Press })
        assertTrue(bare.popup.orEmpty().none { it is KeyDef.Popup.Keyboard })
        assertTrue(bare.behaviors.none { it is KeyDef.Behavior.Swipe })
    }

    @Test
    fun theBottomRowsKeysAreWiredAsTheirViewsWere() {
        val k = nodes().mapValues { SceneKeyDef.of(it.value, object : SceneKeyDef.Table {}) }
        val space = k.getValue("space")
        assertTrue(space.isSpace && space.swipesBothWays)
        assertEquals(org.fcitx.fcitx5.android.scene.theme.SoundKey.SPACE, space.sound)
        val backspace = k.getValue("backspace")
        assertTrue(backspace.isBackspace)
        assertEquals(sym(FcitxKeyMapping.FcitxKey_BackSpace), backspace.behaviors.filterIsInstance<KeyDef.Behavior.Repeat>().single().action)
        val enter = k.getValue("enter")
        assertEquals(org.fcitx.fcitx5.android.scene.theme.SoundKey.ENTER, enter.sound)
        val menu = enter.popup.orEmpty().filterIsInstance<KeyDef.Popup.Menu>().single()
        assertEquals(listOf(KeyAction.NewlineAction, KeyAction.PickerSwitchAction()), menu.items.map { it.action })
        assertEquals(KeyAction.HostKeyAction("'"), k.getValue("apostrophe").behaviors.filterIsInstance<KeyDef.Behavior.Press>().single().action)
    }

    private class Counted(override val key: String, val text: (String) -> String?) : LayoutSource {
        val asked = mutableListOf<String>()

        override fun text(id: String): String? = text.invoke(id).also { asked += id }
    }

    private fun sources(source: LayoutSource, fallback: LayoutSource, check: () -> Unit) {
        val (s, f) = SceneLayouts.source to SceneLayouts.fallback
        try {
            SceneLayouts.source = { source }
            SceneLayouts.fallback = { fallback }
            check()
        } finally {
            SceneLayouts.source = s
            SceneLayouts.fallback = f
        }
    }

    // read once a process from each source, by its key and the layout's id; one missing or unreadable falls back to the app's own
    @Test
    fun aLayoutReadOnceFromEachSourceTheAppsOwnWhereTheSourcesDoesNotRead() {
        for (id in listOf("qwerty", "k14", "k18")) assertNotNull(id, SceneLayouts.of(context, id))
        assertEquals(setOf("grouped-bottom"), SceneLayouts.of(context, "k14")!!.fragments.keys)
        val builtIn = BuiltInLayouts(context)
        val app = Counted(BuiltInLayouts.KEY, builtIn::text)
        val pack = Counted("pack") { id -> if (id == "k14") "<keyboard/>" else builtIn.text(id) }
        sources(pack, app) {
            val k14 = SceneLayouts.of(context, "k14")!!
            assertTrue(k14.layout.parts.isNotEmpty())
            assertEquals(k14, SceneLayouts.of(context, "k14"))
            assertEquals(listOf("k14"), pack.asked)
            assertEquals(listOf("k14", "grouped-bottom"), app.asked)
            assertNotNull(SceneLayouts.of(context, "k18"))
            assertEquals(listOf("k14", "k18", "grouped-bottom"), pack.asked)
            assertEquals(listOf("k14", "grouped-bottom"), app.asked)
            assertNull(SceneLayouts.of(context, "not-moved"))
            assertNull(SceneLayouts.of(context, "not-moved"))
            assertEquals(listOf("k14", "k18", "grouped-bottom", "not-moved"), pack.asked)
            assertEquals(listOf("k14", "grouped-bottom", "not-moved"), app.asked)
            SceneLayouts.invalidate("pack")
            SceneLayouts.of(context, "k14")
            SceneLayouts.of(context, "k18")
            assertEquals(listOf("k14", "k18", "grouped-bottom", "not-moved", "k14", "k18", "grouped-bottom"), pack.asked)
            assertEquals(listOf("k14", "grouped-bottom", "not-moved"), app.asked)
            SceneLayouts.invalidate()
            SceneLayouts.of(context, "k14")
            assertEquals(listOf("k14", "grouped-bottom", "not-moved", "k14", "grouped-bottom"), app.asked)
        }
        // a source that throws: none from it; the app's own the one step back
        sources(Counted("throws") { error("no file") }, app) { assertNotNull(SceneLayouts.of(context, "k18")) }
        sources(Counted(BuiltInLayouts.KEY) { error("no file") }, Counted(BuiltInLayouts.KEY, builtIn::text)) { assertNull(SceneLayouts.of(context, "k18")) }
        assertTrue(BuiltInLayouts.has("k14") && BuiltInLayouts.has("qwerty") && !BuiltInLayouts.has("not-moved"))
    }

    // a moved keyboard whose layout does not read draws nothing: not one key, no view of a key shown, logged once
    @Test
    fun aMovedKeyboardWhoseLayoutDoesNotReadDrawsNothing() {
        val logged = mutableListOf<String>()
        val tree = object : timber.log.Timber.Tree() {
            override fun log(priority: Int, tag: String?, message: String, t: Throwable?) {
                if (priority >= android.util.Log.WARN) logged += message
            }
        }
        timber.log.Timber.plant(tree)
        try {
            sources(Counted("pack") { "<keyboard/>" }, Counted(BuiltInLayouts.KEY) { "<keyboard/>" }) {
                val keyboards = listOf(
                    GroupedKeyboard(context, TestThemes.PixelLight).laidOut(),
                    GroupedKeyboard(context, TestThemes.PixelLight, NineKeyLetters.G18).laidOut(),
                    TextKeyboard(context, TestThemes.PixelLight).laidOut(),
                    TextKeyboard(context, TestThemes.PixelLight).laidOut(),
                    // a theme not the built-in: no scene is no theme's fault, the built-in's not tried (no warning)
                    TextKeyboard(context, TestThemes.MaterialLight).laidOut(),
                )
                for (k in keyboards) {
                    val canvas = KeyboardHarness.all(k).filterIsInstance<KeyboardCanvasView>().single()
                    assertEquals(View.VISIBLE, canvas.visibility)
                    assertTrue(KeyboardHarness.keysOf(k).isEmpty())
                }
                // each layout's two readings logged once a process; no theme blamed
                assertEquals(logged.toString(), 2 * 3, logged.count { it.startsWith("scene layout") })
                assertTrue(logged.toString(), logged.none { "of theme" in it })
            }
        } finally {
            timber.log.Timber.uproot(tree)
        }
    }
}
