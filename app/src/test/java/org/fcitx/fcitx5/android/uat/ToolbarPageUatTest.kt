/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.os.Bundle
import android.os.SystemClock
import android.view.MotionEvent
import android.view.View
import android.view.accessibility.AccessibilityManager
import android.view.accessibility.AccessibilityNodeInfo
import android.widget.ScrollView
import android.widget.TextView
import androidx.core.os.bundleOf
import com.google.android.material.materialswitch.MaterialSwitch
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.rs.RustBarRules
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.bar.ToolbarButton
import org.fcitx.fcitx5.android.input.bar.ToolbarConfig
import org.fcitx.fcitx5.android.input.bar.ToolbarConfig.Place
import org.fcitx.fcitx5.android.ui.main.settings.SettingsRoute
import org.fcitx.fcitx5.android.ui.main.settings.ToolbarButtonsFragment
import org.fcitx.fcitx5.android.ui.main.settings.ToolbarEditor
import org.fcitx.fcitx5.android.ui.main.settings.ToolbarGrid
import org.fcitx.fcitx5.android.ui.main.settings.ToolbarRow
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import org.robolectric.shadows.ShadowDialog
import java.time.Duration

/** 工具栏按钮: the bar arranged on itself, by dragging or by the tap menu. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "zh-rCN-w393dp-h851dp-port-440dpi")
class ToolbarPageUatTest {

    @get:Rule
    val prefs = PrefsRule()

    private val stored get() = AppPrefs.getInstance().internal.toolbarButtons

    private val expand get() = AppPrefs.getInstance().internal.toolbarExpandButton

    private val even get() = AppPrefs.getInstance().internal.toolbarEvenSpacing

    private val room = ToolbarConfig.Room(1080, 110, menu = true)

    private fun now() = RustBarRules.toolbarPage(stored.getValue(), room)

    private fun page(from: String = "", act: Page.() -> Unit) {
        prefs.set(stored, from)
        SettingsHarness().use { st ->
            st.open(SettingsRoute.ToolbarButtons)
            Page(st).act()
        }
    }

    private class Page(val st: SettingsHarness) {
        val editor get() = views().filterIsInstance<ToolbarEditor>().first()
        val rows get() = views().filterIsInstance<ToolbarRow>().toList()
        val grids get() = views().filterIsInstance<ToolbarGrid>().toList()
        val scroll get() = views().filterIsInstance<ScrollView>().first()

        private fun views() = KeyboardHarness.all(st.activity.window.decorView)

        private var downAt = 0L

        fun touch(action: Int, x: Float, y: Float) {
            val at = SystemClock.uptimeMillis()
            if (action == MotionEvent.ACTION_DOWN) downAt = at
            val e = MotionEvent.obtain(downAt, at, action, x, y, 0)
            editor.dispatchTouchEvent(e)
            e.recycle()
            st.idle()
        }

        fun centre(v: View): Pair<Float, Float> {
            val (a, b) = IntArray(2).also(v::getLocationInWindow) to IntArray(2).also(editor::getLocationInWindow)
            return a[0] - b[0] + v.width / 2f to a[1] - b[1] + v.height / 2f
        }

        fun of(button: ToolbarButton) = centre(editor.viewOf(button)!!.first)

        fun slot(row: Int, at: Int): Pair<Float, Float> = centre(rows[row]).let { (_, y) -> rows[row].width * (at + 0.5f) / 10 to y }

        fun waits(ms: Long) {
            shadowOf(android.os.Looper.getMainLooper()).idleFor(Duration.ofMillis(ms))
        }

        fun hold(button: ToolbarButton) {
            val (x, y) = of(button)
            touch(MotionEvent.ACTION_DOWN, x, y)
            waits(HOLD)
        }

        fun drag(button: ToolbarButton, to: Pair<Float, Float>) {
            hold(button)
            touch(MotionEvent.ACTION_MOVE, to.first, to.second)
            touch(MotionEvent.ACTION_UP, to.first, to.second)
        }

        fun texts() = st.texts()

        fun says(words: String) = assertTrue(texts().toString(), texts().any { words in it })

        fun click(words: String) {
            views().first { it.isShown && it is TextView && it.text.toString() == words }.performClick()
            st.idle()
        }

        // a switch's whole line takes the tap
        fun row(switch: View) {
            (switch.parent as View).performClick()
            st.idle()
        }

        fun menu(button: ToolbarButton): List<View> {
            editor.viewOf(button)!!.first.performClick()
            st.idle()
            return lines()
        }

        fun lines(): List<View> = KeyboardHarness.all(ShadowDialog.getLatestDialog().window!!.decorView)
            .filter { it.hasOnClickListeners() && (it is TextView || it.contentDescription != null) }.toList()

        fun choose(button: ToolbarButton, words: String) {
            val lines = menu(button)
            lines.first { said(it).startsWith(words) }.performClick()
            st.idle()
        }

        fun said(line: View) = (line.contentDescription ?: (line as TextView).text).toString()
    }

    @Test
    @Uat("TB-390")
    fun aButtonHeldInThePanelIsDraggedOntoTheOpenBar() = page {
        hold(ToolbarButton.Theme)
        val (x, y) = slot(1, 2)
        touch(MotionEvent.ACTION_MOVE, x, y)
        says("放在这里，剪贴板会挪到面板")
        assertEquals("not till it is let go", "", stored.getValue())
        touch(MotionEvent.ACTION_UP, x, y)
        assertEquals(listOf(ToolbarButton.Undo, ToolbarButton.Theme, ToolbarButton.Redo, ToolbarButton.CursorMove, ToolbarButton.More), now().toolbar)
        assertEquals(ToolbarButton.Clipboard, now().overflow.first())
        says("主题放进展开栏了，剪贴板挪到了面板")
    }

    @Test
    @Uat("TB-390")
    fun aButtonOnTheBarGoesToEitherSideToThePanelAndAway() = page {
        drag(ToolbarButton.Undo, slot(0, 2))
        assertEquals(listOf(ToolbarButton.Undo), now().left)
        drag(ToolbarButton.Redo, slot(0, 5))
        assertEquals(ToolbarButton.Redo, now().pinned.first())
        drag(ToolbarButton.Redo, of(ToolbarButton.Floating))
        assertEquals("put there, the newest last", ToolbarButton.Redo, now().panel.last())
        drag(ToolbarButton.Emoji, centre(KeyboardHarness.all(st.activity.window.decorView).first { it is TextView && it.text.startsWith("已隐藏") }))
        assertTrue(ToolbarButton.Emoji in now().hidden)
        says("表情藏起来了")
    }

    @Test
    @Uat("TB-390")
    fun onTheBarAMoveLiftsAtOnceInThePanelItScrolls() = page {
        val (x, y) = of(ToolbarButton.Undo)
        touch(MotionEvent.ACTION_DOWN, x, y)
        touch(MotionEvent.ACTION_MOVE, x + 60, y)
        assertTrue(editor.holding)
        touch(MotionEvent.ACTION_CANCEL, x, y)
        val (px, py) = of(ToolbarButton.Theme)
        touch(MotionEvent.ACTION_DOWN, px, py)
        touch(MotionEvent.ACTION_MOVE, px, py - 100)
        waits(HOLD)
        assertFalse("a move there first is a scroll", editor.holding)
        touch(MotionEvent.ACTION_UP, px, py - 100)
        assertEquals("", stored.getValue())
    }

    @Test
    @Uat("TB-390")
    fun aDragThatEndsNowherePutsItBack() = page {
        drag(ToolbarButton.Undo, 200f to -40f)
        assertEquals("above the page", "", stored.getValue())
        drag(ToolbarButton.Theme, of(ToolbarButton.Floating))
        assertEquals("in the panel it came from", "", stored.getValue())
        hold(ToolbarButton.Undo)
        val (x, y) = slot(0, 2)
        touch(MotionEvent.ACTION_MOVE, x, y)
        touch(MotionEvent.ACTION_CANCEL, x, y)
        assertEquals("taken from the finger", "", stored.getValue())
        hold(ToolbarButton.Undo)
        touch(MotionEvent.ACTION_MOVE, x, y)
        st.recreate()
        assertEquals("turned meanwhile", "", stored.getValue())
        says("按住拖到想放的地方，或点一下选位置")
        assertFalse(editor.holding)
    }

    @Test
    @Uat("TB-390")
    fun aFullBarRefusesAnotherAtItsSides() {
        val full = "undo,redo,|,emoji,handwriting,voice,hide,|,theme,floating,keyboard,clipboard,globe,+"
        page(full) {
            hold(ToolbarButton.Undo)
            val (x, y) = slot(0, 4)
            touch(MotionEvent.ACTION_MOVE, x, y)
            says("两边满了，先拿一个下来")
            touch(MotionEvent.ACTION_UP, x, y)
            assertEquals(full, stored.getValue())
            assertEquals(listOf("放到左边，满了", "放到右边，满了", "展开后显示，要空出两格"), menu(ToolbarButton.Undo).map(::said).takeLast(5).take(3))
            assertTrue(lines().takeLast(5).take(3).none { it.isEnabled })
        }
    }

    // 12 with ⋯ on ten slots: evenly spaced the shut row has no free part to say it in, so it is red itself
    @Test
    @Uat("TB-396")
    fun theEvenlySpacedRowIsRedWhereItRefuses() {
        prefs.set(expand, false)
        prefs.set(even, true)
        page("undo,redo,|,emoji,handwriting,voice,hide,|,theme,floating,keyboard,clipboard,globe,+") {
            assertEquals(null, rows[0].foreground)
            hold(ToolbarButton.Undo)
            val (x, y) = slot(0, 4)
            touch(MotionEvent.ACTION_MOVE, x, y)
            says("两边满了，先拿一个下来")
            assertTrue(rows[0].foreground != null && rows[1].foreground == null)
            touch(MotionEvent.ACTION_UP, x, y)
            assertEquals(null, rows[0].foreground)
        }
    }

    // ten slots, eight pinned, ⋯ in the arrow's: the one free is not said to be none, and only the row that refuses is red
    @Test
    @Uat("TB-390")
    fun anOpenBarWithOneSlotFreeAsksForTwo() {
        val eight = "undo,redo,|,emoji,handwriting,voice,hide,|,theme,floating,clipboard,globe,+"
        page(eight) {
            hold(ToolbarButton.Undo)
            val (x, y) = slot(1, 5)
            touch(MotionEvent.ACTION_MOVE, x, y)
            says("展开后  现在没有能展开的")
            says("展开后放不下，要空出两格")
            assertEquals(listOf(emptyList(), listOf("要空出两格")), rows.map { row ->
                KeyboardHarness.all(row).filter { it is TextView && it.isShown }.map { (it as TextView).text.toString() }.filter { "放" !in it }.toList()
            })
            touch(MotionEvent.ACTION_UP, x, y)
            assertEquals(eight, stored.getValue())
            assertEquals(
                listOf("放到左边，一直显示", "放到右边，一直显示", "展开后显示，要空出两格"), menu(ToolbarButton.Undo).map(::said).takeLast(5).take(3),
            )
        }
    }

    @Test
    @Uat("TB-391")
    fun theTapMenuDoesAllADragDoes() = page {
        assertEquals(
            listOf("往左挪", "往右挪", "放到左边，一直显示", "放到右边，一直显示", "展开后显示", "放回面板", "隐藏"),
            menu(ToolbarButton.Clipboard).map(::said),
        )
        assertEquals("⋯ after it", listOf(true, true), lines().take(2).map { it.isEnabled })
        val ticked = lines().drop(2).filter { AccessibilityNodeInfo.obtain().apply(it::onInitializeAccessibilityNodeInfo).isChecked }
        assertEquals(listOf("展开后显示"), ticked.map(::said))
        lines()[0].performClick()
        st.idle()
        assertEquals(listOf(ToolbarButton.Undo, ToolbarButton.Redo, ToolbarButton.Clipboard, ToolbarButton.CursorMove), now().toolbar.dropLast(1))
        assertTrue("open still, for another step", ShadowDialog.getLatestDialog().isShowing)
        ShadowDialog.getLatestDialog().dismiss()

        choose(ToolbarButton.Clipboard, "放到左边")
        assertEquals(listOf(ToolbarButton.Clipboard), now().left)
        // on a full toolbar in the last slot there is, never past it where nobody would see it
        choose(ToolbarButton.Theme, "展开后显示")
        assertEquals(ToolbarButton.Theme, now().toolbar.dropLast(1).last())
        choose(ToolbarButton.Theme, "放回面板")
        assertTrue(ToolbarButton.Theme in now().panel)
        assertEquals("off the bar no steps", 5, menu(ToolbarButton.Theme).size)
    }

    @Test
    @Uat("TB-391")
    fun theArrowStaysAndSaysSo() = page {
        fixed(1).single().performClick()
        st.idle()
        says("固定在这里")
    }

    @Test
    @Uat("TB-391")
    fun aFaintButtonOnTheOpenBarTakesNoTap() = page {
        fun tap(v: View) {
            val (x, y) = centre(v)
            touch(MotionEvent.ACTION_DOWN, x, y)
            touch(MotionEvent.ACTION_UP, x, y)
        }
        tap(rows[1].let { r -> (0 until r.childCount).map(r::getChildAt) }.first { !it.isEnabled })
        assertNull(ShadowDialog.getLatestDialog())
        tap(editor.viewOf(ToolbarButton.Undo)!!.first)
        assertNotNull("a tap on one of its own", ShadowDialog.getLatestDialog())
    }

    // the arrow, where the row has it
    private fun Page.fixed(row: Int) = rows[row].let { r -> (0 until r.childCount).map(r::getChildAt) }
        .filter { "固定在这里" in it.contentDescription?.toString().orEmpty() }

    @Test
    @Uat("TB-394")
    fun moreGoesWhereAnyButtonDoesButItsOwnPanel() = page {
        val more = ToolbarButton.More
        assertEquals(
            listOf("往左挪", "往右挪", "放到左边，一直显示", "放到右边，一直显示", "展开后显示", "隐藏"), menu(more).map(::said),
        )
        assertEquals("the last", listOf(true, false), lines().take(2).map { it.isEnabled })
        lines()[0].performClick()
        st.idle()
        says("「更多」按钮往左挪了")
        assertEquals(listOf(ToolbarButton.Undo, ToolbarButton.Redo, ToolbarButton.CursorMove, more, ToolbarButton.Clipboard), now().toolbar)
        ShadowDialog.getLatestDialog().dismiss()
        click("撤销")
        assertEquals("", stored.getValue())

        drag(more, of(ToolbarButton.Floating))
        assertEquals("not in its own panel: back where it was", "", stored.getValue())
        drag(more, slot(0, 2))
        assertEquals(listOf(more), now().left)
        says("「更多」按钮在左边了")
        choose(more, "放到右边")
        assertEquals(more, now().pinned.first())
        choose(more, "隐藏")
        says("「更多」按钮藏起来了")
        assertTrue(more in now().hidden)
        assertEquals("its slot is another's", ToolbarButton.Globe, now().toolbar.last())
        click("撤销")
        assertEquals(more, now().pinned.first())
        choose(more, "隐藏")
        (st.page as ToolbarButtonsFragment).reset()
        st.idle()
        assertEquals(more, now().toolbar.last())
    }

    @Test
    @Uat("TB-394")
    fun moreMakesWayForNone() = page("undo,redo,cursor_move,clipboard,globe,more,|,emoji,handwriting,voice,hide") {
        hold(ToolbarButton.Theme)
        val (x, y) = slot(1, 2)
        touch(MotionEvent.ACTION_MOVE, x, y)
        says("放在这里，剪贴板会挪到面板")
        touch(MotionEvent.ACTION_UP, x, y)
        assertEquals(listOf(ToolbarButton.Undo, ToolbarButton.Theme, ToolbarButton.Redo, ToolbarButton.CursorMove, ToolbarButton.More), now().toolbar)
        assertEquals(listOf(ToolbarButton.Clipboard, ToolbarButton.Globe), now().overflow)
    }

    @Test
    @Uat("TB-394")
    fun withNothingToOpenThereIsNoArrow() = page("-undo,-redo,-cursor_move,-clipboard,-globe,|,emoji,hide,|,more,+,+undo") {
        assertTrue(fixed(0).isEmpty() && fixed(1).isEmpty())
        assertEquals("the left's have the arrow's slot", 0, editor.viewOf(ToolbarButton.More)!!.first.left)
        drag(ToolbarButton.Undo, slot(1, 4))
        assertEquals(listOf(ToolbarButton.Undo), now().toolbar)
        assertEquals(1, fixed(0).size)
        assertTrue(editor.viewOf(ToolbarButton.More)!!.first.left > 0)
        drag(ToolbarButton.More, slot(1, 5))
        choose(ToolbarButton.Undo, "隐藏")
        assertEquals(listOf(ToolbarButton.More), now().toolbar)
        assertTrue("alone, it is the arrow", fixed(0).isEmpty() && fixed(1).isEmpty())
        assertEquals(0, editor.viewOf(ToolbarButton.More)!!.first.left)
    }

    @Test
    @Uat("TB-392")
    fun eachChangeIsUndoneInTurnAndTheDefaultToo() = page("undo,redo,|,hide") {
        expand.setValue(false)
        prefs.set(even, true)
        choose(ToolbarButton.Undo, "隐藏")
        val hidden = stored.getValue()
        choose(ToolbarButton.Redo, "放到右边")
        val pinned = stored.getValue()
        (st.page as ToolbarButtonsFragment).reset()
        st.idle()
        says("已恢复默认")
        assertEquals("", stored.getValue())
        assertEquals("the switches with it", true to false, expand.getValue() to even.getValue())
        click("撤销")
        assertEquals(Triple(pinned, false, true), Triple(stored.getValue(), expand.getValue(), even.getValue()))
        st.recreate()
        click("撤销")
        assertEquals("turned between", hidden, stored.getValue())
        click("撤销")
        assertEquals("undo,redo,|,hide", stored.getValue())
        assertFalse("nothing more to undo", "撤销" in texts())
    }

    @Test
    @Uat("TB-396")
    fun theEvenSpacingShowsAtOnceIsDraggedAndWaitsForTheArrowsSwitch() = page("undo,|,emoji,voice,hide") {
        prefs.set(expand, true)
        prefs.set(even, false)
        fun lefts() = listOf(ToolbarButton.Emoji, ToolbarButton.Voice, ToolbarButton.Hide).map { editor.viewOf(it)!!.first.left }
        val wide = rows[0].width
        val sides = lefts()
        assertFalse(editor.even.isEnabled)
        says("关掉「显示展开按钮」后才能用")
        assertFalse("nor its line", (editor.even.parent as View).isEnabled)
        row(editor.expand)
        assertTrue(editor.even.isEnabled)
        assertEquals(sides, lefts())
        row(editor.even)
        assertTrue(even.getValue())
        val cell = wide / 10
        assertEquals(listOf(0, (wide - cell) / 2, wide - cell), lefts())
        // of four now, the second place
        drag(ToolbarButton.Undo, centre(rows[0]).let { (_, y) -> cell / 2 + (wide - cell) / 3f to y })
        val right = listOf(ToolbarButton.Emoji, ToolbarButton.Undo, ToolbarButton.Voice, ToolbarButton.Hide)
        assertEquals(right, now().pinned)
        assertEquals((0..3).map { it * (wide - cell) / 3 }, right.map { editor.viewOf(it)!!.first.left })
        row(editor.expand)
        assertTrue("kept", even.getValue())
        assertFalse(editor.even.isEnabled)
    }

    @Test
    @Uat("TB-392")
    fun theUndosAVersionWithoutTheSwitchesSavedComeBack() = page {
        prefs.set(expand, true)
        prefs.set(even, true)
        val saved = bundleOf("stored" to stored.getValue(), "undos" to arrayOf("undo,|,hide"))
        val shown = st.activity.supportFragmentManager.primaryNavigationFragment ?: st.activity.supportFragmentManager.fragments.first()
        val fragment = (listOf(shown) + shown.childFragmentManager.fragments).filterIsInstance<ToolbarButtonsFragment>().single()
        ToolbarButtonsFragment::class.java.getDeclaredMethod("restore", Bundle::class.java).apply { isAccessible = true }.invoke(fragment, saved)
        // the line drawn anew, with the undo
        fragment.fixedTapped()
        click("撤销")
        assertEquals(Triple("undo,|,hide", true, true), Triple(stored.getValue(), expand.getValue(), even.getValue()))
        assertFalse("nothing more to undo", "撤销" in texts())
    }

    @Test
    @Uat("TB-392")
    fun aChangeOnTheKeyboardIsShownAndNeverUndoneHere() = page {
        choose(ToolbarButton.Undo, "隐藏")
        val theirs = RustBarRules.toolbarMoved(stored.getValue(), ToolbarButton.Clipboard, Place.Left, room)!!.stored
        st.leaveAndReturn { stored.setValue(theirs) }
        assertFalse(texts().toString(), "撤销" in texts())
        assertTrue(editor.viewOf(ToolbarButton.Clipboard)!!.first.contentDescription.startsWith("剪贴板，左边"))
        choose(ToolbarButton.Redo, "放到右边")
        assertEquals("theirs kept", listOf(ToolbarButton.Clipboard), now().left)
    }

    // the arrow taken off is on the bar all the same for a screen reader
    @Test
    @Uat("TB-393")
    fun aScreenReaderTurnedOnMeanwhileHasItsArrowAsThePageIsBack() {
        prefs.set(expand, false)
        page {
            val before = editor.viewOf(ToolbarButton.Undo)!!.first.left
            val reader = shadowOf(RuntimeEnvironment.getApplication().getSystemService(AccessibilityManager::class.java))
            try {
                st.leaveAndReturn { reader.setTouchExplorationEnabled(true) }
                assertTrue("after the arrow", editor.viewOf(ToolbarButton.Undo)!!.first.left > before)
            } finally {
                reader.setTouchExplorationEnabled(false)
            }
        }
    }

    @Test
    @Uat("TB-393")
    fun theHiddenAreFoundAndBroughtBack() = page {
        assertTrue(texts().toString(), texts().any { it.startsWith("已隐藏（6）") })
        assertEquals("folded", null, editor.viewOf(ToolbarButton.Vibration))
        KeyboardHarness.all(st.activity.window.decorView).first { it is TextView && it.text.startsWith("已隐藏") }.performClick()
        st.idle()
        choose(ToolbarButton.Vibration, "放回面板")
        assertEquals(ToolbarButton.Vibration, now().panel.last())
        assertTrue(texts().any { it.startsWith("已隐藏（5）") })
        drag(ToolbarButton.QuickPhrase, slot(0, 2))
        assertEquals(listOf(ToolbarButton.QuickPhrase), now().left)
    }

    @Test
    @Uat("TB-393")
    fun aScreenReaderIsToldWhereEachIs() = page {
        fun said(b: ToolbarButton) = editor.viewOf(b)!!.first.contentDescription.toString()
        assertEquals("剪贴板，展开后显示，第 4 个，共 5 个", said(ToolbarButton.Clipboard))
        assertEquals("表情，右边，第 1 个，共 4 个", said(ToolbarButton.Emoji))
        assertTrue(said(ToolbarButton.Globe), said(ToolbarButton.Globe).startsWith("切换输入法，在面板里，第 1 个"))
        val click = editor.viewOf(ToolbarButton.Theme)!!.first.createAccessibilityNodeInfo().actionList.single { it.id == AccessibilityNodeInfo.ACTION_CLICK }
        assertEquals("选位置", click.label)
    }

    @Test
    @Uat("TB-393")
    fun theLargestFontHasFewerToALineAndAllIsInReach() {
        val before = RuntimeEnvironment.getFontScale()
        RuntimeEnvironment.setFontScale(2f)
        try {
            page {
                val across = grids[0].let { g -> (0 until g.childCount).map(g::getChildAt).count { it.top == 0 } }
                assertEquals(2, across)
                val switch = KeyboardHarness.all(scroll).filterIsInstance<MaterialSwitch>().toList()
                assertEquals("the switches scroll with the panel", 2, switch.size)
                choose(ToolbarButton.Theme, "放到左边")
                assertEquals(listOf(ToolbarButton.Theme), now().left)
            }
        } finally {
            RuntimeEnvironment.setFontScale(before)
        }
    }

    // the open bar with [left] and [right] at its sides, nothing between but ⋯; whether the hint there is words or a slot
    private fun hint(left: String, right: String): Boolean? {
        prefs.set(expand, false)
        var words: Boolean? = null
        page("-globe,|,$right,|,$left") {
            val label = KeyboardHarness.all(rows[1]).filterIsInstance<ToolbarRow.LabelView>().firstOrNull() ?: return@page
            assertEquals("read out either way", "拖一个进来", label.text.toString())
            assertEquals(1, label.maxLines)
            words = label.whole
            assertTrue(label.whole || label.slot != null)
        }
        return words
    }

    @Test
    @Uat("TB-390")
    fun theHintOnTheOpenBarIsWholeOrAnEmptySlot() {
        val two = "emoji,voice,hide"
        assertEquals("one slot free", false, hint("undo,redo,clipboard,theme", "handwriting,$two"))
        assertEquals("two", false, hint("undo,redo,clipboard,theme", two))
        assertEquals("all but ⋯ and ⌄", true, hint("", "hide"))
        val before = RuntimeEnvironment.getFontScale()
        RuntimeEnvironment.setFontScale(2f)
        try {
            assertEquals("three at the largest font", false, hint("undo,redo,clipboard", two))
            assertEquals("a line taller than the bar", false, hint("", "hide"))
        } finally {
            RuntimeEnvironment.setFontScale(before)
        }
    }

    // two lines may be few enough and still taller than the bar
    @Test
    @Uat("TB-390")
    fun wordsTallerThanTheBarAreNotDrawnCut() {
        val before = RuntimeEnvironment.getFontScale()
        try {
            for (scale in listOf(1f, 1.3f, 1.5f, 2f)) {
                RuntimeEnvironment.setFontScale(scale)
                page("undo,redo,|,emoji,handwriting,voice,hide,|,theme") {
                    hold(ToolbarButton.Undo)
                    val (x, y) = slot(0, 2)
                    touch(MotionEvent.ACTION_MOVE, x, y)
                    val zones = KeyboardHarness.all(rows[0]).filterIsInstance<ToolbarRow.LabelView>().filter { it.isShown }.toList()
                    assertEquals(listOf("放左边", "放右边"), zones.map { it.text.toString() })
                    for (z in zones) assertTrue("$scale: ${z.layout.height} in ${z.height}", !z.whole || z.layout.height <= z.height)
                    if (scale == 2f) assertFalse("two lines do not fit", zones.any { it.whole })
                    touch(MotionEvent.ACTION_CANCEL, x, y)
                }
            }
        } finally {
            RuntimeEnvironment.setFontScale(before)
        }
    }

    @Test
    @Uat("TB-393")
    @Config(qualifiers = "en-rUS-w360dp-h740dp-port-440dpi")
    fun theMarkForLandscapeFitsItsCellInEnglish() = page {
        val res = st.activity.resources
        val cell = editor.viewOf(ToolbarButton.Globe)!!.first
        val mark = KeyboardHarness.all(cell).filterIsInstance<TextView>().single { it.isShown && it.text.toString() == res.getString(R.string.toolbar_on_bar_landscape) }
        fun wide(words: String) = mark.paint.measureText(words) + mark.paddingLeft + mark.paddingRight
        val long = res.getString(R.string.toolbar_on_bar_landscape_said)
        assertTrue("the measure tells", wide(long) > cell.width)
        assertTrue("${wide(mark.text.toString())} in ${mark.width} of ${cell.width}", wide(mark.text.toString()) <= mark.width && mark.width <= cell.width)
        assertTrue(cell.contentDescription.toString(), cell.contentDescription.endsWith(long))
    }

    @Test
    @Uat("TB-393")
    @Config(qualifiers = "zh-rCN-w851dp-h393dp-land-440dpi")
    fun inLandscapeTheHeadingsAreInTheBarAndThePanelHasRoom() = page {
        says("平时")
        says("展开后")
        assertTrue("${scroll.height} of ${editor.height}", scroll.height > editor.height / 3)
        drag(ToolbarButton.Theme, rows[1].let { r -> centre(r).let { (_, y) -> r.width * 0.07f to y } })
        assertEquals(ToolbarButton.Theme, now().toolbar.first())
    }

    private companion object {
        const val HOLD = 700L
    }
}
