/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.content.ClipData
import android.content.ClipboardManager
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Rect
import android.inputmethodservice.InputMethodService
import android.text.InputType
import android.view.View
import android.view.ViewConfiguration
import android.view.ViewGroup
import android.view.accessibility.AccessibilityNodeInfo
import android.widget.ViewAnimator
import androidx.constraintlayout.widget.ConstraintLayout
import androidx.core.view.ViewCompat
import androidx.test.core.app.ApplicationProvider
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.pack.TestShelves
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.CandidateWord
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.theme.RasterPacks
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.engine.rs.RustPetActions
import org.fcitx.fcitx5.android.engine.rs.RustPetSpots
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.KeyboardHarness.Touch
import org.fcitx.fcitx5.android.input.bar.ToolbarButton
import org.fcitx.fcitx5.android.input.inLandscape
import org.fcitx.fcitx5.android.input.pet.PetActionStore
import org.fcitx.fcitx5.android.input.pet.PetPlacement
import org.fcitx.fcitx5.android.input.pet.PetSpotStore
import org.fcitx.fcitx5.android.input.pet.PetView
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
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
import kotlin.math.roundToInt

/** A pet standing on the keyboard over the app (uat/19-motion-notices.md MN-34–39): its frames drawn on their lower half only. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class PetAboveUatTest {

    private var harness: KeyboardHarness? = null
    private val h: KeyboardHarness get() = harness!!

    @get:Rule
    val prefs = PrefsRule()

    private val internal get() = AppPrefs.getInstance().internal
    private val dp get() = h.service.resources.displayMetrics.density

    @Before
    fun atOnce() {
        RasterPacks.atOnce()
        prefs.set(internal.petActions, PetActionStore.HEADER)
        prefs.set(internal.petSpots, PetSpotStore.HEADER)
        prefs.set(ThemeManager.prefs.petAbove, true)
    }

    @After
    fun close() {
        harness?.close()
        RasterPacks.putBack()
    }

    // the top half see-through: the app's under it, the bottom half the pet's
    private fun sheet(): ByteArray {
        val b = Bitmap.createBitmap(4 * FRAME, FRAME, Bitmap.Config.ARGB_8888)
        val c = Canvas(b)
        val paint = Paint().apply { color = Color.MAGENTA }
        for (i in 0 until 4) c.drawRect(i * FRAME.toFloat(), FRAME / 2f, (i + 1) * FRAME.toFloat(), FRAME.toFloat(), paint)
        return ByteArrayOutputStream().also { b.compress(Bitmap.CompressFormat.PNG, 100, it) }.toByteArray()
    }

    private fun theme(attrs: String = ""): Theme =
        RasterPacks.pack("""<pet place="above" size="56dp"$attrs><state name="idle" sheet="pet-idle.png" frames="4" fps="4"/></pet>""", mapOf("pet-idle.png" to sheet()))[0]

    private fun start(theme: Theme = theme(), inputType: Int = InputType.TYPE_CLASS_TEXT): KeyboardHarness {
        ThemeManager.setNormalModeTheme(theme)
        return KeyboardHarness(theme = theme).start(inputType = inputType).also {
            harness = it
            placed()
        }
    }

    // Robolectric draws no frame: the pre-draw pass that places the pet and the strip, by hand
    private fun placed() {
        h.relayout()
        h.inputView.viewTreeObserver.dispatchOnPreDraw()
        h.relayout()
        h.inputView.viewTreeObserver.dispatchOnPreDraw()
        // the bar's room for it is laid out on the frame after
        h.relayout()
    }

    private fun pet(): PetView = KeyboardHarness.find<PetView>(h.inputView)!!

    private fun petBox(): Rect = h.box(pet())

    private fun region() = InputMethodService.Insets().also(h.service::onComputeInsets)

    // in the pet's own pixels: the drawn bottom half's middle
    private fun body() = Touch(pet().width / 2f, pet().height * 3 / 4f)

    @Test
    @Uat("MN-34")
    fun itStandsOnTheKeyboardsTopEdgeTakingOnlyItsDrawnPixels() {
        start()
        val box = petBox()
        val keyboard = h.box(h.keyboard)
        val keys = h.box(h.board)
        assertEquals("on the top edge", keyboard.top, box.bottom)
        assertEquals("at the end", keys.right, box.right)
        assertEquals((56 * dp).roundToInt(), box.width())
        val insets = region()
        assertEquals("the app laid out to the keyboard as ever", keyboard.top, insets.contentTopInsets)
        assertEquals(InputMethodService.Insets.TOUCHABLE_INSETS_REGION, insets.touchableInsets)
        assertTrue("its body", insets.touchableRegion.contains(box.centerX(), box.top + box.height() * 3 / 4))
        assertFalse("its see-through top, the app's", insets.touchableRegion.contains(box.centerX(), box.top + box.height() / 4))
        assertFalse("beside it, the app's", insets.touchableRegion.contains(box.left - (20 * dp).toInt(), box.centerY()))
        assertTrue("the keys", insets.touchableRegion.contains(keyboard.centerX(), keyboard.centerY()))
        h.capture("PetAboveUatTest/standing", h.inputView)
    }

    @Test
    @Uat("MN-35")
    fun aTapRunsWhatTheUserSetButNotRightAfterAKey() {
        prefs.set(internal.petActions, RustPetActions.Empty.with(PetActionStore.Gesture.TAP, KeyCommand.SelectAll).serialize())
        start()
        h.field.setText("hello")
        h.field.setSelection(5)
        h.after(1_000)
        h.touch(pet(), body(), body().copy(ms = 60))
        h.after(500)
        assertEquals("selected all", 0 to 5, h.field.selectionStart to h.field.selectionEnd)
        h.field.setSelection(5)
        h.tap(h.keyNamed("space"))
        h.touch(pet(), body(), body().copy(ms = 60))
        h.after(500)
        val all = h.field.selectionStart == 0 && h.field.selectionEnd == h.field.text.length
        assertFalse("typing that brushed it: nothing", all)
    }

    // as a key's swipe: what reads the field is not run in a password one
    @Test
    @Uat("MN-35")
    fun aTapSetToCopyCopiesNoPassword() {
        prefs.set(internal.petActions, RustPetActions.Empty.with(PetActionStore.Gesture.TAP, KeyCommand.Copy).serialize())
        val clipboard = ApplicationProvider.getApplicationContext<android.content.Context>().getSystemService(ClipboardManager::class.java)
        fun copied(inputType: Int): String? {
            clipboard.setPrimaryClip(ClipData.newPlainText("", "-"))
            start(inputType = inputType)
            h.field.setText("hello")
            h.field.selectAll()
            h.after(1_000)
            h.touch(pet(), body(), body().copy(ms = 60))
            h.after(500)
            harness?.close()
            harness = null
            return clipboard.primaryClip?.getItemAt(0)?.text?.toString()
        }
        assertEquals("a text field: copied", "hello", copied(InputType.TYPE_CLASS_TEXT))
        assertEquals("a password: the clipboard as it was", "-", copied(InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD))
    }

    // to a screen reader: its double tap is a tap, a move back forgets the spot; faded, nothing of it is left
    @Test
    @Uat("MN-36")
    fun aScreenReaderTapsAndMovesItBackAndFadedFindsNothing() {
        prefs.set(internal.petActions, RustPetActions.Empty.with(PetActionStore.Gesture.TAP, KeyCommand.SelectAll).serialize())
        prefs.set(internal.petSpots, RustPetSpots(PetSpotStore.HEADER).with(PetSpotStore.Where(landscape = false, floating = false), PetPlacement.Spot(0.0, 0.5)))
        start()
        h.field.setText("hello")
        h.field.setSelection(5)
        val ctx = h.service
        val node = pet().createAccessibilityNodeInfo()
        assertEquals(ctx.getString(R.string.pet_name), pet().contentDescription?.toString())
        assertTrue(pet().performAccessibilityAction(AccessibilityNodeInfo.ACTION_CLICK, null))
        h.after(500)
        assertEquals("selected all", 0 to 5, h.field.selectionStart to h.field.selectionEnd)
        val back = node.actionList.first { it.label?.toString() == ctx.getString(R.string.pet_move_reset) }
        assertTrue(pet().performAccessibilityAction(back.id, null))
        placed()
        assertTrue(internal.petSpots.getValue(), RustPetSpots(internal.petSpots.getValue()).isEmpty)
        assertEquals("where the theme puts it", h.box(h.board).right, petBox().right)
        val box = petBox()
        h.inputView.abovePet!!.cursorAt(box.exactCenterX(), box.top + 10f, box.top + 60f)
        h.after(500)
        val faded = pet().createAccessibilityNodeInfo()
        assertNull(pet().contentDescription)
        assertFalse("no click of its own", faded.actionList.any { it.id == AccessibilityNodeInfo.ACTION_CLICK && it.label != null })
        assertTrue("no moves", faded.actionList.none { it.label?.toString() == ctx.getString(R.string.pet_move_reset) })
    }

    @Test
    @Uat("MN-36")
    fun heldItIsDraggedAndStaysWhereLetGo() {
        start()
        val keys = h.box(h.board)
        val long = ViewConfiguration.getLongPressTimeout().toLong()
        val was = petBox()
        assertTrue("its body where it stands", region().touchableRegion.contains(was.centerX(), was.top + was.height() * 3 / 4))
        val body = Rect(was.left, was.centerY() + 4, was.right, was.bottom)
        h.drag(body, body.exactCenterX() - 2000, body.exactCenterY() - 200 * dp, holdMs = long + 100)
        placed()
        val box = petBox()
        assertEquals("snapped to the left edge", keys.left, box.left)
        val insets = region()
        assertTrue("its body where let go", insets.touchableRegion.contains(box.centerX(), box.top + box.height() * 3 / 4))
        assertFalse("where it stood, the app's", insets.touchableRegion.contains(was.centerX(), was.top + was.height() * 3 / 4))
        assertTrue("up over the app", box.bottom < h.box(h.keyboard).top - 100 * dp)
        assertTrue(internal.petSpots.getValue(), internal.petSpots.getValue().startsWith("@1\nport-docked\t0.0\t"))
        h.capture("PetAboveUatTest/dragged", h.inputView)
        // the view made anew, as a theme change makes it: the spot kept
        h.recreate()
        placed()
        assertEquals(box, petBox())
    }

    private fun cursorTold(): Boolean {
        val imm = h.service.getSystemService(android.view.inputmethod.InputMethodManager::class.java)
        return imm.javaClass.getMethod("isCursorAnchorInfoEnabled").invoke(imm) as Boolean
    }

    // the board stops the cursor's places once it has its own: gone, the pet wants them again
    @Test
    @Uat("MN-37")
    fun afterTheFloatingVoiceKeyboardItFollowsTheCursorAgain() {
        TestShelves.use(text = true, voice = true)
        prefs.set(internal.voiceBoardOn, true)
        start()
        val board = h.inputView.voiceBoard
        assertTrue(board.shown)
        assertTrue(cursorTold())
        board.cursorAt(10f, 60f)
        assertFalse(cursorTold())
        h.tap(KeyboardHarness.all(h.inputView).first { h.shown(it) && it.contentDescription == h.service.getString(R.string.voice_board_back) })
        h.after(100)
        placed()
        assertFalse(board.shown)
        assertTrue(cursorTold())
    }

    @Test
    @Uat("MN-37")
    fun theCursorUnderItFadesItAndTheAppGetsTheTouches() {
        start()
        val box = petBox()
        h.inputView.abovePet!!.cursorAt(box.exactCenterX(), box.top + 10f, box.top + 60f)
        h.after(500)
        assertEquals(0.35f, pet().alpha, 0.01f)
        assertFalse("faded, all the app's", region().touchableRegion.contains(box.centerX(), box.top + box.height() * 3 / 4))
        h.capture("PetAboveUatTest/faded", h.inputView)
        h.inputView.abovePet!!.cursorAt(box.left - 200f, box.top + 10f, box.top + 60f)
        h.after(500)
        assertEquals(1f, pet().alpha, 0.01f)
        assertTrue(region().touchableRegion.contains(box.centerX(), box.top + box.height() * 3 / 4))
    }

    @Test
    @Uat("MN-38")
    fun shortOfRoomOrTurnedOffItSitsAtTheBarsEnd() {
        prefs.set(internal.petActions, RustPetActions.Empty.with(PetActionStore.Gesture.TAP, KeyCommand.SelectAll).serialize())
        start()
        h.inLandscape {
            placed()
            // short of room it stays the bar's: inside ⌄, which stays at the end
            val hide = h.box(hide())
            assertTrue("landscape: ⌄ $hide right of the pet ${petBox()}", hide.left >= petBox().left + (petBox().width() * pet().scaleX).roundToInt())
            assertEquals("landscape: ⌄ at the bar's end", h.box(h.bar).right, hide.right)
            assertAtBarEnd("landscape")
            assertTapped("landscape")
            h.capture("PetAboveUatTest/landscape", h.inputView)
        }
        harness?.close()
        prefs.set(ThemeManager.prefs.petAbove, false)
        start()
        // a theme's bar-end pet, as ever: past the bar's end
        assertTrue("turned off: ${h.box(h.bar)} ends before the pet ${petBox()}", h.box(h.bar).right <= petBox().left)
        assertAtBarEnd("turned off")
        assertTapped("turned off")
    }

    // at the bar's end it takes the gestures still, drawn smaller
    private fun assertTapped(what: String) {
        h.field.setText("hello")
        h.field.setSelection(5)
        h.after(1_000)
        val s = pet().scaleX
        val at = Touch(pet().width * s / 2, pet().height * s * 3 / 4)
        h.touch(pet(), at, at.copy(ms = 60))
        h.after(500)
        assertEquals("$what: selected all", 0 to 5, h.field.selectionStart to h.field.selectionEnd)
        val reset = h.service.getString(R.string.pet_move_reset)
        assertTrue("$what: nothing to move it by", pet().createAccessibilityNodeInfo().actionList.none { it.label?.toString() == reset })
    }

    @Test
    @Uat("MN-38")
    fun draggedOutOfItsSunkPlaceInLandscapeItShrinksAtTheBarsEndThoughSetDownSlowly() {
        // a gesture set, so at the bar's end it is still a screen reader's node, whose place said above must go
        prefs.set(internal.petActions, RustPetActions.Empty.with(PetActionStore.Gesture.TAP, KeyCommand.SelectAll).serialize())
        prefs.set(AppPrefs.getInstance().advanced.keyboardMotion, true)
        prefs.set(AppPrefs.getInstance().advanced.disableAnimation, false)
        start(theme(""" offset-x="16dp" offset-y="24dp""""))
        h.inLandscape {
            placed()
            val was = petBox()
            assertEquals("landscape: sunk 24dp, standing", h.box(h.keyboard).top + (24 * dp).roundToInt(), was.bottom)
            assertEquals(1f, pet().scaleX)
            assertNotNull("standing: where it stands told", ViewCompat.getStateDescription(pet()))
            val long = ViewConfiguration.getLongPressTimeout().toLong()
            val body = Rect(was.left, was.centerY() + 4, was.right, was.bottom)
            h.drag(body, body.exactCenterX() - 100 * dp, body.exactCenterY() - 200 * dp, holdMs = long + 100)
            placed()
            // past the 100 ms of being set down
            h.after(500)
            assertTrue("shrunk at the bar's end: ${pet().scaleX}", pet().scaleX < 1f)
            assertAtBarEnd("dragged out")
            assertNull("where it stood above, no more", ViewCompat.getStateDescription(pet()))
        }
    }

    @Test
    @Uat("MN-39")
    fun withNothingPinnedAtTheRightTheIdleBarsMiddleStillMakesWayForTheSunkPet() {
        prefs.set(internal.toolbarButtons, "undo,redo,cursor_move,clipboard,globe,-emoji,-handwriting,-voice,-hide,|")
        start(theme(""" offset-x="16dp" offset-y="24dp""""))
        assertEquals("nothing pinned", null, h.inputView.kawaiiBar.shownButton(ToolbarButton.Hide))
        val box = petBox()
        assertEquals("sunk 24dp", h.box(h.keyboard).top + (24 * dp).roundToInt(), box.bottom)
        val middle = KeyboardHarness.all(h.inputView.kawaiiBar.view).filterIsInstance<ViewAnimator>().filter { it !== h.inputView.kawaiiBar.view && it.isShown }.toList()
        assertTrue("the idle bar's middle", middle.isNotEmpty())
        for (v in middle) assertTrue("the middle ${h.box(v)} ends before the pet $box", h.box(v).right <= box.left)
        // the suggestions too, though gone without one: what they would span ends before it as well
        val row = middle[0].parent as ViewGroup
        val before = (0 until row.childCount).map(row::getChildAt)
            .filter { (it.layoutParams as ConstraintLayout.LayoutParams).endToStart != ConstraintLayout.LayoutParams.UNSET }
        assertEquals("the toolbar's middle and the suggestions", 2, before.size)
        for (v in before) {
            val end = (v.layoutParams as ViewGroup.MarginLayoutParams).marginEnd
            assertTrue("$v ends $end short of the bar's end, before the pet $box", h.box(row).right - end <= box.left)
        }
    }

    // the theme sinks it at the start: the words and the idle bar's middle begin past it, as they end before it at the end
    @Test
    @Uat("MN-39")
    fun sunkIntoTheBarsStartTheWordsAndTheIdleMiddleBeginPastIt() {
        start(theme(""" align="top-start" offset-x="16dp" offset-y="24dp""""))
        val box = petBox()
        assertEquals("sunk 24dp", h.box(h.keyboard).top + (24 * dp).roundToInt(), box.bottom)
        assertTrue("at the start: $box", box.right < h.box(h.board).centerX())
        val middle = KeyboardHarness.all(h.inputView.kawaiiBar.view).filterIsInstance<ViewAnimator>().filter { it !== h.inputView.kawaiiBar.view && it.isShown }.toList()
        assertTrue("the idle bar's middle", middle.isNotEmpty())
        for (v in middle) assertTrue("the middle ${h.box(v)} begins past the pet $box", h.box(v).left >= box.right)
        h.api.candidates = Array(30) { CandidateWord("", "字$it", "") }
        h.emit(HostEvent.Candidates(30, h.api.candidates.toList()))
        h.idle()
        placed()
        val words = h.box(h.inputView.findViewById<View>(R.id.candidate_view))
        assertTrue("the words $words begin past the pet $box", words.left >= box.right)
        assertEquals("the pet where it was", box, petBox())
    }

    private fun hide(): View = h.inputView.kawaiiBar.shownButton(ToolbarButton.Hide)!!

    private fun assertAtBarEnd(what: String) {
        val box = petBox()
        val bar = h.box(h.bar)
        val drawn = (box.height() * pet().scaleY).roundToInt()
        assertTrue("$what: on the bar's row", box.top >= bar.top && box.top + drawn <= bar.bottom)
        assertFalse("$what: nothing over the app", region().touchableRegion.contains(box.centerX(), h.box(h.keyboard).top - 4))
    }

    @Test
    @Uat("MN-39")
    fun sunkIntoTheBarsEndItStandsInsideTheEndButtonWhichStays() {
        start()
        val hideAt = h.box(hide())
        harness?.close()
        // in from the end by the theme, or dragged short of it: just inside ⌄ all the same
        val dragged = RustPetSpots(PetSpotStore.HEADER).with(PetSpotStore.Where(landscape = false, floating = false), PetPlacement.Spot(0.9, -0.75))
        for ((what, theme, spots) in listOf(Triple("the theme's", theme(""" offset-x="16dp" offset-y="24dp""""), PetSpotStore.HEADER), Triple("dragged", theme(), dragged))) {
            prefs.set(internal.petSpots, spots)
            start(theme)
            val box = petBox()
            assertEquals("$what: sunk 24dp", h.box(h.keyboard).top + (24 * dp).roundToInt(), box.bottom)
            assertEquals("$what: ⌄ where it is with the pet standing", hideAt, h.box(hide()))
            assertTrue("$what: ⌄ $hideAt right of the pet $box", hideAt.left >= box.right)
            for (b in ToolbarButton.entries) {
                val v = h.inputView.kawaiiBar.shownButton(b)?.takeIf { it.visibility == View.VISIBLE } ?: continue
                assertFalse("$what: $b ${h.box(v)} under the pet $box", Rect.intersects(h.box(v), box))
            }
            h.api.candidates = Array(30) { CandidateWord("", "字$it", "") }
            h.emit(HostEvent.Candidates(30, h.api.candidates.toList()))
            h.idle()
            placed()
            val words = h.box(h.inputView.findViewById<View>(R.id.candidate_view))
            val expand = h.box(h.inputView.findViewById<View>(R.id.expand_candidate_btn))
            assertTrue("$what: the words $words end before the pet $box", words.right <= box.left)
            assertEquals("$what: typing, ⌄ where it was", hideAt.right, expand.right)
            assertTrue("$what: ⌄ $expand right of the pet $box", expand.left >= box.right)
            assertEquals("$what: the pet where it was", box, petBox())
            if (what == "the theme's") h.capture("PetAboveUatTest/sunk_candidates", h.inputView)
            harness?.close()
            harness = null
        }
    }

    private companion object {
        const val FRAME = 64
    }
}
