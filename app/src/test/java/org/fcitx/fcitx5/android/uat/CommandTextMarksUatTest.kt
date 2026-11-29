/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.SceneShownKey
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboard
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboards
import org.fcitx.fcitx5.android.input.keyboard.KeyboardStyle
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlot
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlots
import org.fcitx.fcitx5.android.scene.Op
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** A command's swipe set to 显示成文字 draws its short name on the keyboard, a function key's too; the rest stay icons. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class CommandTextMarksUatTest {

    @get:Rule
    val prefs = PrefsRule()

    private fun s(id: Int) = RuntimeEnvironment.getApplication().getString(id)

    private fun slots(vararg set: Triple<String, Boolean, KeyCommand>) {
        val s = set.fold(SwipeSlots.Default) { s, (key, up, c) -> s.with(key, up, SwipeSlot.Command(c, asText = true)) }
        prefs.set(AppPrefs.getInstance().internal.keySwipes, s.serialize())
    }

    private fun drawn(k: SceneShownKey) = k.node.ops(false).mapNotNull { (it as? Op.Text)?.text ?: (it as? Op.Icon)?.name }

    private fun KeyboardHarness.shown(label: String) = keys().filterIsInstance<SceneShownKey>().first { it.label == label }

    @Test
    @Uat("KB-119")
    fun aCommandSetAsTextDrawsItsNameTheOthersTheirIcons() {
        slots(Triple("full/c", false, KeyCommand.Copy), Triple("full/q", false, KeyCommand.Paste))
        KeyboardHarness().use { h ->
            h.start()
            val c = drawn(h.shown("c"))
            assertTrue("c: $c", s(R.string.shortcut_mark_copy) in c && "content-copy" !in c)
            val q = drawn(h.shown("q"))
            assertTrue("q: $q", s(R.string.shortcut_mark_paste) in q)
            val v = drawn(h.shown("v"))
            assertTrue("v, not set: $v", "content-paste" in v && s(R.string.shortcut_mark_paste) !in v)
        }
    }

    // Roboto's 「Paste」 measured 0.80 of itself on a 393 dp phone's key, 0.63 one-handed
    @Test
    @Uat("KB-120")
    fun aNameSqueezedPastReadingIsTheCommandsIcon() {
        slots(Triple("full/q", false, KeyCommand.Paste))
        assertEquals(listOf(true, false), listOf(null, KeyboardStyle.ONE_HANDED).map { "Paste" in drawnOn(it, "q") })
    }

    // 「输入法」: 0.68 there, 0.59 floating
    @Test
    @Uat("KB-120")
    @Config(qualifiers = "zh-rCN-w393dp-h851dp-port-440dpi")
    fun aChineseNameSqueezedPastReadingIsTheIconToo() {
        slots(Triple("full/w", false, KeyCommand.ChooseInputMethod))
        assertEquals(listOf(true, false), listOf(null, KeyboardStyle.FLOATING).map { "输入法" in drawnOn(it, "w") })
        drawnOn(KeyboardStyle.FLOATING, "w").let { assertTrue("floating w: $it", "choose-input-method" in it) }
    }

    private fun drawnOn(style: KeyboardStyle?, key: String): List<String> {
        style?.let { TestStyles.set(it) }
        try {
            return KeyboardHarness().use { h ->
                h.start()
                drawn(h.shown(key))
            }
        } finally {
            TestStyles.clear()
        }
    }

    @Test
    @Uat("KB-122")
    fun aFunctionKeysCommandAsTextToo() {
        slots(Triple(SwipeSlots.functionKey("backspace"), true, KeyCommand.Clear))
        KeyboardHarness().use { h ->
            h.start()
            val b = drawn(h.keyNamed("backspace") as SceneShownKey)
            assertTrue("⌫: $b", s(R.string.shortcut_mark_clear) in b && "delete-sweep" !in b)
            assertTrue("its down way not set, still the icon: $b", "restore" in b)
        }
    }

    @Test
    @Uat("KB-123")
    fun theNineKeysDrawTheNameToo() {
        slots(Triple("t9/2", false, KeyCommand.Copy))
        KeyboardHarness(keyboards = ImKeyboards.Chosen(pinyin = ImKeyboard.NINE_KEYS)).use { h ->
            h.start()
            val two = h.keys().filterIsInstance<SceneShownKey>().first { it.label.startsWith("ABC") || it.label == "2" }
            val d = drawn(two)
            assertTrue("2: $d", s(R.string.shortcut_mark_copy) in d)
            assertFalse("2: $d", "content-copy" in d)
        }
    }

    @Test
    @Uat("KB-141")
    fun aUsersOwnLabelIsDrawnOnEveryBoard() {
        val set = SwipeSlots.Default.with("full/c", false, SwipeSlot.Command(KeyCommand.Copy, asText = true, label = "Clip"))
            .with("full/x", false, SwipeSlot.Command(KeyCommand.Cut, asText = true, label = "剪下来"))
            .with("full/v", false, SwipeSlot.Command(KeyCommand.Paste, asText = true, label = "粘贴过来的那段文字"))
            .with("full/m", false, SwipeSlot.Text(MAIL, label = "邮箱"))
            .with(SwipeSlots.functionKey("backspace"), true, SwipeSlot.Command(KeyCommand.Clear, asText = true, label = "清空"))
            .with("t9/2", false, SwipeSlot.Command(KeyCommand.Copy, asText = true, label = "CP"))
        prefs.set(AppPrefs.getInstance().internal.keySwipes, set.serialize())
        KeyboardHarness().use { h ->
            h.start()
            val c = drawn(h.shown("c"))
            assertTrue("c, a word whole as a name: $c", "Clip" in c && s(R.string.shortcut_mark_copy) !in c && "content-copy" !in c)
            val x = drawn(h.shown("x"))
            assertTrue("x, three whole: $x", "剪下来" in x)
            val v = drawn(h.shown("v"))
            assertTrue("v, too long: cut to two and 「…」: $v", "粘贴…" in v)
            val m = drawn(h.shown("m"))
            assertTrue("m, a text's alias, not its first two: $m", "邮箱" in m && m.none { it.startsWith("s@") })
            // the alias is the face alone: the screen reader says the letter and its alt, no slot's (KeyNode.a11y), and the bubble the text
            val canvas = KeyboardHarness.boardCanvas(h.inputView)!!
            val said = canvas.accessibilityNodeProvider!!
                .createAccessibilityNodeInfo(canvas.scene!!.keys.indexOfFirst { it.id.equals("m", ignoreCase = true) })!!.contentDescription.toString()
            assertTrue("m said: $said", "邮箱" !in said && MAIL !in said)
            val key = h.shown("m")
            val finger = h.finger(key, h.at(key))
            for (i in 1..5) finger.move(h.at(key, dy = key.height * 0.3f * i, ms = 16))
            val bubble = h.popupChoices().map { it.text }.filter { it.isNotEmpty() }
            finger.up(h.at(key, dy = key.height * 1.5f))
            h.idle()
            assertEquals("m's bubble", listOf(MAIL), bubble)
            val b = drawn(h.keyNamed("backspace") as SceneShownKey)
            assertTrue("⌫: $b", "清空" in b && "delete-sweep" !in b)
        }
        KeyboardHarness(keyboards = ImKeyboards.Chosen(pinyin = ImKeyboard.NINE_KEYS)).use { h ->
            h.start()
            val two = drawn(h.keys().filterIsInstance<SceneShownKey>().first { it.label.startsWith("ABC") || it.label == "2" })
            assertTrue("2: $two", "CP" in two && "content-copy" !in two)
        }
    }

    private companion object {
        // nothing of its alias in it, so what is said can't hold the alias by chance
        const val MAIL = "s@x.cn"
    }
}
