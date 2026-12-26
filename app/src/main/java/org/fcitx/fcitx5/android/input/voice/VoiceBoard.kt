/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import android.graphics.Rect
import android.text.InputType
import android.view.View
import android.view.inputmethod.EditorInfo
import androidx.constraintlayout.widget.ConstraintLayout.LayoutParams
import androidx.core.view.isInvisible
import androidx.core.view.isVisible
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.core.CapabilityFlags
import org.fcitx.fcitx5.android.data.pack.PackStore
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.rs.RustVoiceBoard
import org.fcitx.fcitx5.android.input.InputView
import org.fcitx.fcitx5.android.input.floating.FloatingCorners
import org.fcitx.fcitx5.android.input.floating.FloatingKeyboard.Spot
import org.fcitx.fcitx5.android.input.floating.FloatingPlacer
import org.fcitx.fcitx5.android.input.floating.FloatingStore
import org.fcitx.fcitx5.android.input.keyboard.KeyAction
import org.fcitx.fcitx5.android.input.keyboard.KeyActionListener
import org.fcitx.fcitx5.android.input.keyboard.KeyboardArea
import org.fcitx.fcitx5.android.input.keyboard.KeyboardWindow
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.input.shortcut.KeyShortcut
import org.fcitx.fcitx5.android.input.wm.InputWindowManager
import org.fcitx.fcitx5.android.pack.PackKind
import splitties.dimensions.dp

/**
 * 悬浮语音键盘 beside the input view's ordinary keyboard, which is hidden and kept while this one shows: where the shown
 * one is asked for (touches, notices, insets), it is this one's place.
 */
class VoiceBoard(
    private val inputView: InputView,
    private val windowManager: InputWindowManager,
    private val keyboardWindow: KeyboardWindow,
    private val listener: () -> KeyActionListener,
) {
    private val context = inputView.context
    private val service = inputView.service
    private val prefs = AppPrefs.getInstance().internal
    private val landscape = KeyboardArea.landscape(context)

    private val board by lazy { VoiceBoardView(context, inputView.theme, ::press, ::drag, ::dropped, ::step) }
    private var made: FloatingPlacer? = null

    /** What the finger and the other keys do to a talk. */
    private lateinit var talk: VoiceBoardTalk

    var shown = false
        private set

    /** The ordinary keyboard is up for a panel opened from here. */
    var aside = false
        private set

    // the panel asked for has come: gone, this one is back
    private var panelSeen = false

    /** Null while the ordinary keyboard is the one shown. */
    val placer: FloatingPlacer? get() = made?.takeIf { shown }

    /** Something other than the letters' keys is open in the ordinary keyboard. */
    private fun panelUp() = windowManager.currentWindow !== keyboardWindow || keyboardWindow.numberShown

    fun open() {
        if (fieldKeepsKeys(service.startedField)) {
            inputView.say(context.getString(R.string.voice_board_not_here))
            return
        }
        if (!VoiceFeature.packReady(context, open = true)) return
        // no candidates on it: what is typed goes in first
        val address = service.inAddressField
        service.postFcitxJob { with(service) { commitAndReset(address) } }
        prefs.voiceBoardOn.setValue(true)
        aside = false
        if (panelUp()) windowManager.attachWindow(KeyboardWindow)
        update()
    }

    private fun fieldKeepsKeys(info: EditorInfo?): Boolean = service.inPasswordField || isNumber(info)

    private fun isNumber(info: EditorInfo?): Boolean = when ((info?.inputType ?: 0) and InputType.TYPE_MASK_CLASS) {
        InputType.TYPE_CLASS_NUMBER, InputType.TYPE_CLASS_PHONE, InputType.TYPE_CLASS_DATETIME -> true
        else -> false
    }

    /** Whether [info] has it, asked before the field has started too. */
    fun showsIn(info: EditorInfo?, password: Boolean = info != null && CapabilityFlags.isPassword(info)): Boolean = RustVoiceBoard.shown(
        on = prefs.voiceBoardOn.getValue(),
        aside = aside,
        voicePack = PackStore.ready(PackKind.VOICE),
        textPack = PackStore.ready(PackKind.TEXT),
        onScreen = true,
        password = password,
        number = isNumber(info),
    )

    private fun update(info: EditorInfo? = service.startedField) {
        val show = showsIn(info, service.inPasswordField)
        if (show) {
            if (made == null) setUp()
            board.follow(info)
        }
        if (show == shown) return
        // no edge of the board's for a pet to stand on
        if (show) inputView.abovePet?.view?.isInvisible = true
        shown = show
        inputView.dismissPopups()
        inputView.unsay()
        // kept laid out: it comes back as it was
        inputView.keyboardView.visibility = if (show) View.INVISIBLE else View.VISIBLE
        board.isVisible = show
        service.voiceBoardChanged()
        askCursor()
        // told nothing more once the board had its place
        if (!show) inputView.abovePet?.run {
            view.isInvisible = false
            asksCursorAgain()
        }
    }

    // at its first showing: most never open it
    private fun setUp() {
        val width = context.dp(RustVoiceBoard.widthDp(context.resources.configuration.screenWidthDp))
        board.act = ::act
        talk = VoiceBoardTalk(inputView, board, { listener().onKeyAction(it, SOURCE) }, ::run)
        board.isVisible = false
        inputView.addView(board, inputView.indexOfChild(inputView.keyboardView) + 1, LayoutParams(width, context.dp(RustVoiceBoard.HEIGHT_DP)).apply {
            topToTop = LayoutParams.PARENT_ID
            leftToLeft = LayoutParams.PARENT_ID
        })
        made = FloatingPlacer(
            inputView, board,
            object : FloatingPlacer.Places {
                override fun spot() = FloatingStore.voiceSpot(landscape) ?: Spot(MIDDLE, 1f)
                override fun keep(spot: Spot) = FloatingStore.keepVoiceSpot(landscape, spot)
            },
            docks = false,
        ).also {
            it.bottomInset = bottomInset
            it.topInset = topInset
        }
        above?.let(::raise)
        board.addOnLayoutChangeListener { _, _, _, _, _, _, _, _, _ -> place() }
    }

    private var above: View? = null

    fun keepAbove(layer: View) {
        above = layer
        if (made != null) raise(layer)
    }

    private fun raise(layer: View) {
        if (layer.translationZ <= board.elevation) FloatingCorners.keepAbove(layer, board)
    }

    private var bottomInset = 0
    private var topInset = 0

    fun insets(bottom: Int, top: Int) {
        bottomInset = bottom
        topInset = top
        val placer = made ?: return
        placer.bottomInset = bottom
        placer.topInset = top
        place()
    }

    private var caret: Pair<Float, Float>? = null

    // moved once as the cursor is told, never after under the finger
    private var caretWaited = false

    private fun askCursor() {
        caret = null
        caretWaited = shown && FloatingStore.voiceSpot(landscape) == null
        if (caretWaited) service.petFollowsCursor(true)
    }

    /** Never dragged, it keeps off the text's cursor. */
    val asksCursor: Boolean get() = shown && caretWaited

    /** In the window. */
    fun cursorAt(top: Float, bottom: Float) {
        caretWaited = false
        if (inputView.abovePet == null) service.petFollowsCursor(false)
        val room = made ?: return
        caret = top - room.topInset to bottom - room.topInset
        place()
    }

    private fun place() {
        val placer = made ?: return
        if (placer.dragging || board.width == 0) return
        val kept = FloatingStore.voiceSpot(landscape)
        placer.placeAt(
            kept ?: RustVoiceBoard.firstSpot(
                board.width.toFloat(), board.height.toFloat(), inputView.width.toFloat(), placer.room,
                context.resources.displayMetrics.density, caret,
            ).let { (x, y) -> Spot(x, y) },
        )
    }

    private fun drag(dx: Float, dy: Float) {
        if (talk.held) return
        made?.drag(dx, dy, handleBottom = false)
    }

    private fun dropped(lifted: Boolean) {
        made?.drop(lifted)
    }

    // a screen reader's; both 0: back where it first was
    private fun step(dx: Int, dy: Int) {
        val placer = made ?: return
        val at = Rect().also(placer::region)
        val room = placer.room
        val now = FloatingStore.voiceSpot(landscape) ?: Spot(
            share(at.left.toFloat(), inputView.width - at.width().toFloat()),
            share(at.top - placer.topInset.toFloat(), room - at.height()),
        )
        FloatingStore.keepVoiceSpot(landscape, if (dx == 0 && dy == 0) null else RustVoiceBoard.stepped(now.x, now.y, dx, dy).let { (x, y) -> Spot(x, y) })
        place()
    }

    private fun share(at: Float, room: Float) = if (room > 0) (at / room).coerceIn(0f, 1f) else 0f

    private var startedIn: EditorInfo? = null

    /** With the field's own, once the ordinary keyboard has it. */
    fun inputStarted(info: EditorInfo) {
        if (!panelUp()) aside = false
        away = false
        if (startedIn !== info && !service.sameField(startedIn, info) && made != null) talk.fieldLeft()
        startedIn = info
        update(info)
        if (shown) askCursor()
    }

    /** [text] was put in the field, a talk's or another's. */
    fun wentIn(text: String, voice: Boolean) {
        if (made == null) return
        talk.wentIn(text, voice)
        if (away) talk.fieldLeft()
    }

    private var away = false

    fun inputFinished() {
        aside = false
        away = true
        if (made != null) talk.fieldLeft()
    }

    /** A window of the ordinary keyboard, or 123, came or went. */
    fun panelChanged() {
        val up = panelUp()
        if (shown && up) aside = true
        if (!aside) return
        if (up) panelSeen = true else if (panelSeen) aside = false
        update()
    }

    /** What was typed by hand while no panel came for a command run from here (快捷输入). */
    fun typedAside() {
        if (!aside || panelSeen || panelUp()) return
        aside = false
        update()
    }

    private fun press(key: Int) = when (key) {
        VoiceBoardView.HIDE -> if (talk.held) Unit else service.requestHideSelf(0)
        else -> talk.key(key)
    }

    // in its turn after a talk
    private fun run(key: Int) {
        when (key) {
            VoiceBoardView.SPACE -> board.space()
            VoiceBoardView.BACKSPACE -> board.deleted()
            VoiceBoardView.ENTER -> board.entered()
            VoiceBoardView.KEYBOARD -> {
                prefs.voiceBoardOn.setValue(false)
                update()
            }
            else -> slot(RustVoiceBoard.slots(prefs.voiceBoardSlots.getValue())[key])
        }
    }

    private fun act(action: KeyAction) = listener().onKeyAction(action, SOURCE)

    private fun slot(slot: RustVoiceBoard.Slot) {
        when (slot.kind) {
            RustVoiceBoard.Slot.Kind.TEXT -> if (!talk.overMark(slot.text)) act(KeyAction.ShortcutAction(KeyShortcut.Text(slot.text)))
            RustVoiceBoard.Slot.Kind.VARIABLES -> act(KeyAction.ShortcutAction(KeyShortcut.Text(slot.text, variables = true)))
            RustVoiceBoard.Slot.Kind.COMMAND -> {
                val command = KeyCommand.ofKey(slot.text) ?: return
                if (RustVoiceBoard.standsAside(slot.text)) {
                    panelSeen = false
                    aside = true
                    update()
                }
                act(KeyAction.ShortcutAction(KeyShortcut.Command(command)))
            }
        }
    }

    private companion object {
        const val MIDDLE = 0.5f
        val SOURCE = KeyActionListener.Source.Keyboard
    }
}
