/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import androidx.core.view.accessibility.AccessibilityNodeInfoCompat
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.InputMethodEntry
import org.fcitx.fcitx5.android.core.directBoot
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.ShownKey
import org.fcitx.fcitx5.android.input.keyboard.canvas.PopupSceneView
import org.fcitx.fcitx5.android.scene.KeyState
import org.fcitx.fcitx5.android.ui.main.MainActivity
import org.fcitx.fcitx5.android.ui.main.settings.SettingsRoute
import org.fcitx.fcitx5.android.utils.parcelable
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** The pencil over a long press's list, and the editor it opens. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class KeyListPencilTest {

    private var harness: KeyboardHarness? = null
    private val h get() = harness!!

    private fun start(im: InputMethodEntry = KeyboardHarness.PINYIN, board: ImKeyboard = ImKeyboard.FULL) {
        harness = KeyboardHarness(im = im, keyboards = ImKeyboards.Chosen(pinyin = board)).also { it.start() }
    }

    @After
    fun close() {
        harness?.close()
        lists.setValue("")
    }

    private val lists get() = AppPrefs.getInstance().internal.keyLists

    // null: no pencil; else whether it is picked
    private fun pencil(): Boolean? = KeyboardHarness.all(h.inputView).filterIsInstance<PopupSceneView>().filter { h.shown(it) }
        .flatMap { it.scene?.keys.orEmpty() }.firstOrNull { it.id == KeyboardHarness.PENCIL }?.let { KeyState.Selected in it.states }

    private fun dp(v: Float) = v * h.service.resources.displayMetrics.density

    private fun hold(k: ShownKey): Pair<Float, Float> {
        val at = k.bounds.exactCenterX() to k.bounds.exactCenterY()
        h.drag(k, at.first, at.second, holdMs = AppPrefs.getInstance().keyboard.longPressDelay.getValue() + 100L, steps = 1, lift = false)
        return at
    }

    private fun typed() = h.api.calls.filter { it.startsWith("sendKey") || it.startsWith("commit") }

    private fun opened() = shadowOf(RuntimeEnvironment.getApplication()).nextStartedActivity

    @Test
    @Uat("KB-550")
    fun aKeyOverTheListOpensItsEditor() {
        start()
        val (x, y) = hold(h.keyNamed("q"))
        val first = h.popupChoices().first { it.focused }.text
        assertEquals(false, pencil())
        // brought onto the first as drawn, it stays
        val drawn = h.popupChoices().first { it.focused }.box
        h.move(x, drawn.top + dp(2f))
        assertEquals(false, pencil())
        h.move(x + dp(60f), drawn.top - dp(2f))
        assertEquals(true, pencil())
        assertTrue(h.popupChoices().none { it.focused })
        h.move(x, y - dp(20f))
        assertEquals(false, pencil())
        assertEquals(first, h.popupChoices().first { it.focused }.text)
        h.move(x, drawn.top - dp(15f), lift = true)
        assertEquals(emptyList<String>(), typed())
        assertNull(pencil())
        val opened = opened()
        assertEquals(MainActivity::class.java.name, opened.component?.className)
        assertEquals(SettingsRoute.KeyList("full/q"), opened.parcelable<SettingsRoute>(MainActivity.EXTRA_SETTINGS_ROUTE))
    }

    @Test
    @Uat("KB-550")
    fun letGoWhereItOpenedTheFirstIsTyped() {
        start()
        val (x, y) = hold(h.keyNamed("q"))
        val first = h.popupChoices().first { it.focused }.text
        h.move(x, y, lift = true)
        assertTrue("${h.api.calls}", typed().any { "key=$first," in it })
        assertNull(opened())
    }

    @Test
    @Uat("KB-550")
    fun whatHasNoListOfItsOwnHasNoPencil() {
        start()
        hold(h.keyNamed("enter"))
        assertNull(pencil())
        h.release()
        // a later version's lists are left alone
        lists.setValue("@99\nfull/q\tset")
        hold(h.keyNamed("q"))
        assertTrue(h.popupChoices().isNotEmpty())
        assertNull(pencil())
        h.release()
        lists.setValue("")
        directBoot(true)
        try {
            hold(h.keyNamed("q"))
            assertNull(pencil())
            h.release()
        } finally {
            directBoot(false)
        }
    }

    @Test
    @Uat("AX-45")
    fun aScreenReaderEditsItFromTheKey() {
        start(board = ImKeyboard.NINE_KEYS)
        val canvas = KeyboardHarness.boardCanvas(h.inputView)!!
        val provider = canvas.accessibilityNodeProvider!!
        val said = h.service.getString(R.string.a11y_edit_key_list)
        val actions = canvas.scene!!.keys.withIndex().filter { it.value.a11y.isNotEmpty() }.associate { (i, k) ->
            k.id to (i to AccessibilityNodeInfoCompat.wrap(provider.createAccessibilityNodeInfo(i)!!).actionList.filter { it.id == R.id.key_edit_list })
        }
        listOf("enter", "space", "backspace").forEach { assertTrue(it, actions[it]?.second.orEmpty().isEmpty()) }
        val (two, edit) = actions.getValue("2")
        assertEquals(said, edit.single().label)
        assertTrue(provider.performAction(two, R.id.key_edit_list, null))
        h.idle()
        assertEquals(SettingsRoute.KeyList("t9/2"), opened().parcelable<SettingsRoute>(MainActivity.EXTRA_SETTINGS_ROUTE))
        assertEquals(emptyList<String>(), typed())
    }
}
