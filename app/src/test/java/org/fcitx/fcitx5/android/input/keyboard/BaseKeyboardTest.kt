/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import android.os.SystemClock
import android.view.MotionEvent
import android.view.ViewConfiguration
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.keyboard.BaseKeyboard.SwipeChoice
import org.fcitx.fcitx5.android.input.popup.PopupAction
import org.fcitx.fcitx5.android.input.popup.PopupActionListener
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.input.shortcut.KeyShortcut
import org.fcitx.fcitx5.android.input.shortcut.KeyShortcuts
import org.fcitx.fcitx5.android.uat.PrefsRule
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** What a letter's swipe types: the key's own, the long press's first, or nothing where that long press is off. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class BaseKeyboardTest {

    @get:Rule
    val prefs = PrefsRule()

    private class Told(val h: KeyboardHarness, val board: TextKeyboard) {
        val actions = mutableListOf<KeyAction>()
        val popups = mutableListOf<PopupAction>()

        init {
            val keys = board.keyActionListener
            val pops = board.popupActionListener
            board.keyActionListener = KeyActionListener { a, from -> actions += a; keys?.onKeyAction(a, from) }
            board.popupActionListener = PopupActionListener { popups += it; pops?.onPopupAction(it) }
        }

        // [rows] of the key's height down (up when negative): 0.8, some 44 dp, past the 36 dp threshold
        fun drag(id: String, rows: Float) {
            val k = h.keyNamed(id)
            h.swipe(k, 0f, k.height * rows)
        }

        /**
         * From the key's middle, [keys] of its width across (left when negative), the way a fast finger rolls off it.
         * [liftOnly]: no move where it lifts, as KB-140's `input motionevent` on the device.
         */
        fun roll(id: String, keys: Float, liftOnly: Boolean = false): List<KeyAction> {
            actions.clear()
            val k = h.keyNamed(id)
            val x = k.width / 2f
            val y = k.height / 2f
            h.touch(k, KeyboardHarness.Touch(x, y), KeyboardHarness.Touch(x + k.width * keys / 2, y, 16), KeyboardHarness.Touch(x + k.width * keys, y, 16), liftOnly = liftOnly)
            return actions.toList()
        }
    }

    private fun <T> told(done: (Told) -> T): T = KeyboardHarness(im = KeyboardHarness.PINYIN).start().use { h ->
        done(Told(h, KeyboardHarness.all(h.inputView).filterIsInstance<TextKeyboard>().first()))
    }

    @Test
    fun aSwipeTypesTheKeysOwnTheFirstOrNothing() {
        val own = KeyAction.HostKeyAction("1")
        assertEquals(own to KeyActionListener.Source.Keyboard, SwipeChoice.BuiltIn.typed(own))
        assertNull("its long press turned off", SwipeChoice.None.typed(own))
        val first = KeyAction.CommitAction("qu")
        assertEquals(first to KeyActionListener.Source.Popup, SwipeChoice.Output(first, "qu").typed(own))
    }

    @Test
    fun theSwipesPreviewIsWhatItTypes() {
        assertEquals("1", SwipeChoice.BuiltIn.preview("1"))
        assertEquals("nothing, as nothing is typed", "", SwipeChoice.None.preview("1"))
        assertEquals("é", SwipeChoice.Output(KeyAction.HostKeyAction("é"), "é").preview("1"))
    }

    // a space long press that does nothing took the touch from a slow drag
    @Test
    fun aSpaceLongPressThatDoesNothingLeavesTheSwipeBe() {
        assertFalse(spaceLongPressTakesTouch(SpaceLongPressBehavior.None, voiceReady = true, inPasswordField = false))
        assertTrue(spaceLongPressTakesTouch(SpaceLongPressBehavior.Enumerate, voiceReady = true, inPasswordField = false))
        assertTrue(spaceLongPressTakesTouch(SpaceLongPressBehavior.Voice, voiceReady = true, inPasswordField = false))
        assertFalse("no talking in a password", spaceLongPressTakesTouch(SpaceLongPressBehavior.Voice, voiceReady = true, inPasswordField = true))
        assertFalse("no voice pack", spaceLongPressTakesTouch(SpaceLongPressBehavior.Voice, voiceReady = false, inPasswordField = false))
        assertTrue("another behaviour needs no pack", spaceLongPressTakesTouch(SpaceLongPressBehavior.Enumerate, voiceReady = false, inPasswordField = false))
    }

    // hold to talk follows the finger holding the space
    @Test
    fun theSpacesLongPressCarriesTheFingersPointer() {
        told { t ->
            prefs.set(AppPrefs.getInstance().keyboard.spaceKeyLongPressBehavior, SpaceLongPressBehavior.Enumerate)
            val h = t.h
            val space = h.keyNamed("space")
            val root = IntArray(2).also(h.inputView::getLocationInWindow)
            val props = arrayOf(MotionEvent.PointerProperties().apply { id = 3; toolType = MotionEvent.TOOL_TYPE_FINGER })
            val at = arrayOf(MotionEvent.PointerCoords().apply { x = space.bounds.exactCenterX() - root[0]; y = space.bounds.exactCenterY() - root[1] })
            val down = SystemClock.uptimeMillis()
            fun send(action: Int) = MotionEvent.obtain(down, SystemClock.uptimeMillis(), action, 1, props, at, 0, 0, 1f, 1f, 0, 0, 0, 0)
                .also { h.inputView.dispatchTouchEvent(it); it.recycle() }
            send(MotionEvent.ACTION_DOWN)
            h.after(ViewConfiguration.getLongPressTimeout() + 500L)
            assertTrue(t.actions.toString(), KeyAction.SpaceLongPressAction(pointer = 3) in t.actions)
            send(MotionEvent.ACTION_UP)
        }
    }

    // a long press that takes the touch (Enumerate; Voice with its pack): a slow drag past the slop, then held past
    // the delay, is a swipe, its long press never fired
    @Test
    fun aSlowDragOnTheSpaceKeepsTheLongPressFromFiring() {
        for (behavior in listOf(SpaceLongPressBehavior.Enumerate, SpaceLongPressBehavior.Voice)) told { t ->
            prefs.set(AppPrefs.getInstance().keyboard.spaceKeyLongPressBehavior, behavior)
            val h = t.h
            val space = h.keyNamed("space")
            val root = IntArray(2).also(h.inputView::getLocationInWindow)
            val x0 = space.bounds.exactCenterX() - root[0]
            val y0 = space.bounds.exactCenterY() - root[1]
            val slop = ViewConfiguration.get(h.inputView.context).scaledTouchSlop
            val down = SystemClock.uptimeMillis()
            fun send(action: Int, x: Float) = MotionEvent.obtain(down, SystemClock.uptimeMillis(), action, x, y0, 0)
                .also { h.inputView.dispatchTouchEvent(it); it.recycle() }
            send(MotionEvent.ACTION_DOWN, x0)
            for (i in 1..4) {
                h.after(50L)
                send(MotionEvent.ACTION_MOVE, x0 + slop * i)
            }
            h.after(ViewConfiguration.getLongPressTimeout() + 500L)
            assertTrue("$behavior: ${t.actions}", t.actions.none { it is KeyAction.SpaceLongPressAction })
            send(MotionEvent.ACTION_UP, x0 + slop * 4)
        }
    }

    // the slots at their default: a's select all down, its first up; s with nothing down a tap
    @Test
    @Uat("KB-61")
    fun aLettersSwipeDownIsItsShortcutAndUpItsFirst() = told { t ->
        t.drag("a", 0.8f)
        assertEquals(listOf(KeyAction.ShortcutAction(KeyShortcut.Command(KeyCommand.SelectAll))), t.actions.filterIsInstance<KeyAction.ShortcutAction>())
        t.actions.clear()
        t.drag("s", 0.8f)
        assertEquals("nothing down there: a tap", listOf("s"), t.actions.filterIsInstance<KeyAction.HostKeyAction>().map { it.act })
        t.actions.clear()
        t.drag("a", -0.8f)
        assertTrue("its first, no shortcut: ${t.actions}", t.actions.isNotEmpty() && t.actions.none { it is KeyAction.ShortcutAction })
        t.actions.clear()
        t.board.inPasswordField = true
        t.drag("c", 0.8f)
        assertEquals("no copy of a password, nor a c", emptyList<KeyAction>(), t.actions.filter { it is KeyAction.ShortcutAction || it is KeyAction.HostKeyAction })
    }

    @Test
    @Uat("KB-62")
    fun theSpaceUpIsTheEditMenuAndTheBackspaceUpAndDownClearAndRestore() = told { t ->
        t.drag("space", -0.8f)
        assertTrue(t.popups.toString(), t.popups.any { it is PopupAction.ShowEditMenuAction })
        t.actions.clear()
        t.drag("backspace", -0.8f)
        t.drag("backspace", 0.8f)
        assertEquals(
            listOf(KeyCommand.Clear, KeyCommand.Restore),
            t.actions.filterIsInstance<KeyAction.ShortcutAction>().map { (it.shortcut as KeyShortcut.Command).command },
        )
    }

    @Test
    @Uat("KB-63")
    fun aKeysOwnTextShortcutIsWhatItsSwipeRuns() {
        prefs.setShortcuts(KeyShortcuts.Empty.with("full/q", KeyShortcut.Text("你好")))
        told { t ->
            t.drag("q", 2f)
            assertEquals(listOf(KeyAction.ShortcutAction(KeyShortcut.Text("你好"))), t.actions.filterIsInstance<KeyAction.ShortcutAction>())
        }
    }

    @Test
    fun aSwipeTheOtherWayTypesTheLetterOnce() {
        prefs.setLayers(SwipeLayersChoice.SymbolDownOnly)
        for ((what, rows) in listOf("just past the threshold" to -0.8f, "far off the key" to -2f)) {
            told { t ->
                t.drag("q", rows)
                assertEquals(what, listOf("q"), t.actions.filterIsInstance<KeyAction.HostKeyAction>().map { it.act })
            }
        }
    }

    // a letter rolled off toward the next key is the letter pressed, till a key away; ↵ slid off is taken back
    @Test
    @Uat("KB-140")
    fun aLetterRolledOffItsKeyTypesItTillAKeyAway() = told { t ->
        fun typed(actions: List<KeyAction>) = actions.filterIsInstance<KeyAction.HostKeyAction>().map { it.act }
        for (liftOnly in listOf(false, true)) {
            val how = if (liftOnly) ", no move where it lifts" else ""
            assertEquals("0.4 of a key past its edge, over h$how", listOf("g"), typed(t.roll("g", 0.9f, liftOnly)))
            assertEquals("a key and a bit away$how", emptyList<KeyAction>(), t.roll("g", 1.2f, liftOnly))
            assertEquals("↵ half a key off$how", emptyList<KeyAction>(), t.roll("enter", -1f, liftOnly))
        }
    }

    // its lift alone just past the edge, within the slop, as before
    @Test
    fun aFunctionKeyLiftedJustPastItsEdgeStillTaps() = told { t ->
        t.actions.clear()
        val k = t.h.keyNamed("enter")
        t.h.touch(k, KeyboardHarness.Touch(k.width / 2f, k.height / 2f), KeyboardHarness.Touch(-4f * t.h.inputView.resources.displayMetrics.density, k.height / 2f, 16), liftOnly = true)
        assertTrue(t.actions.toString(), t.actions.isNotEmpty())
    }

    // pressed, with its bubble, as long as the lift would type it; a key away neither, swipes on or off
    @Test
    fun aLetterLooksPressedTillAKeyAway() {
        for (on in listOf(true, false)) {
            prefs.setWays(up = on, down = on)
            told { t ->
                val k = t.h.keyNamed("g")
                val y = k.height / 2f
                val f = t.h.finger(k, KeyboardHarness.Touch(k.width / 2f, y))
                f.move(KeyboardHarness.Touch(k.width * 1.4f, y))
                assertTrue("swipes $on: 0.9 of a key", t.h.keyNamed("g").pressed)
                t.popups.clear()
                f.move(KeyboardHarness.Touch(k.width * 1.7f, y))
                assertFalse("swipes $on: 1.2 keys", t.h.keyNamed("g").pressed)
                assertTrue("swipes $on: ${t.popups}", t.popups.any { it is PopupAction.DismissAction })
                t.actions.clear()
                f.up(KeyboardHarness.Touch(k.width * 1.7f, y))
                assertEquals(emptyList<KeyAction>(), t.actions)
            }
        }
    }

    // a key away first, then up past the threshold: the lift is the swipe's, so the look and the bubble come back
    @Test
    fun aSwipeUpAfterTheTapWentShowsItAgain() = told { t ->
        val k = t.h.keyNamed("g")
        val dp = t.h.inputView.resources.displayMetrics.density
        val x = k.width / 2f
        val y = k.height / 2f
        val f = t.h.finger(k, KeyboardHarness.Touch(x, y))
        f.move(KeyboardHarness.Touch(x + k.width * 1.05f, y - 10 * dp))
        assertFalse("a key away", t.h.keyNamed("g").pressed)
        t.popups.clear()
        f.move(KeyboardHarness.Touch(x + k.width * 1.05f, y - 40 * dp))
        assertTrue("up past the threshold", t.h.keyNamed("g").pressed)
        assertTrue(t.popups.toString(), t.popups.any { it is PopupAction.PreviewAction })
        t.actions.clear()
        f.up(KeyboardHarness.Touch(x + k.width * 1.05f, y - 40 * dp))
        assertTrue("the swipe's: ${t.actions}", t.actions.isNotEmpty())
    }

    @Test
    fun withSwipingOffALetterRolledOffItsKeyStillTypesIt() {
        prefs.setLayers(SwipeLayersChoice.Off)
        told { t ->
            assertEquals(listOf("g"), t.roll("g", 0.9f).filterIsInstance<KeyAction.HostKeyAction>().map { it.act })
            assertEquals(emptyList<KeyAction>(), t.roll("g", -1.2f))
        }
    }

    @Test
    fun withSwipingOffSlidingOffAKeyTypesNothing() {
        prefs.setLayers(SwipeLayersChoice.Off)
        told { t ->
            t.drag("q", -2f)
            assertEquals(emptyList<String>(), t.actions.filterIsInstance<KeyAction.HostKeyAction>().map { it.act })
        }
    }
}
