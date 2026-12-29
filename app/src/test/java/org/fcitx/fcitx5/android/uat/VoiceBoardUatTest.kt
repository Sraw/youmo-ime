/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.graphics.Region
import android.inputmethodservice.InputMethodService
import android.os.SystemClock
import android.text.InputType
import android.view.MotionEvent
import android.view.View
import android.view.inputmethod.EditorInfo
import android.widget.TextView
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.data.pack.TestShelves
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.engine.rs.RustVoiceBoard
import org.fcitx.fcitx5.android.engine.rs.RustVoiceBoard.Slot
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.inLandscape
import org.fcitx.fcitx5.android.input.floating.FloatingStore
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.input.voice.VoiceBoardView
import org.fcitx.fcitx5.android.input.voice.VoicePermissionActivity
import kotlinx.coroutines.CompletableDeferred
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import kotlin.math.ceil

/** 悬浮语音键盘 on the real keyboard, the recognizer alone a fake. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class VoiceBoardUatTest : VoiceTapUat() {

    private val prefs = AppPrefs.getInstance().internal

    @After
    fun forget() {
        prefs.voiceBoardOn.setValue(false)
        prefs.voiceBoardSlots.setValue("")
        prefs.voiceBoardUndo.setValue(true)
        for (landscape in listOf(false, true)) FloatingStore.keepVoiceSpot(landscape, null)
    }

    private fun open(inputType: Int = MULTI_LINE) {
        allowMicrophone()
        prefs.voiceBoardOn.setValue(true)
        h.start(inputType)
        h.advance(100)
    }

    private val up get() = h.inputView.voiceBoard.shown
    private val board get() = KeyboardHarness.all(h.inputView).filterIsInstance<VoiceBoardView>().single()
    private fun key(name: Int): View = keyNamed(string(name))
    private fun keyNamed(name: String): View = described(name, board) ?: error("no $name on the board")
    private val talkKey: View
        get() = KeyboardHarness.all(board).first { h.shown(it) && it.javaClass.simpleName == "TalkKey" }

    private fun run(command: KeyCommand) {
        h.inputView.kawaiiBar.press(org.fcitx.fcitx5.android.input.bar.ToolbarButton.entries.first { it.name == command.name }, h.inputView)
        h.advance(100)
    }

    private fun finger(action: Int, dy: Float = 0f) {
        val v = talkKey
        val e = MotionEvent.obtain(down, SystemClock.uptimeMillis(), action, v.width / 2f, v.height / 2f + dy * h.service.resources.displayMetrics.density, 0)
        v.dispatchTouchEvent(e)
        e.recycle()
        h.idle()
    }

    private var down = 0L

    private fun press() {
        down = SystemClock.uptimeMillis()
        finger(MotionEvent.ACTION_DOWN)
    }

    private fun lift(dy: Float = 0f) {
        finger(MotionEvent.ACTION_UP, dy)
        h.advance(1000)
    }

    private fun talk(text: String) {
        press()
        h.advance(400)
        hears(text)
        lift()
    }

    // shown at the talk's next look
    private fun hears(text: String) {
        voice.hearing(text)
        h.advance(100)
    }

    private fun insets() = InputMethodService.Insets().also(h.service::onComputeInsets)

    @Test
    @Uat("VO-122")
    fun heldTalkedAndLiftedItIsTypedAndTheAppIsNotPushedUp() {
        open()
        assertTrue(up)
        assertEquals(View.INVISIBLE, h.keyboard.visibility)
        press()
        h.advance(400)
        assertEquals(1, voice.opened)
        hears("周六早上八点在南门集合")
        assertTrue("shown in the field as it is said", text().startsWith("周六早上八点"))
        finger(MotionEvent.ACTION_UP)
        h.relayout()
        h.advance(1000)
        assertTrue(text(), text().startsWith("周六早上八点在南门集合"))
        assertEquals(-1 to -1, composing())
        assertEquals(1, voice.closes)
        assertNull(h.inputView.hold)
        assertEquals(h.inputView.rootView.height, insets().contentTopInsets)
        h.relayout()
        val words = KeyboardHarness.all(talkKey).filterIsInstance<TextView>().first { h.shown(it) }
        assertEquals(string(R.string.voice_board_talk), words.text.toString())
        assertEquals("not in the last words' width", ceil(words.paint.measureText(words.text.toString())).toInt(), words.width)
    }

    @Test
    @Uat("VO-123")
    fun aPasswordsAndANumbersFieldKeepTheOrdinaryKeyboard() {
        open()
        assertTrue(up)
        for (type in listOf(InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD, InputType.TYPE_CLASS_NUMBER, InputType.TYPE_CLASS_PHONE, InputType.TYPE_CLASS_DATETIME)) {
            h.start(type)
            assertFalse("type $type", up)
            assertEquals(View.VISIBLE, h.keyboard.visibility)
            assertTrue(prefs.voiceBoardOn.getValue())
            run(KeyCommand.VoiceBoard)
            assertFalse("type $type", up)
            assertEquals(listOf(string(R.string.voice_board_not_here)), h.noticeTexts())
        }
        h.start(MULTI_LINE)
        assertTrue(up)
        // asked for suggestions of the next field, this one's board still up
        fun next(type: Int) = h.inputView.voiceBoard.showsIn(EditorInfo().apply { inputType = type })
        assertFalse(next(InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_WEB_PASSWORD))
        assertTrue(next(MULTI_LINE))
    }

    // the hidden keyboard would take the app's touches
    @Test
    @Uat("VO-124")
    fun onlyTheBoardTakesTouches() {
        open()
        val region = Region(insets().touchableRegion)
        assertEquals(InputMethodService.Insets.TOUCHABLE_INSETS_REGION, insets().touchableInsets)
        assertEquals(h.box(board), region.bounds)
        assertTrue(region.isRect)
        h.tap(key(R.string.voice_board_back))
        h.advance(100)
        assertFalse(up)
        assertTrue(insets().contentTopInsets < h.inputView.rootView.height)
    }

    @Test
    @Uat("VO-126")
    fun slidUpItTypesNothingAndSlidBackItDoes() {
        open()
        press()
        h.advance(400)
        hears("不要这句")
        finger(MotionEvent.ACTION_MOVE, dy = -71f)
        assertTrue(string(R.string.voice_board_cancel) !in shown())
        finger(MotionEvent.ACTION_MOVE, dy = -73f)
        assertTrue(string(R.string.voice_board_cancel) in shown())
        lift(dy = -73f)
        assertEquals("", text())
        assertEquals(1, voice.closes)
        press()
        h.advance(400)
        hears("要这句")
        finger(MotionEvent.ACTION_MOVE, dy = -80f)
        finger(MotionEvent.ACTION_MOVE, dy = -10f)
        lift()
        assertTrue(text(), text().startsWith("要这句"))
    }

    @Test
    @Uat("VO-127")
    fun tappedItTalksOnTillTappedAgain() {
        open()
        press()
        h.advance(80)
        lift()
        assertNotNull(h.inputView.hold)
        assertTrue(string(R.string.voice_board_tap_hint) in shown())
        hears("我们走吧")
        press()
        h.advance(80)
        lift()
        assertTrue(text(), text().startsWith("我们走吧"))
        assertNull(h.inputView.hold)
        assertEquals(1, voice.opened)
        assertEquals(1, voice.closes)
    }

    @Test
    @Uat("VO-128")
    fun aMarkPressedAfterATalkTakesTheTalksOwnMarksPlace() {
        open()
        press()
        h.advance(400)
        voice.said += "我们明天早上八点见。"
        lift()
        assertEquals("我们明天早上八点见。", text())
        h.tap(keyNamed("？"))
        h.advance(200)
        assertEquals("我们明天早上八点见？", text())
        h.tap(keyNamed("？"))
        h.advance(200)
        assertEquals("我们明天早上八点见？？", text())
    }

    // pressed while the last words are recognized, it waits for them
    @Test
    @Uat("VO-128")
    fun aKeyPressedBesideATalkIsDoneAfterItsText() {
        open()
        press()
        h.advance(80)
        lift()
        hears("好的")
        h.tap(keyNamed("，"))
        h.advance(1000)
        assertEquals("好的，", text().replace("。", ""))
        press()
        h.advance(80)
        lift()
        hears("走了")
        val before = h.api.calls.size
        h.tap(key(R.string.a11y_key_backspace))
        h.advance(1000)
        assertTrue(text(), "走了" in text())
        assertTrue(h.api.calls.drop(before).any { it.startsWith("sendKey(sym=$BACKSPACE,") })
    }

    // the talk is over, its text and the key still on their way through the engine's thread
    @Test
    @Uat("VO-128", "VO-135")
    fun aKeyThatWaitedForATalkIsNotDoneInAnotherField() {
        for (name in listOf(string(R.string.a11y_key_backspace), "，")) {
            open()
            press()
            h.advance(80)
            lift()
            hears("好的")
            val engine = CompletableDeferred<Unit>()
            h.service.postFcitxJob { engine.await() }
            h.tap(keyNamed(name))
            h.advance(1000)
            h.another()
            val before = h.api.calls.size
            engine.complete(Unit)
            h.advance(1000)
            assertEquals(name, 0, deletes(before))
            assertFalse(text(), "，" in text())
        }
    }

    private fun deletes(from: Int) = h.api.calls.drop(from).count { it.startsWith("sendKey(sym=$BACKSPACE,") && "up=false" in it }

    // each repeat used to wait for the text, then deleted what stood before it
    @Test
    @Uat("VO-128")
    fun backspaceHeldBesideATalkIsOnePressOfIt() {
        open()
        press()
        h.advance(80)
        lift()
        hears("好的")
        val before = h.api.calls.size
        val v = key(R.string.a11y_key_backspace)
        val finger = h.finger(v, KeyboardHarness.Touch(v.width / 2f, v.height / 2f))
        h.advance(3000)
        assertTrue(text(), "好的" in text())
        assertEquals("held on past the text too", 1, deletes(before))
        finger.up(KeyboardHarness.Touch(v.width / 2f, v.height / 2f))
        h.advance(200)
        assertEquals(1, deletes(before))
        val again = h.finger(v, KeyboardHarness.Touch(v.width / 2f, v.height / 2f))
        h.advance(2000)
        assertTrue("with no talk it repeats", deletes(before) > 3)
        again.up(KeyboardHarness.Touch(v.width / 2f, v.height / 2f))
    }

    @Test
    @Uat("VO-129")
    fun undoTakesBackWhatWasSaidAndNothingElse() {
        open()
        h.field.setText("前面")
        h.field.setSelection(2)
        h.relayout()
        talk("说错了")
        assertTrue(h.noticeTexts().toString(), h.noticeTexts().any { it == h.service.getString(R.string.voice_board_typed, 3) })
        h.advance(100)
        undo()
        assertEquals("前面", text())
        talk("这次")
        val said = text()
        h.field.setSelection(0)
        h.advance(100)
        undo()
        assertEquals("the cursor moved: nothing deleted", said, text())
    }

    private fun undo() {
        val action = KeyboardHarness.all(h.notice()!!.contentView).first { it is android.widget.TextView && it.text.toString() == string(R.string.learning_undo) }
        action.performClick()
        h.advance(200)
    }

    @Test
    @Uat("VO-129")
    fun undoIsNotOfferedWhereItsSwitchIsOff() {
        prefs.voiceBoardUndo.setValue(false)
        open()
        talk("说完了")
        assertTrue(h.notice() == null || string(R.string.learning_undo) !in h.noticeTexts())
    }

    @Test
    @Uat("VO-130")
    fun aSlotTypesItsTextAsItIsAndRunsItsCommand() {
        prefs.voiceBoardSlots.setValue(RustVoiceBoard.withSlot("", 0, Slot(Slot.Kind.TEXT, "收到")))
        prefs.voiceBoardSlots.setValue(RustVoiceBoard.withSlot(prefs.voiceBoardSlots.getValue(), 1, Slot(Slot.Kind.COMMAND, "select_all")))
        prefs.voiceBoardSlots.setValue(RustVoiceBoard.withSlot(prefs.voiceBoardSlots.getValue(), 2, Slot(Slot.Kind.COMMAND, "not_yet_made")))
        open()
        h.tap(keyNamed("收到"))
        h.advance(100)
        assertEquals("收到", text())
        h.tap(keyNamed(string(R.string.voice_board_unknown)))
        h.advance(100)
        assertEquals("收到", text())
        h.tap(keyNamed(string(org.fcitx.fcitx5.android.input.keyboard.KeyShortcutLooks.of(KeyCommand.SelectAll).label)))
        h.advance(100)
        assertEquals(0 to 2, h.field.selectionStart to h.field.selectionEnd)
    }

    @Test
    @Uat("VO-131")
    fun aPanelOpensInTheOrdinaryKeyboardAndTheBoardComesBackAsItCloses() {
        open()
        h.tap(keyNamed(string(org.fcitx.fcitx5.android.input.keyboard.KeyShortcutLooks.of(KeyCommand.Clipboard).label)))
        h.advance(300)
        assertFalse(up)
        assertTrue(h.inputView.voiceBoard.aside)
        assertEquals(View.VISIBLE, h.keyboard.visibility)
        h.inputView.windowManager.attachWindow(org.fcitx.fcitx5.android.input.keyboard.KeyboardWindow)
        h.advance(300)
        assertTrue(up)
    }

    @Test
    @Uat("VO-132")
    fun draggedItStaysWhereItIsLeftAndNeverDocks() {
        open()
        val bar = key(R.string.voice_board_move)
        val from = h.box(board)
        h.drag(bar, h.box(bar).exactCenterX(), h.box(bar).exactCenterY() - 600f)
        h.advance(200)
        val at = h.box(board)
        assertTrue("$from $at", at.top < from.top - 300)
        h.hide()
        h.start(MULTI_LINE)
        assertEquals(at, h.box(board))
        h.drag(bar, h.box(bar).exactCenterX(), h.inputView.rootView.height + 800f)
        h.advance(200)
        assertTrue(up)
        assertTrue(h.box(board).bottom <= h.inputView.rootView.height)
        assertNotNull(FloatingStore.voiceSpot(landscape = false))
        assertNull(FloatingStore.voiceSpot(landscape = true))
    }

    @Test
    @Uat("VO-133")
    fun theToolbarButtonOpensItAndItsKeyboardKeyGoesBackToTheStyleThere() {
        allowMicrophone()
        val style = ThemeManager.prefs.keyboardStylePortrait.getValue()
        h.start(MULTI_LINE)
        assertFalse(up)
        run(KeyCommand.VoiceBoard)
        assertTrue(up)
        h.tap(key(R.string.voice_board_back))
        h.advance(100)
        assertFalse(up)
        assertFalse(prefs.voiceBoardOn.getValue())
        assertEquals(style, ThemeManager.prefs.keyboardStylePortrait.getValue())
        assertTrue(h.keys().any { it.id == "space" })
    }

    @Test
    @Uat("VO-134")
    fun putAwayItComesBackInTheNextField() {
        open()
        h.hide()
        h.start(MULTI_LINE)
        assertTrue(up)
    }

    @Test
    @Uat("VO-135")
    fun leftWhileTalkingWhatWasHeardIsTypedAndTheMicrophoneClosed() {
        open()
        press()
        h.advance(400)
        hears("还没说完")
        h.finish()
        h.advance(1000)
        assertTrue(text(), text().startsWith("还没说完"))
        assertEquals(1, voice.closes)
        assertNull(h.inputView.hold)
    }

    @Test
    @Uat("VO-135")
    fun hiddenWhileTalkingWhatWasHeardIsTyped() {
        open()
        press()
        h.advance(80)
        lift()
        hears("先收起来")
        h.hide()
        h.advance(1000)
        assertTrue(text(), text().startsWith("先收起来"))
        assertEquals(1, voice.closes)
    }

    @Test
    @Uat("VO-135")
    fun leftWhereALiftWouldCancelNothingIsTyped() {
        open()
        press()
        h.advance(400)
        hears("不要了")
        finger(MotionEvent.ACTION_MOVE, dy = -100f)
        val left = h.field
        h.start(MULTI_LINE, fieldId = 8)
        h.advance(1000)
        assertEquals("", left.text.toString())
        assertEquals("", text())
        assertEquals(1, voice.closes)
    }

    @Test
    @Uat("VO-135")
    fun aCallEndsItAndWhatWasSaidIsTyped() {
        open()
        press()
        h.advance(400)
        hears("电话来了")
        voice.interrupted()
        h.advance(1000)
        assertTrue(text(), text().startsWith("电话来了"))
        assertEquals(1, voice.closes)
    }

    // the talk's words cannot compose over a selection: they show on the key, the selected text back on 撤销
    @Test
    @Uat("VO-138")
    fun overASelectionItsWordsShowOnTheKeyAndUndoPutsTheSelectedTextBack() {
        open()
        h.field.setText("明天开会")
        h.field.setSelection(0, 2)
        h.advance(200)
        press()
        h.advance(400)
        hears("后天")
        assertEquals("明天开会", text())
        assertTrue(shown().toString(), "后天" in shown())
        lift()
        assertEquals("后天开会", text().replace("。", ""))
        undo()
        assertEquals("明天开会", text())
    }

    @Test
    @Uat("VO-138")
    fun aSelectionGoneBeforeItsWordsLandIsNotPutBack() {
        open()
        h.field.setText("明天开会")
        h.field.setSelection(0, 2)
        h.advance(200)
        press()
        h.advance(400)
        h.field.setSelection(4)
        h.advance(200)
        hears("好")
        lift()
        assertEquals("明天开会好", text().replace("。", ""))
        undo()
        assertEquals("明天开会", text())
    }

    // a mark over the talk's own is only its while the keyboard stays
    @Test
    @Uat("VO-134")
    fun hiddenItForgetsWhatWasSaid() {
        open()
        press()
        h.advance(400)
        voice.said += "我们明天早上八点见。"
        lift()
        h.hide()
        h.restart()
        h.advance(100)
        assertTrue(up)
        h.tap(keyNamed("？"))
        h.advance(200)
        assertEquals("我们明天早上八点见。？", text())
    }

    @Test
    @Uat("VO-135")
    fun turnedWhileTalkingWhatWasHeardIsTypedOnceAndTheMicrophoneClosed() {
        open()
        press()
        h.advance(400)
        hears("转屏也不丢")
        h.inLandscape {
            h.turn()
            h.advance(1000)
            assertEquals("转屏也不丢", text().replace("。", ""))
            assertEquals(-1 to -1, composing())
            assertEquals(voice.opened, voice.closes)
            assertNull(h.inputView.hold)
            assertTrue(up)
            talk("横着说")
            assertTrue(text(), "横着说" in text())
        }
    }

    @Test
    @Uat("VO-137")
    fun theEnterKeyIsTheFields() {
        allowMicrophone()
        prefs.voiceBoardOn.setValue(true)
        h.start(InputType.TYPE_CLASS_TEXT, imeOptions = android.view.inputmethod.EditorInfo.IME_ACTION_SEARCH)
        assertTrue(up)
        val before = enters()
        h.tap(keyNamed(org.fcitx.fcitx5.android.input.broadcast.ReturnKeyDrawableComponent.appearanceFromEditorInfo(h.info).label(h.service).toString()))
        h.advance(200)
        assertEquals(before + 1, enters())
    }

    // a double tap is the click a screen reader makes; no holding
    @Test
    @Uat("VO-139")
    fun aScreenReaderStartsAndEndsItWithADoubleTapAndMovesIt() {
        open()
        assertEquals(string(R.string.voice_board_talk_said), talkKey.contentDescription)
        talkKey.performClick()
        h.advance(400)
        assertEquals(string(R.string.voice_board_listening_said), talkKey.contentDescription)
        hears("读屏也能说")
        talkKey.performClick()
        h.advance(1000)
        assertTrue(text(), text().startsWith("读屏也能说"))
        val bar = key(R.string.voice_board_move)
        val was = h.box(board).top
        val node = bar.createAccessibilityNodeInfo()
        val upwards = node.actionList.first { it.label == string(R.string.voice_board_move_up) }
        bar.performAccessibilityAction(upwards.id, null)
        h.advance(100)
        assertTrue(h.box(board).top < was)
    }

    @Test
    @Uat("VO-137")
    fun aTerminalIsTalkedInto() {
        allowMicrophone()
        prefs.voiceBoardOn.setValue(true)
        h.start(terminal = true)
        assertTrue(up)
        press()
        h.advance(400)
        hears("你好")
        lift()
        assertTrue(text(), text().startsWith("你好"))
    }

    @Test
    @Uat("VO-125")
    fun withoutTheVoicePackItIsNotOpened() {
        allowMicrophone()
        h.start(MULTI_LINE)
        TestShelves.use(text = true, voice = false)
        h.idle()
        run(KeyCommand.VoiceBoard)
        assertFalse(up)
        assertFalse(prefs.voiceBoardOn.getValue())
        assertEquals(listOf(string(R.string.pack_voice_needed)), h.noticeTexts())
    }

    @Test
    @Uat("VO-136")
    fun withoutTheMicrophonesPermissionItAsksAndOpensNone() {
        prefs.voiceBoardOn.setValue(true)
        h.start(MULTI_LINE)
        press()
        h.advance(400)
        assertEquals(VoicePermissionActivity::class.java.name, shadowOf(RuntimeEnvironment.getApplication()).nextStartedActivity?.component?.className)
        lift()
        assertEquals(0, voice.opened)
        assertNull(h.inputView.hold)
        allowMicrophone()
        talk("可以说了")
        assertTrue(text(), text().startsWith("可以说了"))
    }

    private companion object {
        const val BACKSPACE = 0xff08
    }
}
