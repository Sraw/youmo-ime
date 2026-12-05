/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.content.res.Configuration
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Rect
import android.os.SystemClock
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import android.view.accessibility.AccessibilityNodeInfo
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.theme.RasterPacks
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.engine.handwriting.InkReading
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.KeyboardHarness.Touch
import org.fcitx.fcitx5.android.input.handwriting.HandwritingRecognition
import org.fcitx.fcitx5.android.input.keyboard.KeyboardStyle
import org.fcitx.fcitx5.android.input.keyboard.OneHanded
import org.fcitx.fcitx5.android.input.keyboard.TextKeyboard
import org.fcitx.fcitx5.android.input.pet.PetActionStore
import org.fcitx.fcitx5.android.input.pet.PetActionStore.Gesture
import org.fcitx.fcitx5.android.input.pet.PetSheets
import org.fcitx.fcitx5.android.input.pet.PetView
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.scene.pet.PetMachine
import org.fcitx.fcitx5.android.scene.pet.PetState.Name
import org.fcitx.fcitx5.android.utils.appContext
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.ByteArrayOutputStream

/** A theme's pet on the keyboard (uat/19-motion-notices.md MN-28–32): each state a colour of its own, as the device script draws them. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class PetUatTest {

    private var harness: KeyboardHarness? = null
    private val h: KeyboardHarness get() = harness!!

    @get:Rule
    val prefs = PrefsRule()

    @Before
    fun atOnce() = RasterPacks.atOnce()

    @After
    fun close() {
        harness?.close()
        RasterPacks.putBack()
        val internal = AppPrefs.getInstance().internal
        internal.floatingKeyboardX.setValue(internal.floatingKeyboardX.defaultValue)
        internal.floatingKeyboardY.setValue(internal.floatingKeyboardY.defaultValue)
    }

    private val colors = mapOf(
        Name.IDLE to Color.GRAY, Name.TYPING to Color.RED, Name.DELETE to Color.BLUE, Name.ENTER to Color.GREEN,
        Name.SPACE to Color.YELLOW, Name.SLEEP to Color.DKGRAY,
    )

    private fun theme(pet: String = "<pet>", states: Set<Name> = colors.keys): Theme {
        val frames = mapOf(Name.IDLE to 4, Name.SLEEP to 2).withDefault { 6 }
        val xml = states.joinToString("") { n ->
            // slow enough that a capture, a second on, still shows the state
            val fps = if (n == Name.IDLE || n == Name.SLEEP) 4 else 2
            """<state name="${n.id}" sheet="pet-${n.id}.png" frames="${frames.getValue(n)}" fps="$fps"/>"""
        }
        val files = states.associate { "pet-${it.id}.png" to PetSheets.png(frames.getValue(it), frames.getValue(it), 64, colors.getValue(it)) }
        return RasterPacks.pack("$pet$xml</pet>", files)[0]
    }

    private fun start(theme: Theme): KeyboardHarness {
        ThemeManager.setNormalModeTheme(theme)
        return KeyboardHarness(theme = theme).start().also { harness = it }
    }

    private fun pet(): PetView? = KeyboardHarness.find<PetView>(h.inputView)?.takeIf { h.shown(it) }

    private val state get() = PetMachine.stateOf(pet()!!.frame)
    private val index get() = PetMachine.frameOf(pet()!!.frame)

    /** The pet's own box in window coordinates. */
    private fun petBox(): Rect = h.box(pet()!!)

    private fun backspace() = h.tap(h.keyWithId(R.id.button_backspace)!!)
    private fun enter() = h.tap(h.keyWithId(R.id.button_return)!!)
    private fun space() = h.tap(h.keyNamed("space"))

    @Test
    @Uat("MN-28")
    fun thePetChangesWithEachKindOfKey() {
        start(theme())
        assertEquals(Name.IDLE, state)
        h.capture("PetUatTest/idle")
        for ((press, name) in listOf<Pair<() -> Unit, Name>>({ h.tap(h.key("q")) } to Name.TYPING, ::backspace to Name.DELETE, ::enter to Name.ENTER, ::space to Name.SPACE)) {
            press()
            assertEquals(name, state)
            h.capture("PetUatTest/${name.id}")
            assertEquals(name to 2, state to index)
            h.after(2500)
            assertEquals("$name played, then idle", Name.IDLE, state)
        }
        // typing on goes on from where it is, not from the start
        h.tap(h.key("w"))
        h.after(600)
        val at = index
        assertTrue(at > 0)
        h.tap(h.key("e"))
        assertEquals(Name.TYPING to at, state to index)
        // another field (its finish and start in one message, through the service): neither hidden nor back to idle
        h.another()
        assertEquals(Name.TYPING to at, state to index)
        h.after(7000)
        // the key under the pet takes the touch
        val box = petBox()
        val under = h.keys().first { it.bounds.contains(box.centerX(), box.centerY()) && it.label.length == 1 }
        val before = h.api.calls.size
        h.press(under)
        h.release()
        assertTrue("${under.label} reached the keys", h.api.calls.drop(before).any { it.startsWith("sendKey") })
        assertEquals(Name.TYPING, state)
        // 30 s without a key: asleep; a key wakes it
        h.after(31_000)
        assertEquals(Name.SLEEP, state)
        h.capture("PetUatTest/sleep")
        h.tap(h.key("a"))
        assertEquals(Name.TYPING, state)
        // over the emoji board it is gone; back, and shown again, idle
        h.tap(h.described(h.service.getString(R.string.a11y_key_emoji)))
        assertNull(pet())
        h.tap(h.keyNamed("back"))
        assertEquals(Name.IDLE to 0, state to index)
        h.tap(h.key("s"))
        h.hide()
        h.restart()
        h.idle()
        assertEquals(Name.IDLE to 0, state to index)
    }

    @Test
    @Uat("MN-29")
    fun thePetStandsStillWithKeyboardMotionOff() {
        start(theme())
        val motion = AppPrefs.getInstance().advanced.keyboardMotion
        h.tap(h.key("q"))
        prefs.set(motion, false)
        h.idle()
        assertEquals("stopped at once", Name.IDLE to 0, state to index)
        for (press in listOf({ h.tap(h.key("q")) }, ::backspace, ::enter, ::space)) {
            press()
            assertEquals(Name.IDLE to 0, state to index)
        }
        h.after(31_000)
        assertEquals(Name.IDLE to 0, state to index)
        prefs.set(motion, true)
        h.idle()
        h.tap(h.key("q"))
        assertEquals(Name.TYPING, state)
    }

    @Test
    @Uat("MN-33")
    fun thePetStillPlaysAfterTheSystemsDarkModeSwitches() {
        val theme = theme()
        // as the theme list picks one with 跟随系统深色模式 on: both slots, each showing the system's version
        prefs.set(ThemeManager.prefs.followSystemDayNightTheme, true)
        prefs.set(ThemeManager.prefs.lightModeTheme, theme)
        prefs.set(ThemeManager.prefs.darkModeTheme, theme)
        start(theme)
        try {
            for (on in listOf(true, false)) {
                val config = Configuration(appContext.resources.configuration).apply {
                    uiMode = (uiMode and Configuration.UI_MODE_NIGHT_MASK.inv()) or
                        (if (on) Configuration.UI_MODE_NIGHT_YES else Configuration.UI_MODE_NIGHT_NO)
                }
                FcitxApplication.getInstance().onConfigurationChanged(config)
                h.service.onConfigurationChanged(config)
                // the app's screen remade for it: the keyboard hidden and shown again at once, its window never away
                h.service.hideWindow()
                h.service.showWindow(true)
                h.idle()
                assertEquals("night $on", Name.IDLE to 0, state to index)
                h.tap(h.key("q"))
                assertEquals("night $on: a key plays", Name.TYPING, state)
                h.after(2500)
            }
            h.after(31_000)
            assertEquals(Name.SLEEP, state)
        } finally {
            val day = Configuration(appContext.resources.configuration).apply {
                uiMode = (uiMode and Configuration.UI_MODE_NIGHT_MASK.inv()) or Configuration.UI_MODE_NIGHT_NO
            }
            FcitxApplication.getInstance().onConfigurationChanged(day)
        }
    }

    @Test
    @Uat("MN-30")
    fun aBarPetLeavesItsWidthToTheCandidates() {
        start(theme("""<pet place="bar-end">""", setOf(Name.IDLE, Name.TYPING)))
        for (c in "nihao") h.tap(h.key(c.toString()))
        h.relayout()
        val box = petBox()
        val bar = h.box(h.bar)
        assertTrue("$bar ends before the pet $box", bar.right <= box.left)
        assertTrue("on the bar's row", box.top >= bar.top && box.bottom <= bar.bottom)
        h.capture("PetUatTest/bar_candidates", h.inputView)
        h.tap(h.described(h.service.getString(R.string.expand_toolbar)))
        h.after(500)
        assertTrue("the toolbar too", h.box(h.bar).right <= petBox().left)
        h.capture("PetUatTest/bar_toolbar", h.inputView)
    }

    @Test
    @Uat("MN-32")
    fun thePetGoesWithTheBoardAndABrokenPetIsLeftOut() {
        val theme = theme(states = setOf(Name.IDLE, Name.TYPING))
        for ((style, side) in listOf(KeyboardStyle.ONE_HANDED to OneHanded.Left, KeyboardStyle.ONE_HANDED to OneHanded.Right, KeyboardStyle.FLOATING to null)) {
            prefs.setStyle(style, side = side)
            start(theme)
            val keys = h.box(h.board)
            val box = petBox()
            assertEquals("$style $side", keys.right to keys.top, box.right to box.top)
            val letters = h.box(h.keyboard)
            assertTrue("$style $side: $box over the letters, not the side column $letters", box.left >= letters.left && box.right <= letters.right)
            h.capture("PetUatTest/board_${style.name.lowercase()}_${side?.name?.lowercase() ?: "moved"}", h.inputView)
            harness?.close()
            harness = null
        }
        prefs.setStyleDefault()
        val broken = theme(states = setOf(Name.TYPING))
        assertNull((broken as Theme.Pack).drawn.pet)
        start(broken)
        assertNull(KeyboardHarness.find<PetView>(h.inputView))
        assertNotEquals(0, h.keys().size)
    }

    // the bottom half drawn, the top see-through: a tap there is the key's under it
    private fun halfSheet(color: Int): ByteArray {
        val b = Bitmap.createBitmap(64, 64, Bitmap.Config.ARGB_8888)
        Canvas(b).drawRect(0f, 32f, 64f, 64f, Paint().apply { this.color = color })
        return ByteArrayOutputStream().also { b.compress(Bitmap.CompressFormat.PNG, 100, it) }.toByteArray()
    }

    private fun halfDrawn(place: String): Theme = RasterPacks.pack(
        """<pet place="$place" size="56dp"><state name="idle" sheet="pet-idle.png"/><state name="tap" sheet="pet-tap.png" fps="1"/></pet>""",
        mapOf("pet-idle.png" to halfSheet(Color.GRAY), "pet-tap.png" to halfSheet(Color.RED)),
    )[0]

    private val actions get() = AppPrefs.getInstance().internal.petActions

    private fun setTap(command: KeyCommand?) = set(Gesture.TAP to command)

    private fun set(vararg gestures: Pair<Gesture, KeyCommand?>) =
        prefs.set(actions, gestures.fold(PetActionStore.Empty) { a, (g, c) -> a.with(g, c) }.serialize())

    // in the pet's own pixels, as drawn: the bottom half's middle, the top half's
    private fun body() = pet()!!.let { Touch(it.width * it.scaleX / 2, it.height * it.scaleY * 3 / 4) }
    private fun top() = pet()!!.let { Touch(it.width * it.scaleX / 2, it.height * it.scaleY / 4) }

    private fun selectedAll() = h.field.selectionStart == 0 && h.field.selectionEnd == h.field.text.length

    /** Whether a touch at [at] of the pet reached a key, the field's text all unselected first. */
    private fun keyGot(vararg at: Touch): Boolean {
        h.field.setSelection(h.field.text.length)
        val before = h.api.calls.size
        h.touch(pet()!!, *at)
        h.after(500)
        return h.api.calls.drop(before).any { it.startsWith("sendKey") }
    }

    @Test
    @Uat("MN-41")
    fun aCornersPetTakesTheGesturesSetOnItsDrawnCellsOnly() {
        setTap(KeyCommand.SelectAll)
        start(halfDrawn("keyboard"))
        h.field.setText("hello")
        h.after(1_000)
        val box = petBox()
        val under = { t: Touch -> h.keys().firstOrNull { it.bounds.contains(box.left + t.x.toInt(), box.top + t.y.toInt()) } }
        assertTrue("keys under it", under(body()) != null && under(top()) != null)
        assertFalse("its drawn cells: what the tap runs, no key", keyGot(body(), body().copy(ms = 60)))
        assertTrue("selected all", selectedAll())
        assertEquals("and the tap played", Name.TAP, state)
        h.after(2_000)
        assertTrue("its see-through top: the key's", keyGot(top(), top().copy(ms = 60)))
        assertFalse(selectedAll())
        // right after a key, typing that brushed it: the key's too
        h.tap(h.key("q"))
        assertTrue("right after a key", keyGot(body(), body().copy(ms = 60)))
        assertFalse(selectedAll())
        h.after(1_000)
        val long = ViewConfiguration.getLongPressTimeout().toLong()
        assertFalse("held: nothing, no key", keyGot(body(), body().copy(ms = long + 200)))
        assertFalse("nor a tap", selectedAll())
        assertEquals("not lifted", 1f, pet()!!.scaleX)
        // to a screen reader: its double tap is a tap, and nothing moves it
        val ctx = h.service
        assertEquals(ctx.getString(R.string.pet_name), pet()!!.contentDescription?.toString())
        assertTrue("no moves", pet()!!.createAccessibilityNodeInfo().actionList.none { it.label?.toString() == ctx.getString(R.string.pet_move_reset) })
        assertTrue(pet()!!.performAccessibilityAction(AccessibilityNodeInfo.ACTION_CLICK, null))
        h.after(500)
        assertTrue("selected all", selectedAll())
    }

    @Test
    @Uat("MN-41")
    fun withNoGestureSetEveryPetIsDecorationOverTheKeys() {
        start(halfDrawn("keyboard"))
        h.field.setText("hello")
        h.after(1_000)
        assertTrue("its drawn cells: the key's", keyGot(body(), body().copy(ms = 60)))
        assertFalse(selectedAll())
        assertNotEquals(Name.TAP, state)
        assertEquals("nothing to a screen reader", View.IMPORTANT_FOR_ACCESSIBILITY_NO, pet()!!.importantForAccessibility)
    }

    @Test
    @Uat("MN-41")
    fun theBarsEndPetTakesATouchOnlyWithAGestureSet() {
        start(halfDrawn("bar-end"))
        h.field.setText("hello")
        h.after(1_000)
        val pet = pet()!!
        // in its own unscaled pixels, as the event reaches it
        val at = Touch(pet.width / 2f, pet.height * 3 / 4f)
        assertFalse("not taken: the bar's", downTaken(pet, at))
        assertEquals(View.IMPORTANT_FOR_ACCESSIBILITY_NO, pet.importantForAccessibility)
        // a gesture set with the keyboard up: taken, and told to a screen reader at once
        setTap(KeyCommand.SelectAll)
        h.after(1_000)
        assertTrue("set: taken", downTaken(pet, at))
        send(pet, event(SystemClock.uptimeMillis(), MotionEvent.ACTION_CANCEL, 0 to at))
        assertEquals(View.IMPORTANT_FOR_ACCESSIBILITY_YES, pet.importantForAccessibility)
        h.field.setSelection(5)
        h.after(1_000)
        h.touch(pet, body(), body().copy(ms = 60))
        h.after(500)
        assertTrue("tapped: selected all", selectedAll())
        assertEquals(Name.TAP, state)
    }

    private fun downTaken(v: View, at: Touch): Boolean {
        val e = event(SystemClock.uptimeMillis(), MotionEvent.ACTION_DOWN, 0 to at)
        return v.dispatchTouchEvent(e).also { e.recycle() }
    }

    // the keys take a stroke anywhere on them: a corner pet takes no touch, whatever is set
    @Test
    @Uat("MN-41")
    fun whileTheKeysTakeHandwritingACornersPetTakesNoTouch() {
        val shared = HandwritingRecognition.shared
        val reader = shared.reader
        shared.reader = object : HandwritingRecognition.Reader {
            override val loadable = true
            override fun load() = Unit
            override fun read(strokes: List<FloatArray>) = InkReading(listOf("人"), doubleArrayOf(-1.0))
        }
        try {
            setTap(KeyCommand.SelectAll)
            prefs.set(AppPrefs.getInstance().internal.handwritingOpen, true)
            start(halfDrawn("keyboard"))
            h.field.setText("hello")
            h.field.setSelection(5)
            h.after(1_000)
            assertTrue("the keys write", KeyboardHarness.find<TextKeyboard>(h.keyboard)!!.writes)
            assertEquals("nothing to a screen reader", View.IMPORTANT_FOR_ACCESSIBILITY_NO, pet()!!.importantForAccessibility)
            h.touch(pet()!!, body(), body().copy(ms = 60))
            h.after(500)
            assertFalse("no tap", selectedAll())
            assertNotEquals(Name.TAP, state)
            // handwriting turned off with the keyboard up: told to a screen reader at once
            prefs.set(AppPrefs.getInstance().internal.handwritingOpen, false)
            h.idle()
            assertFalse("the keys write no more", KeyboardHarness.find<TextKeyboard>(h.keyboard)!!.writes)
            assertEquals(View.IMPORTANT_FOR_ACCESSIBILITY_YES, pet()!!.importantForAccessibility)
        } finally {
            shared.reader = reader
        }
    }

    // what takes handwriting is the board shown, not only the switch: the screen reader's node follows the board
    @Test
    @Uat("MN-41")
    fun aScreenReaderFindsTheCornersPetOnABoardThatWritesNothing() {
        val shared = HandwritingRecognition.shared
        val reader = shared.reader
        shared.reader = object : HandwritingRecognition.Reader {
            override val loadable = true
            override fun load() = Unit
            override fun read(strokes: List<FloatArray>) = InkReading(listOf("人"), doubleArrayOf(-1.0))
        }
        try {
            setTap(KeyCommand.SelectAll)
            prefs.set(AppPrefs.getInstance().internal.handwritingOpen, true)
            start(halfDrawn("keyboard"))
            h.after(1_000)
            assertEquals(View.IMPORTANT_FOR_ACCESSIBILITY_NO, pet()!!.importantForAccessibility)
            h.tap(h.key("123"))
            h.idle()
            assertTrue(h.texts().toString(), "5" in h.texts() && "q" !in h.texts())
            assertEquals("the numbers write nothing", View.IMPORTANT_FOR_ACCESSIBILITY_YES, pet()!!.importantForAccessibility)
            h.tap(h.keyNamed("back"))
            h.idle()
            assertTrue(h.texts().toString(), "q" in h.texts())
            assertEquals("the letters write again", View.IMPORTANT_FOR_ACCESSIBILITY_NO, pet()!!.importantForAccessibility)
        } finally {
            shared.reader = reader
        }
    }

    // a finger that typed nothing (here on the bar) still keeps it off the next touch right after, as a key does
    @Test
    @Uat("MN-41")
    fun rightAfterATouchThatTypedNothingThePetTakesNone() {
        setTap(KeyCommand.SelectAll)
        start(halfDrawn("keyboard"))
        h.field.setText("hello")
        h.field.setSelection(5)
        h.after(1_000)
        val before = h.api.calls.size
        val bar = h.bar
        h.touch(bar, Touch(bar.width / 2f, bar.height / 2f), Touch(bar.width / 2f, bar.height / 2f, ms = 60))
        assertTrue("typed nothing", h.api.calls.drop(before).none { it.startsWith("sendKey") })
        h.touch(pet()!!, body(), body().copy(ms = 60))
        h.after(500)
        assertFalse("not taken", selectedAll())
        h.after(1_000)
        h.touch(pet()!!, body(), body().copy(ms = 60))
        h.after(500)
        assertTrue("after a pause: taken", selectedAll())
        // a touch it took that never ended (the window hidden under it): the next finger, with the same id, is not its own
        h.field.setSelection(5)
        h.after(1_000)
        send(pet()!!, event(SystemClock.uptimeMillis(), MotionEvent.ACTION_DOWN, 0 to body()))
        h.after(1_000)
        h.touch(bar, Touch(bar.width / 2f, bar.height / 2f), Touch(bar.width / 2f, bar.height / 2f, ms = 60))
        h.touch(pet()!!, body(), body().copy(ms = 60))
        h.after(500)
        assertFalse("after a stale touch: not taken", selectedAll())
    }

    // a second finger landing on it: no gesture of one finger, nothing runs (here a swipe read off the wrong finger)
    @Test
    @Uat("MN-41")
    fun aSecondFingerOnThePetRunsNothing() {
        set(Gesture.SWIPE to KeyCommand.SelectAll)
        start(halfDrawn("keyboard"))
        h.field.setText("hello")
        h.field.setSelection(5)
        h.after(1_000)
        val pet = pet()!!
        val a = body()
        val b = a.copy(x = a.x + 40 * pet.resources.displayMetrics.density)
        var down = SystemClock.uptimeMillis()
        send(pet, event(down, MotionEvent.ACTION_DOWN, 0 to a))
        h.after(16)
        send(pet, event(down, MotionEvent.ACTION_MOVE, 0 to b))
        send(pet, event(down, MotionEvent.ACTION_UP, 0 to b))
        h.after(500)
        assertTrue("one finger's swipe runs", selectedAll())
        h.field.setSelection(5)
        h.after(1_000)
        down = SystemClock.uptimeMillis()
        send(pet, event(down, MotionEvent.ACTION_DOWN, 0 to a))
        h.after(16)
        send(pet, event(down, MotionEvent.ACTION_POINTER_DOWN or (1 shl MotionEvent.ACTION_POINTER_INDEX_SHIFT), 0 to a, 1 to b))
        h.after(16)
        send(pet, event(down, MotionEvent.ACTION_POINTER_UP, 0 to a, 1 to b))
        send(pet, event(down, MotionEvent.ACTION_UP, 1 to b))
        h.after(500)
        assertFalse("two fingers: nothing", selectedAll())
        assertNotEquals(Name.TAP, state)
    }

    // a tap waits to be sure it is no double tap: a theme taking over meanwhile drops it
    @Test
    @Uat("MN-41")
    fun aTapWaitingForASecondIsDroppedWithTheKeysItWasMadeOn() {
        set(Gesture.TAP to KeyCommand.SelectAll, Gesture.DOUBLE to KeyCommand.FieldStart)
        start(halfDrawn("keyboard"))
        h.field.setText("hello")
        h.field.setSelection(5)
        h.after(1_000)
        h.touch(pet()!!, body(), body().copy(ms = 60))
        h.after(1_000)
        assertTrue("its wait over: the tap runs", selectedAll())

        h.field.setSelection(5)
        h.after(1_000)
        h.touch(pet()!!, body(), body().copy(ms = 60))
        ThemeManager.setNormalModeTheme(halfDrawn("keyboard"))
        h.after(1_000)
        assertFalse("the theme changed meanwhile: nothing", selectedAll())
    }

    // a key or another finger while a tap waits out the double tap: no second tap is coming, the tap runs before what they do
    @Test
    @Uat("MN-41")
    fun aTapWaitingForASecondRunsBeforeTheKeyTypedMeanwhile() {
        set(Gesture.TAP to KeyCommand.SelectAll, Gesture.DOUBLE to KeyCommand.FieldStart)
        start(halfDrawn("keyboard"))
        h.field.setText("hello")
        h.field.setSelection(5)
        h.after(1_000)
        h.touch(pet()!!, body(), body().copy(ms = 60))
        assertFalse("waiting for a second tap", selectedAll())
        val before = h.api.calls.size
        h.tap(h.key("q"))
        assertTrue("the tap ran first", selectedAll())
        assertTrue("then the key", h.api.calls.drop(before).any { it.startsWith("sendKey") })
        h.field.setSelection(5)
        h.after(1_000)
        assertFalse("and not again as the wait ends", selectedAll())

        // a finger on the bar, typing nothing: the same
        h.field.setSelection(5)
        h.after(1_000)
        h.touch(pet()!!, body(), body().copy(ms = 60))
        val bar = h.bar
        val middle = Touch(bar.width / 2f, bar.height / 2f)
        val finger = h.finger(bar, middle)
        assertTrue("a finger down elsewhere: the tap ran", selectedAll())
        finger.up(middle)
        h.after(1_000)

        // a second tap on the pet is no other finger: the double tap's
        set(Gesture.TAP to KeyCommand.FieldStart, Gesture.DOUBLE to KeyCommand.SelectAll)
        h.field.setSelection(5)
        h.after(1_000)
        h.touch(pet()!!, body(), body().copy(ms = 60))
        h.after(60)
        h.touch(pet()!!, body(), body().copy(ms = 60))
        h.after(1_000)
        assertTrue("double tapped", selectedAll())

        // the tap's command goes to the engine ahead of the key's: 快捷输入's call before the letter's
        set(Gesture.TAP to KeyCommand.QuickInput, Gesture.DOUBLE to KeyCommand.FieldStart)
        h.touch(pet()!!, body(), body().copy(ms = 60))
        val sent = h.api.calls.size
        h.tap(h.key("q"))
        val calls = h.api.calls.drop(sent)
        val quick = calls.indexOf("triggerQuickPhrase()")
        assertTrue(calls.toString(), quick >= 0 && quick < calls.indexOfFirst { it.startsWith("sendKey") })
        h.after(1_000)

        // a finger on a bar button that opens a panel: the tap runs as it goes down, then the panel opens
        set(Gesture.TAP to KeyCommand.SelectAll, Gesture.DOUBLE to KeyCommand.FieldStart)
        val expand = h.service.getString(R.string.expand_toolbar)
        KeyboardHarness.all(h.inputView).firstOrNull { h.shown(it) && it.contentDescription == expand }?.let(h::tap)
        h.after(1_000)
        val clipboard = KeyboardHarness.all(h.inputView).first { h.shown(it) && it.contentDescription == h.service.getString(R.string.clipboard) }
        h.field.setSelection(5)
        h.after(1_000)
        h.touch(pet()!!, body(), body().copy(ms = 60))
        val onClipboard = Touch(clipboard.width / 2f, clipboard.height / 2f)
        val f = h.finger(clipboard, onClipboard)
        assertTrue("a finger down on the clipboard button: the tap ran", selectedAll())
        f.up(onClipboard)
        h.after(1_000)
        h.waitFor("the clipboard opened") { KeyboardHarness.all(h.inputView).any { h.shown(it) && it.contentDescription == h.service.getString(R.string.clipboard_search) } }
    }

    private fun event(down: Long, action: Int, vararg at: Pair<Int, Touch>): MotionEvent = MotionEvent.obtain(
        down, SystemClock.uptimeMillis(), action, at.size,
        at.map { (id, _) -> MotionEvent.PointerProperties().also { it.id = id; it.toolType = MotionEvent.TOOL_TYPE_FINGER } }.toTypedArray(),
        at.map { (_, t) -> MotionEvent.PointerCoords().also { it.x = t.x; it.y = t.y } }.toTypedArray(),
        0, 0, 1f, 1f, 0, 0, 0, 0,
    )

    // to the pet itself: Robolectric hands a split second finger the first one's place
    private fun send(v: View, e: MotionEvent) {
        v.dispatchTouchEvent(e)
        e.recycle()
        h.idle()
    }
}
