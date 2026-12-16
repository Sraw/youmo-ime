/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.learning

import android.app.Activity
import android.os.Looper
import android.os.SystemClock
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.view.WindowManager
import android.view.accessibility.AccessibilityManager
import android.widget.FrameLayout
import android.widget.TextView
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.data.theme.TestThemes
import org.fcitx.fcitx5.android.input.NoticeState
import org.fcitx.fcitx5.android.input.NoticeState.Companion.SAID_MS
import org.fcitx.fcitx5.android.input.NoticeState.Companion.STEADY_MS
import org.fcitx.fcitx5.android.input.NoticeState.Companion.UNDO_MS
import org.fcitx.fcitx5.android.input.UndoChipPlacement
import org.fcitx.fcitx5.android.input.clipboard.DeletedEntries
import org.fcitx.fcitx5.android.input.motion.Motion
import org.fcitx.fcitx5.android.ui.main.settings.PlaceholderStrings
import org.fcitx.fcitx5.android.ui.main.settings.placeholder
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import org.robolectric.shadow.api.Shadow
import org.robolectric.shadows.ShadowWindowManagerImpl
import splitties.dimensions.dp
import java.time.Duration

/** The keyboard's one notice: one window, replaced in place, put away by a tap, 撤销 or its time. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
// text measured as on a device: the taps below land by position
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class UndoChipTest {

    private val activity = Robolectric.buildActivity(Activity::class.java).setup().get()

    // the app's strings are not in unit tests' resources: each a placeholder of its id
    private val anchor = FrameLayout(PlaceholderStrings(activity)).also {
        activity.setContentView(it)
        shadowOf(Looper.getMainLooper()).idle()
    }

    private val off = Motion.Settings(systemScale = 1f, disabled = true)

    private fun idle(ms: Long = 0) = shadowOf(Looper.getMainLooper()).idleFor(Duration.ofMillis(ms))

    // the longest animation a notice runs, and a frame after: each below run to its end
    private val settled = Motion.entries.maxOf { it.enter(Motion.Settings.DEFAULT) } + FRAME_MS

    private fun chip(motion: Motion.Settings = off) =
        UndoChip(anchor, TestThemes.PixelDark, { _, _, _ -> UndoChipPlacement.Place(0, 0, UndoChipPlacement.Slide.Up) }, { motion })

    private fun windows(): List<View> {
        val wm = Shadow.extract<ShadowWindowManagerImpl>(activity.windowManager)
        return wm.views.filter { (it.layoutParams as? WindowManager.LayoutParams)?.type == WindowManager.LayoutParams.TYPE_APPLICATION_PANEL }
    }

    private fun View.texts(): List<String> = when (this) {
        is TextView -> listOf(text.toString())
        is ViewGroup -> (0 until childCount).flatMap { getChildAt(it).texts() }
        else -> emptyList()
    }

    private fun View.find(text: String): View? = when {
        this is TextView && this.text.toString() == text -> this
        this is ViewGroup -> (0 until childCount).firstNotNullOfOrNull { getChildAt(it).find(text) }
        else -> null
    }

    private val undoLabel get() = placeholder(R.string.learning_undo)

    private class Record {
        val calls = mutableListOf<String>()
        fun undo(name: String) = UndoChip.Undo({ calls += "undo $name" }, { calls += "lapsed $name" })
    }

    @Test
    fun aNewNoticeTakesTheShownOnesPlaceInTheSameWindow() {
        val chip = chip()
        val r = Record()
        chip.show("一", r.undo("一"))
        val first = windows().single()
        chip.show("二")
        assertEquals("one window, the same one", listOf(first), windows())
        assertEquals(listOf("二"), first.texts())
        // replaced is gone without 撤销: the first's act stands
        assertEquals(listOf("lapsed 一"), r.calls)
    }

    @Test
    fun replacedWhileAnimatingTheOldWordsFadeAndGo() {
        val chip = chip(Motion.Settings.DEFAULT)
        chip.show("一")
        idle(50)
        chip.show("二")
        chip.show("三")
        idle(settled)
        assertEquals(listOf("三"), windows().single().texts())
    }

    @Test
    fun aTapPutsItAwayAndTheActStands() {
        val chip = chip()
        val r = Record()
        chip.show("删掉了", r.undo("删"))
        windows().single().find("删掉了")!!.let { (it.parent as View).parent as View }.performClick()
        assertFalse(chip.showing)
        assertEquals(emptyList<View>(), windows())
        assertEquals(listOf("lapsed 删"), r.calls)
    }

    @Test
    fun undoTakesItBackAndDoesNotLapse() {
        val chip = chip()
        val r = Record()
        chip.show("删掉了", r.undo("删"))
        windows().single().find(undoLabel)!!.performClick()
        assertFalse(chip.showing)
        assertEquals(listOf("undo 删"), r.calls)
    }

    // a table's two offered words: each its own button of at least 48 dp, the one tapped picked, the notice going; no time of
    // its own: it stays till a key or the keyboard puts it away
    @Test
    fun twoOfferedWordsAreEachAButtonOfTheirOwn() {
        val chip = chip()
        val picked = mutableListOf<String>()
        val choices = listOf("汪小明 iije", "小明 ihje").map { UndoChip.Choice(it, "said $it") { picked += it } }
        chip.show("记住哪个？", aboveKeys = true, ms = NoticeState.STAYS, choices = choices)
        val window = windows().single()
        assertEquals(listOf("记住哪个？", "汪小明 iije", "小明 ihje"), window.texts())
        val second = window.find("小明 ihje")!!
        val row = second.parent as ViewGroup
        assertEquals("a line before each, the first too", listOf(0, 2, 4), (0 until row.childCount).filter { row.getChildAt(it) is TextView })
        second.measure(View.MeasureSpec.UNSPECIFIED, View.MeasureSpec.UNSPECIFIED)
        assertTrue(second.measuredWidth >= activity.dp(UndoChip.TOUCH_DP) && second.measuredHeight >= activity.dp(UndoChip.TOUCH_DP))
        assertEquals("said 小明 ihje", second.contentDescription)
        // no area beyond the buttons takes a word: a tap off them puts the notice away
        assertNull((window.find("记住哪个？")!!.parent as View).touchDelegate)
        second.performClick()
        assertEquals(listOf("小明 ihje"), picked)
        assertFalse(chip.showing)
        // once only
        second.performClick()
        assertEquals(listOf("小明 ihje"), picked)
        chip.show("记住哪个？", aboveKeys = true, ms = NoticeState.STAYS, choices = choices)
        idle(60_000)
        assertTrue(chip.showing)
        chip.typed()
        assertFalse(chip.showing)
    }

    // the one word is asked about as 撤销 is offered: its near misses are 记住's, off them nothing is kept
    @Test
    fun oneOfferedWordIsAskedAboutWithOneButton() {
        val chip = chip()
        val picked = mutableListOf<String>()
        fun ask() {
            val keep = UndoChip.Undo({ picked += "昌九" }, action = R.string.voice_ask_remember_action, said = "said 昌九")
            chip.show("要记住『昌九』吗？编码 jjvt", keep, aboveKeys = true, ms = NoticeState.STAYS)
            idle(60_000)
        }
        val label = placeholder(R.string.voice_ask_remember_action)
        ask()
        assertTrue("no time of its own", chip.showing)
        val window = windows().single()
        assertEquals(listOf("要记住『昌九』吗？编码 jjvt", label), window.texts())
        val button = window.find(label)!!
        assertEquals("said 昌九", button.contentDescription)
        val words = window.find("要记住『昌九』吗？编码 jjvt")!!
        tap(words, words.width / 3f, words.height / 2f)
        assertEquals("a tap on the words keeps nothing", emptyList<String>(), picked)
        assertFalse(chip.showing)
        ask()
        val line = shownRow("要记住『昌九』吗？编码 jjvt").getChildAt(1)
        tap(line, 0.5f, line.height / 2f)
        assertEquals(listOf("昌九"), picked)
        assertFalse(chip.showing)
    }

    @Test
    fun anOfferReplacedTakesNoTapOnItsFadingWords() {
        val chip = chip(Motion.Settings.DEFAULT)
        val picked = mutableListOf<String>()
        chip.show("记住哪个？", choices = listOf(UndoChip.Choice("汪小明 iije", "") { picked += "汪小明" }))
        idle(settled)
        val old = windows().single().find("汪小明 iije")!!
        chip.show("已复制")
        old.performClick()
        assertEquals(emptyList<String>(), picked)
        assertTrue(chip.showing)
    }

    @Test
    fun withAnimationsOffItIsInPlaceAndOpaqueAtOnce() {
        // 禁用动画 reaches the notice too; a screen recording cannot tell it, the first frame being most of the way in
        fun View.moved(): Boolean = alpha < 1f || translationX != 0f || translationY != 0f ||
            (this is ViewGroup && (0 until childCount).any { getChildAt(it).moved() })
        chip(off).show("已复制")
        assertFalse("in place and opaque before a frame has run", windows().single().moved())
        val animated = chip(Motion.Settings.DEFAULT)
        animated.show("已复制")
        assertTrue("on its way in, animated", windows().any { it.moved() })
    }

    @Test
    fun animatedItLeavesAfterItsExit() {
        val chip = chip(Motion.Settings.DEFAULT)
        chip.show("已复制")
        idle(settled)
        chip.dismiss(animated = true)
        assertTrue("going, not gone, while it slides back", chip.showing)
        idle(settled)
        assertFalse(chip.showing)
    }

    @Test
    fun aLineSaidGoesInOneSecondOneWithUndoInThree() {
        val chip = chip()
        chip.show("已复制")
        idle(SAID_MS - 1)
        assertTrue(chip.showing)
        idle(1)
        assertFalse(chip.showing)
        val r = Record()
        chip.show("删掉了", r.undo("删"))
        idle(UNDO_MS - 1)
        assertTrue(chip.showing)
        idle(1)
        assertFalse(chip.showing)
        assertEquals(listOf("lapsed 删"), r.calls)
    }

    @Test
    @Uat("MN-26")
    fun aLongerTimeoutAskedOfTheSystemIsKept() {
        val a11y = shadowOf(activity.getSystemService(AccessibilityManager::class.java))
        // the time to read (non-interactive) for a line said; with a button, the time to act (interactive) too
        a11y.setNonInteractiveUiTimeout(5000)
        a11y.setInteractiveUiTimeout(8000)
        val chip = chip()
        chip.show("已复制")
        idle(4999)
        assertTrue("its 1 s lengthened to the time to read", chip.showing)
        idle(1)
        assertFalse(chip.showing)
        idle(settled)
        chip.show("删掉了", Record().undo("删"))
        idle(7999)
        assertTrue("its 3 s lengthened to the time to act", chip.showing)
        idle(1)
        assertFalse(chip.showing)
        idle(settled)
        a11y.setNonInteractiveUiTimeout(0)
        chip.show("已复制")
        idle(SAID_MS)
        assertFalse(chip.showing)
    }

    @Test
    fun theKeyboardGoneTakesItAtOnce() {
        val chip = chip(Motion.Settings.DEFAULT)
        val r = Record()
        chip.show("删掉了", r.undo("删"))
        chip.dismiss()
        assertFalse(chip.showing)
        assertEquals(listOf("lapsed 删"), r.calls)
    }

    @Test
    fun clipboardDeletesAreUndoneTogetherFromTheChip() {
        val chip = chip()
        val calls = mutableListOf<String>()
        val deleted = DeletedEntries<Int>({ calls += "undo ${it.toList()}" }, { calls += "purge ${it.toList()}" })
        deleted.deleted(listOf(1)).let { (n, undo) -> chip.show("$n", undo, aboveKeys = true) }
        deleted.deleted(listOf(2, 3)).let { (n, undo) -> chip.show("$n", undo, aboveKeys = true) }
        assertEquals(listOf("3", undoLabel), windows().single().texts())
        windows().single().find(undoLabel)!!.performClick()
        assertEquals("the first notice replaced purges nothing", listOf("undo [1, 2, 3]"), calls)
    }

    @Test
    fun clipboardDeletesArePurgedWhenAnotherNoticeTakesTheirPlace() {
        val chip = chip()
        val calls = mutableListOf<String>()
        val deleted = DeletedEntries<Int>({ calls += "undo ${it.toList()}" }, { calls += "purge ${it.toList()}" })
        deleted.deleted(listOf(1)).let { (n, undo) -> chip.show("$n", undo, aboveKeys = true) }
        chip.show("已复制", aboveKeys = true)
        assertEquals(listOf("purge [1]"), calls)
    }

    // dispatched from its window's root as a touch is
    private fun tap(view: View, x: Float, y: Float) {
        val root = view.rootView
        val at = IntArray(2).also(view::getLocationInWindow)
        val t = SystemClock.uptimeMillis()
        for (action in listOf(MotionEvent.ACTION_DOWN, MotionEvent.ACTION_UP)) {
            val e = MotionEvent.obtain(t, t, action, at[0] + x, at[1] + y, 0)
            root.dispatchTouchEvent(e)
            e.recycle()
        }
        idle()
    }

    private fun shownRow(word: String) = windows().single().find(word)!!.parent as ViewGroup

    @Test
    fun aTapOnTheWordsPutsItAwayAndTheLineBesideUndoStillTakesBack() {
        val chip = chip()
        val r = Record()
        chip.show("删掉了", r.undo("删"))
        idle()
        // a near miss between the words and 撤销 is 撤销's, not the chip's (which lapses)
        val line = shownRow("删掉了").getChildAt(1)
        tap(line, 0.5f, line.height / 2f)
        assertEquals(listOf("undo 删"), r.calls)
        assertFalse(chip.showing)

        val s = Record()
        chip.show("又删了", s.undo("又"))
        idle()
        val words = windows().single().find("又删了")!!
        tap(words, words.width / 3f, words.height / 2f)
        assertEquals(listOf("lapsed 又"), s.calls)
        assertFalse(chip.showing)
    }

    @Test
    fun theFadingRowsUndoTakesNothingBackAndLeavesTheNewNotice() {
        val chip = chip(Motion.Settings.DEFAULT)
        val r = Record()
        chip.show("一", r.undo("一"))
        idle(settled)
        val old = shownRow("一")
        val s = Record()
        chip.show("二二二二二二", s.undo("二"))
        val button = old.find(undoLabel)!!
        tap(button, button.width / 2f, button.height / 2f)
        assertEquals(listOf("lapsed 一"), r.calls)
        assertTrue("the new notice is not tapped away", chip.showing)
        assertEquals("nor its act lapsed", emptyList<String>(), s.calls)
        idle(settled)
        assertEquals(listOf("二二二二二二", undoLabel), windows().single().texts())
    }

    // mid crossfade only the old 撤销's area is swallowed (its delegate rebuilt by the layout pass); the new 撤销 takes back its own act
    @Test
    fun duringTheFadeTheOldUndosAreaIsSwallowedAndTheNewUndoTakesBack() {
        val chip = chip(Motion.Settings.DEFAULT)
        val r = Record()
        chip.show("一", r.undo("一"))
        idle(settled)
        val old = shownRow("一")
        val s = Record()
        chip.show("二二二二二二", s.undo("二"))
        // the layout pass replace's requestLayout asks for, run now: the delegate moves to nothing
        old.measure(View.MeasureSpec.makeMeasureSpec(old.width, View.MeasureSpec.EXACTLY), View.MeasureSpec.makeMeasureSpec(old.height, View.MeasureSpec.EXACTLY))
        old.layout(old.left, old.top, old.right, old.bottom)
        val line = old.getChildAt(1)
        tap(line, 0.5f, line.height / 2f)
        assertEquals(listOf("lapsed 一"), r.calls)
        assertTrue("swallowed: the new notice is not tapped away", chip.showing)
        assertEquals(emptyList<String>(), s.calls)
        val button = shownRow("二二二二二二").find(undoLabel)!!
        tap(button, button.width / 2f, button.height / 2f)
        assertEquals(listOf("undo 二"), s.calls)
        assertFalse(chip.showing)
    }

    // the rest of the old row, under the new one, lets a tap by
    @Test
    fun duringTheFadeATapOnTheOldWordsReachesTheNewNotice() {
        val chip = chip(Motion.Settings.DEFAULT)
        chip.show("一", Record().undo("一"))
        idle(settled)
        val words = windows().single().find("一")!!
        val s = Record()
        chip.show("二二二二二二", s.undo("二"))
        tap(words, words.width / 2f, words.height / 2f)
        assertEquals("the new notice tapped away, its act standing", listOf("lapsed 二"), s.calls)
        assertFalse(chip.showing)
    }

    // every notice one size: 撤销 takes the row's height, not stretching the chip to a 48 dp touch target
    @Test
    @Uat("MN-04")
    fun aNoticeWithUndoIsAsTallAsOneThatOnlySays() {
        val chip = chip()
        chip.show("已复制")
        idle()
        val said = shownRow("已复制")
        val saidHeight = said.height
        assertEquals("a line said is its words' height", said.getChildAt(0).height, saidHeight)
        chip.show("已删除", Record().undo("删"))
        idle()
        val row = shownRow("已删除")
        assertEquals(saidHeight, row.height)
        assertEquals(saidHeight, windows().single().height)
        val button = row.find(undoLabel)!!
        assertEquals("撤销 the row's height", saidHeight, button.height)
        // its own padding, not the ripple's inset's (which setting the background put in its place)
        val dp = activity.resources.displayMetrics.density
        assertEquals((12 * dp).toInt(), button.paddingStart)
        assertEquals((16 * dp).toInt(), button.paddingEnd)
    }

    // said before the keyboard's first layout, it wraps at the screen's width, not at nothing
    @Test
    fun aNoticeBeforeTheFirstLayoutIsAsWideAsAfterIt() {
        val message = "已复制到剪贴板，可以粘贴"
        val unlaid = FrameLayout(PlaceholderStrings(activity))
        activity.windowManager.addView(unlaid, WindowManager.LayoutParams(0, 0, WindowManager.LayoutParams.TYPE_APPLICATION, 0, 0))
        idle()
        assertEquals("the anchor's window has no width yet", 0, unlaid.rootView.width)
        val early = UndoChip(unlaid, TestThemes.PixelDark, { _, _, _ -> UndoChipPlacement.Place(0, 0, UndoChipPlacement.Slide.Up) }, { off })
        assertTrue(early.show(message))
        val before = shownRow(message).layoutParams.width
        early.dismiss()
        activity.windowManager.removeView(unlaid)
        chip().show(message)
        val after = shownRow(message).layoutParams.width
        assertTrue("$before", before in 1..activity.resources.displayMetrics.widthPixels)
        assertEquals(after, before)
    }

    @Test
    fun aNoticeOnItsWayOutTakesTheNewOneInTheSameWindow() {
        val chip = chip(Motion.Settings.DEFAULT)
        chip.show("一")
        idle(settled)
        chip.dismiss(animated = true)
        // still going: its end, which would dismiss the window, is not to run once it is reused
        val window = windows().single()
        chip.show("二")
        idle(settled)
        assertTrue(chip.showing)
        assertEquals(listOf(window), windows())
        assertEquals(listOf("二"), window.texts())
    }

    @Test
    fun withTheKeyboardNotShownNothingOpensAndTheActStands() {
        val detached = FrameLayout(PlaceholderStrings(activity))
        val chip = UndoChip(detached, TestThemes.PixelDark, { _, _, _ -> UndoChipPlacement.Place(0, 0, UndoChipPlacement.Slide.Up) }, { off })
        val r = Record()
        assertFalse("not shown, for the caller to say otherwise (F3530)", chip.show("删掉了", r.undo("删")))
        assertFalse(chip.showing)
        assertEquals(emptyList<View>(), windows())
        assertEquals(listOf("lapsed 删"), r.calls)
    }

    @Test
    fun aNoticeInTheOldOnesPlaceHasItsOwnTime() {
        val chip = chip()
        chip.show("已复制")
        idle(1500)
        chip.show("删掉了", Record().undo("删"))
        idle(1000)
        assertTrue("6 s from the second, not 2 s from the first", chip.showing)
    }

    private val overChip = android.graphics.Rect(0, 0, 500, 100)

    // the edit menu opened where the notices go, under their window
    @Test
    @Uat("KB-62")
    fun theEditMenuPutsAwayWhatWasDoneAndHidesAFailureTillItGoes() {
        val chip = chip()
        chip.show("已复制")
        chip.covered(overChip)
        assertFalse("put away, as typing would", chip.showing)
        chip.uncovered()
        assertFalse("not back", chip.showing)

        chip.show("读不出来", steady = true)
        val said = windows().single().find("读不出来")!!
        idle(STEADY_MS - 1000)
        chip.covered(overChip)
        assertTrue("still up", chip.showing)
        assertFalse("but hidden under the menu", said.isShown)
        val flags = (windows().single().layoutParams as WindowManager.LayoutParams).flags
        assertTrue("taking no touch", (flags and WindowManager.LayoutParams.FLAG_NOT_TOUCHABLE) != 0)
        // its time stopped while hidden: a long pick does not lose it
        idle(STEADY_MS)
        assertTrue(chip.showing)
        chip.uncovered()
        assertTrue("back", said.isShown)
        idle(STEADY_MS - 1)
        assertTrue(chip.showing)
        idle(1)
        assertFalse(chip.showing)
    }

    // one said while the menu is up is under the menu, not over it, and not lost
    @Test
    fun aNoticeSaidUnderTheMenuIsShownAsItGoes() {
        val chip = chip()
        chip.covered(overChip)
        chip.show("已复制")
        assertTrue("up", chip.showing)
        val said = windows().single().find("已复制")!!
        assertFalse("but under the menu", said.isShown)
        idle(SAID_MS * 3)
        assertTrue(chip.showing)
        chip.uncovered()
        assertTrue("shown as the menu goes", said.isShown)
        idle(SAID_MS - 1)
        assertTrue("timed from then", chip.showing)
        idle(1)
        assertFalse(chip.showing)
        chip.show("已剪切")
        assertTrue(windows().single().find("已剪切")!!.isShown)
    }

    // the menu meets only the notices where it is: one over the bar is left as it is
    @Test
    fun theMenuLeavesANoticeElsewhereAlone() {
        val chip = UndoChip(anchor, TestThemes.PixelDark, { _, _, aboveKeys ->
            UndoChipPlacement.Place(0, if (aboveKeys) 0 else 400, UndoChipPlacement.Slide.Up)
        }, { off })
        chip.show("记住了「你好」", UndoChip.Undo({}), aboveKeys = false)
        chip.covered(overChip)
        assertTrue("not put away", chip.showing)
        assertTrue("nor hidden", windows().single().find("记住了「你好」")!!.isShown)
        chip.show("又记住了", aboveKeys = false)
        assertTrue("one said there meanwhile shown", windows().single().find("又记住了")!!.isShown)
        chip.show("已复制", aboveKeys = true)
        assertFalse("one said where the menu is hidden", windows().single().find("已复制")!!.isShown)
        chip.uncovered()
        assertTrue(windows().single().find("已复制")!!.isShown)
    }

    @Test
    fun aNoticeInThePlaceOfOneHiddenIsHiddenTooTillTheMenuGoes() {
        val chip = chip()
        chip.show("读不出来", steady = true)
        chip.covered(overChip)
        chip.show("又读不出来", steady = true)
        assertFalse("under the menu as the one it replaced (review M1)", windows().single().find("又读不出来")!!.isShown)
        chip.uncovered()
        assertTrue(windows().single().find("又读不出来")!!.isShown)
    }

    @Test
    fun typingPutsAwayWhatWasDoneButNotAFailureSaidAsTheKeyFailed() {
        val chip = chip()
        chip.show("已复制")
        chip.typed()
        assertFalse(chip.showing)
        // the key it failed on comes to the keyboard after the notice
        chip.show("读不出来", steady = true)
        chip.typed()
        assertTrue(chip.showing)
        // it stays its 2 s, counted from its show
        idle(STEADY_MS - 1)
        assertTrue(chip.showing)
        idle(1)
        assertFalse(chip.showing)
    }

    @Test
    fun keysTypedWhileItGoesLetItGoOn() {
        val chip = chip(Motion.Settings.DEFAULT)
        chip.show("已复制")
        idle(settled)
        chip.typed()
        idle(50)
        chip.typed()
        idle(50)
        assertFalse("one exit, not started again by each key", chip.showing)
    }

    private companion object {
        const val FRAME_MS = 20L
    }
}
