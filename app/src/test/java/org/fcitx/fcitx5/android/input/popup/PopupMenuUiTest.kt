/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.popup

import android.graphics.Rect
import android.view.View
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.data.theme.TestThemes
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.keyboard.KeyAction
import org.fcitx.fcitx5.android.input.keyboard.KeyDef
import org.fcitx.fcitx5.android.input.keyboard.canvas.PopupSceneView
import org.fcitx.fcitx5.android.input.keyboard.canvas.PopupScenes
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneIcons
import org.fcitx.fcitx5.android.scene.KeyState
import org.fcitx.fcitx5.android.scene.Op
import org.fcitx.fcitx5.android.scene.engine.TextMeasurer
import org.fcitx.fcitx5.android.input.shortcut.EditMenuLayout
import androidx.core.view.accessibility.AccessibilityNodeInfoCompat
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config

/** Picked as a long press's keys are ([PopupFocus]): by how far the finger moves from where it started. */
@RunWith(RobolectricTestRunner::class)
// the canvas's scenes read the theme's look (ThemeManager, so AppPrefs)
@Config(application = FcitxApplication::class)
class PopupMenuUiTest {

    private val items = Array(3) {
        KeyDef.Popup.Menu.Item("$it", android.R.drawable.ic_menu_add, KeyAction.HostKeyAction("$it"))
    }
    private val trigger = Rect(480, 500, 520, 550)
    private var moved = 0

    private fun menu(
        items: Array<KeyDef.Popup.Menu.Item> = this.items,
        fixed: PopupMenuUi.Fixed? = null,
        measuring: (TextMeasurer) -> TextMeasurer = { it },
        refusing: () -> Boolean = { false },
        disabled: Set<Int> = emptySet(),
    ) = PopupMenuUi(
        ctx = RuntimeEnvironment.getApplication(),
        theme = TestThemes.PixelDark,
        outerBounds = Rect(0, 0, 1000, 600),
        triggerBounds = trigger,
        items = items,
        onFocusMoved = { moved++ },
        fixed = fixed,
        scenes = PopupScenes(View(RuntimeEnvironment.getApplication()), TestThemes.PixelDark, measuring, refusing),
        disabled = disabled,
    )

    private val words = arrayOf("关", "拼音", "注音符号").map { KeyDef.Popup.Menu.Item(it, 0, KeyAction.CommitAction(it)) }.toTypedArray()

    // 48 dp square; Robolectric's density is 1
    private val step = 48 * PopupFocus.STEP

    @Test
    fun aStepAcrossFocusesTheNextItemOnce() {
        val ui = menu()
        val first = ui.onTrigger()
        // where the finger is as the menu opens is where it starts; the key's own coordinates, as BaseKeyboard passes them
        ui.changeFocus(20f, 25f)
        assertEquals(first, ui.onTrigger())
        assertEquals(0, moved)
        ui.changeFocus(20f + step, 25f)
        assertNotEquals(first, ui.onTrigger())
        assertEquals(1, moved)
        ui.changeFocus(20f + step + 1, 25f)
        assertEquals(1, moved)
    }

    @Test
    fun downOffTheKeyPicksNothingTillBackUpOnIt() {
        val ui = menu()
        ui.changeFocus(10f, trigger.height() - 5f)
        ui.changeFocus(10f, trigger.height() - 1f)
        val first = ui.onTrigger()
        ui.changeFocus(10f, trigger.height() + 1f)
        assertEquals(null, ui.onTrigger())
        assertEquals(0, moved)
        ui.changeFocus(10f, trigger.height() - 5f)
        assertEquals(first, ui.onTrigger())
        assertEquals(1, moved)
    }

    // the edit menu or 选输入法 a swipe down opened: the finger below the key, back up onto it cancels
    @Test
    @Uat("KB-115", "KB-551")
    fun aFixedMenuOpenedDownCancelsBackUpOnTheKeyNotGoingOnDown() {
        val ui = menu(fixed = PopupMenuUi.Fixed(start = 1, down = true))
        val first = ui.onTrigger()
        ui.changeFocus(20f, trigger.height() + 30f)
        ui.changeFocus(20f, trigger.height() + 300f)
        assertEquals(first, ui.onTrigger())
        ui.changeFocus(20f + step + 10f, trigger.height() + 200f)
        assertNotEquals(first, ui.onTrigger())
        ui.changeFocus(20f, trigger.height() - 1f)
        assertEquals(null, ui.onTrigger())
        ui.changeFocus(20f, trigger.height() + 30f)
        assertEquals(first, ui.onTrigger())
    }

    @Test
    fun onTheCanvasTheItemInFocusIsDrawnSelected() {
        val ui = menu()
        val view = ui.root as PopupSceneView
        fun selected() = view.scene!!.keys.filter { KeyState.Selected in it.states }.map { it.label }
        val first = (ui.onTrigger() as KeyAction.HostKeyAction).act
        assertEquals(listOf(first), selected())
        ui.changeFocus(20f, 25f)
        ui.changeFocus(20f + step, 25f)
        val next = (ui.onTrigger() as KeyAction.HostKeyAction).act
        assertNotEquals(first, next)
        assertEquals(listOf(next), selected())
        assertEquals(3, view.scene!!.keys.size)
        val icon = view.scene!!.keys.first().ops(false).filterIsInstance<Op.Icon>().single()
        assertEquals(android.R.drawable.ic_menu_add, SceneIcons.of(icon.name))
    }

    @Test
    fun onTheCanvasWordsAreInPillsAsTheViews() {
        val view = menu(items = words).root as PopupSceneView
        val keys = view.scene!!.keys
        assertEquals(words.map { it.label }.sorted(), keys.mapNotNull { it.label }.sorted())
        // the views' pill, (48 * 1.75).toInt()
        assertEquals(listOf(84.0), keys.map { it.bounds.right - it.bounds.left }.distinct())
        for (k in keys) {
            val ops = k.ops(false)
            assertTrue(ops.none { it is Op.Icon })
            assertEquals(k.label, ops.filterIsInstance<Op.Text>().single().text)
        }
    }

    // a theme's "drawable:<id>" names no resource that may not be there for the painter to look up (and throw)
    @Test
    fun aDrawablesNameReadsBackOnlyAsAMenuGaveIt() {
        val id = android.R.drawable.ic_menu_delete
        assertEquals(null, SceneIcons.of("drawable:$id"))
        assertEquals(null, SceneIcons.of("drawable:2147483647"))
        val name = SceneIcons.nameOf(id)
        assertEquals("drawable:$id", name)
        assertEquals(id, SceneIcons.of(name))
    }

    @Test
    fun onTheCanvasAMenusWordsAreAmongThePopupsChoices() {
        val view = menu(items = words).root as PopupSceneView
        val choices = KeyboardHarness.sceneChoices(view, Rect(10, 20, 10, 20))
        assertEquals(view.scene!!.keys.sortedBy { it.bounds.left }.map { it.label }, choices.map { it.text })
        val k = view.scene!!.keys.first { it.label == choices[0].text }
        assertEquals(10 + view.outset.left + k.bounds.left.toInt(), choices[0].box.left)
        assertEquals(emptyList<KeyboardHarness.PopupKey>(), KeyboardHarness.sceneChoices(menu().root as PopupSceneView, Rect()))
    }

    @Test
    fun onTheCanvasTheEditMenuKeepsItsPlaceAndItsDisabled() {
        val at = EditMenuLayout.Spot(300, 100)
        val fixed = PopupMenuUi.Fixed(start = 0, at = at)
        val ui = menu(fixed = fixed, disabled = setOf(1))
        assertEquals(at.left - trigger.left to at.top - trigger.top, ui.offsetX to ui.offsetY)
        val keys = (ui.root as PopupSceneView).scene!!.keys
        assertEquals(listOf("0", "1", "2"), keys.map { it.label })
        assertEquals(listOf(false, true, false), keys.map { KeyState.Disabled in it.states })
        assertEquals(listOf(true, false, false), keys.map { KeyState.Selected in it.states })
        val lifted = menu()
        assertEquals(-52, lifted.offsetY)
    }

    @Test
    fun onTheCanvasTalkBackReadsEachItem() {
        val ui = menu(fixed = PopupMenuUi.Fixed(start = 0), disabled = setOf(2))
        val nodes = (ui.root as PopupSceneView).spokenKeys()
        assertEquals(listOf("0", "1", "2"), nodes.map { it.contentDescription.toString() })
        assertEquals(listOf(true, false, false), nodes.map { it.isSelected })
        assertEquals(listOf(true, true, false), nodes.map { it.isEnabled })
        assertTrue(nodes.all { !it.getBoundsInParentCompat().isEmpty })
    }

    // not clickable (picked as the finger lifts)
    @Test
    fun onTheCanvasEachCellIsToldAsItsViewWas() {
        for (cells in listOf(items, words)) {
            val ui = menu(items = cells)
            val canvas = ui.root as PopupSceneView
            org.robolectric.Robolectric.buildActivity(android.app.Activity::class.java).setup().get().setContentView(canvas)
            val nodes = canvas.spokenKeys().sortedBy { it.contentDescription.toString() }
            assertEquals(cells.size, nodes.size)
            assertTrue(nodes.all { it.className == "android.widget.TextView" || it.className == "android.widget.ImageView" })
            assertTrue(nodes.none { it.isClickable || it.isLongClickable })
            val read = AccessibilityNodeInfoCompat.MOVEMENT_GRANULARITY_CHARACTER or
                AccessibilityNodeInfoCompat.MOVEMENT_GRANULARITY_WORD or AccessibilityNodeInfoCompat.MOVEMENT_GRANULARITY_PARAGRAPH
            for (node in nodes) assertEquals(read, node.movementGranularities)
            // its events sent: TalkBack on
            org.robolectric.Shadows.shadowOf(canvas.context.getSystemService(android.view.accessibility.AccessibilityManager::class.java)).setEnabled(true)
            val provider = canvas.accessibilityNodeProvider!!
            val keys = canvas.scene!!.keys
            for (node in nodes) {
                val said = node.contentDescription.toString()
                val id = keys.indexOfFirst { k -> (k.a11y ?: k.label) == said }
                val chars = android.os.Bundle().apply {
                    putInt(AccessibilityNodeInfoCompat.ACTION_ARGUMENT_MOVEMENT_GRANULARITY_INT, AccessibilityNodeInfoCompat.MOVEMENT_GRANULARITY_CHARACTER)
                }
                val steps = listOf(true, true, true, true, false, false, false, false)
                    .map { if (it) AccessibilityNodeInfoCompat.ACTION_NEXT_AT_MOVEMENT_GRANULARITY else AccessibilityNodeInfoCompat.ACTION_PREVIOUS_AT_MOVEMENT_GRANULARITY }
                val nodeSaid = steps.map { provider.performAction(id, it, chars) }
                val n = said.length.coerceAtMost(4)
                assertEquals(said, List(n) { true } + List(4 - n) { false } + List(n) { true } + List(4 - n) { false }, nodeSaid)
            }
        }
    }

    @Test
    fun onTheCanvasWhatCannotBeMadeIsNotShownOrMoved() {
        assertTrue(menu(items = words, measuring = { TextMeasurer { _, _, _, _ -> error("no font") } }).unmade)
        var broken = false
        val ui = menu(items = words, refusing = { broken })
        assertFalse(ui.unmade)
        val view = ui.root as PopupSceneView
        val drawn = view.scene
        val first = ui.onTrigger()
        broken = true
        ui.changeFocus(20f, 25f)
        ui.changeFocus(20f + 84 * PopupFocus.STEP, 25f)
        assertSame(drawn, view.scene)
        assertEquals(first, ui.onTrigger())
        assertEquals(0, moved)
    }

    @Suppress("DEPRECATION")
    private fun AccessibilityNodeInfoCompat.getBoundsInParentCompat() = Rect().also(::getBoundsInParent)
}
