/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.PorterDuff
import android.graphics.PorterDuffColorFilter
import android.graphics.Rect
import android.graphics.drawable.GradientDrawable
import android.text.InputType
import android.text.TextUtils
import android.util.TypedValue
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import android.view.accessibility.AccessibilityNodeInfo
import android.view.inputmethod.EditorInfo
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import androidx.core.view.ViewCompat
import androidx.core.view.isVisible
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.core.FcitxKeyMapping
import org.fcitx.fcitx5.android.core.KeyStates
import org.fcitx.fcitx5.android.core.KeySym
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.engine.rs.RustMotion
import org.fcitx.fcitx5.android.engine.rs.RustVoiceBoard
import org.fcitx.fcitx5.android.engine.rs.RustVoiceBoard.State
import org.fcitx.fcitx5.android.input.broadcast.ReturnKeyDrawableComponent
import org.fcitx.fcitx5.android.input.floating.FloatingCorners
import org.fcitx.fcitx5.android.input.keyboard.CustomGestureView
import org.fcitx.fcitx5.android.input.keyboard.KeyAction
import org.fcitx.fcitx5.android.input.keyboard.KeyGesture.GestureType
import org.fcitx.fcitx5.android.input.keyboard.KeyShortcutLooks
import org.fcitx.fcitx5.android.input.keyboard.SpaceCursor
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneIcons
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneKeyCell
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneWindow
import org.fcitx.fcitx5.android.input.scene.SceneMarks
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.scene.layout.Face
import org.fcitx.fcitx5.android.scene.layout.KeyAttrs
import org.fcitx.fcitx5.android.scene.layout.Text
import org.fcitx.fcitx5.android.utils.motionSettings
import splitties.dimensions.dp
import kotlin.math.absoluteValue
import kotlin.math.hypot

/** 悬浮语音键盘's two rows, each key a scene of its own so a theme's keys look as on its keyboard. Decides nothing. */
@SuppressLint("ViewConstructor", "ClickableViewAccessibility")
class VoiceBoardView(
    context: Context,
    private val theme: Theme,
    private val press: (Int) -> Unit,
    private val drag: (dx: Float, dy: Float) -> Unit,
    private val drop: (lifted: Boolean) -> Unit,
    /** A screen reader's, -1, 0 or 1 each way; both 0, back to the first place. */
    private val step: (dx: Int, dy: Int) -> Unit,
) : LinearLayout(context) {

    interface Talk {
        fun down()
        fun moved(dyDp: Float)
        fun up()

        /** By the system. */
        fun taken()

        /** A screen reader's double tap. */
        fun tapped()
    }

    /** 按住说话's words, its second line, and whether it is heard. */
    data class Said(val line: String, val hint: String? = null, val waves: Boolean = false)

    lateinit var talk: Talk

    private val prefs = AppPrefs.getInstance()
    private val scenes = SceneWindow.scenes(context, theme, floating = true)

    private fun cell(id: Int, attrs: KeyAttrs, name: Int = 0) = SceneKeyCell(context, theme, ownSize = true).apply {
        this.attrs = attrs
        if (name != 0) contentDescription = context.getString(name)
        setOnClickListener { press(id) }
    }

    private fun icon(name: String) = KeyAttrs(icon = Text.Literal(name), kind = "letter", face = Face.None)

    private val slots = List(SLOTS) { cell(it, KeyAttrs()) }
    private val keyboard = cell(KEYBOARD, icon("choose-keyboard"), R.string.voice_board_back)
    private val hide = cell(HIDE, icon("hide-keyboard"), R.string.hide_keyboard)
    private val space = cell(SPACE, KeyAttrs(label = Text.Literal(context.getString(R.string.a11y_key_space)), kind = "space", textSize = WORD_SP), R.string.a11y_key_space)
    private val backspace = cell(BACKSPACE, KeyAttrs(icon = Text.Literal("backspace"), kind = "function"), R.string.a11y_key_backspace)
    private val enter = cell(ENTER, KeyAttrs(kind = "enter"))

    private val bar = Bar()
    private val talkKey = TalkKey()

    init {
        orientation = VERTICAL
        clipToPadding = false
        val pad = dp(PAD_DP)
        setPadding(pad, pad, pad, pad)
        val look = ThemeManager.shownLook(theme)
        setBackgroundColor(look.palette.keyboardColor)
        val frame = SceneWindow.frame(theme, scenes)
        val radius = { SceneWindow.px(context, frame.radiusDp) }
        FloatingCorners.frame(this, radius, SceneWindow.px(context, frame.elevationDp), frame.shadowColor?.value)
        frame.border?.let { FloatingCorners.border(this, SceneWindow.px(context, it.widthDp), it.color.value, radius) }
        // the keys between fingers: a talk held goes on whatever another presses
        isMotionEventSplittingEnabled = true
        addView(
            row(slots.take(BEFORE_BAR).map { it to CELL } + (bar to BAR) + slots.drop(BEFORE_BAR).map { it to CELL } + listOf(keyboard to CELL, hide to CELL)),
            LayoutParams(LayoutParams.MATCH_PARENT, 0, TOP_SHARE),
        )
        addView(row(listOf(talkKey to TALK, space to SPACE_SHARE, backspace to KEY, enter to KEY)), LayoutParams(LayoutParams.MATCH_PARENT, 0, KEYS_SHARE))
        wireSpace()
        wireBackspace()
        // between the keys nothing goes to what is under them
        isClickable = true
        importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_NO
    }

    private fun row(cells: List<Pair<View, Float>>) = LinearLayout(context).apply {
        isMotionEventSplittingEnabled = true
        for ((v, share) in cells) addView(v, LayoutParams(0, LayoutParams.MATCH_PARENT, share))
    }

    private var multiLine = false

    /** The field's ⏎, and the slots as they are set now. */
    fun follow(info: EditorInfo?) {
        multiLine = (info?.inputType ?: 0) and InputType.TYPE_TEXT_FLAG_MULTI_LINE != 0
        if (info != null) {
            val look = ReturnKeyDrawableComponent.appearanceFromEditorInfo(info, prefs.keyboard.enterSends.getValue())
            enter.attrs = KeyAttrs(icon = Text.Literal(SceneIcons.returnName(look.icon)), kind = "enter")
            enter.contentDescription = look.label(context)
        }
        RustVoiceBoard.slots(prefs.internal.voiceBoardSlots.getValue()).zip(slots).forEach { (slot, cell) -> show(slot, cell) }
    }

    private fun show(slot: RustVoiceBoard.Slot, cell: SceneKeyCell) {
        if (slot.kind == RustVoiceBoard.Slot.Kind.COMMAND) {
            val command = KeyCommand.ofKey(slot.text)
            cell.attrs = if (command == null) word("?") else icon(SceneMarks.icon(command))
            cell.contentDescription = context.getString(command?.let { KeyShortcutLooks.of(it).label } ?: R.string.voice_board_unknown)
        } else {
            cell.attrs = word(slot.text)
            cell.contentDescription = slot.text
        }
    }

    private fun word(text: String): KeyAttrs {
        val length = text.codePointCount(0, text.length)
        val shown = if (length > WORD_MAX) text.substring(0, text.offsetByCodePoints(0, WORD_MAX - 1)) + "…" else text
        return KeyAttrs(label = Text.Literal(shown), kind = "letter", face = Face.None, textSize = if (length == 1) MARK_SP else if (length == 2) WORD_SP else LONG_SP)
    }

    fun show(said: Said, state: State) = talkKey.show(said, state)

    fun level(level: Float) = talkKey.wave.level(level)

    // while a talk goes on, a slide or a hold is the first press of it: ends the talk, and the next is itself
    private var idle = true

    private fun wireSpace() = space.run {
        swipeEnabled = prefs.keyboard.spaceSwipeMoveCursor.getValue()
        slides()
        onGestureListener = CustomGestureView.OnGestureListener { _, e ->
            if (e.type != GestureType.Move || !idle) return@OnGestureListener false
            val count = e.countX
            repeat(count.absoluteValue) { key(if (count > 0) FcitxKeyMapping.FcitxKey_Right else FcitxKeyMapping.FcitxKey_Left) }
            val lines = lines(e.countCrossY)
            lines.forEach { key(if (it == SpaceCursor.Line.Up) FcitxKeyMapping.FcitxKey_Up else FcitxKeyMapping.FcitxKey_Down) }
            count != 0 || lines.isNotEmpty()
        }
    }

    private fun lines(steps: Int) = SpaceCursor.vertical(steps, multiLine, composing = false)

    private fun CustomGestureView.slides() {
        swipeRepeatEnabled = true
        swipeThresholdX = dp(STEP_DP).toFloat()
        swipeThresholdY = dp(NEVER_DP).toFloat()
        keyGesture.crossStepY = dp(LINE_DP).toFloat()
    }

    /** Set by the board: what a slide or a hold types. */
    var act: (KeyAction) -> Unit = {}

    private fun key(sym: Int) = act(KeyAction.SymAction(KeySym(sym), KeyStates.Virtual))

    private fun wireBackspace() = backspace.run {
        swipeEnabled = true
        slides()
        repeatEnabled = true
        keyGesture.holdBegan = { h -> act(KeyAction.BackspaceDownAction(h)) }
        var deletes = true
        var pressed = false
        onRepeatListener = {
            if (deletes && idle) deleted()
            else if (!pressed) {
                pressed = true
                press(BACKSPACE)
            }
        }
        onGestureListener = CustomGestureView.OnGestureListener { _, e ->
            if (e.type == GestureType.Down) {
                // pressed in a talk, one press however long it is held: done after it, repeats would delete what stood before
                deletes = idle
                pressed = false
            }
            if (!idle) return@OnGestureListener false
            when (e.type) {
                GestureType.Down -> act(KeyAction.BeginSelectionSwipeAction)
                GestureType.Move -> if (e.countX != 0 || e.countCrossY != 0) {
                    act(KeyAction.MoveSelectionAction(e.countX, lines = lines(e.countCrossY)))
                    return@OnGestureListener true
                }
                GestureType.Up -> if (!e.cancelled) act(KeyAction.DeleteSelectionAction(e.totalX))
            }
            false
        }
    }

    fun space() = key(FcitxKeyMapping.FcitxKey_space)

    fun deleted() = act(KeyAction.SymAction(KeySym(FcitxKeyMapping.FcitxKey_BackSpace), KeyStates.Virtual, hold = backspace.keyGesture.hold))

    fun entered() = key(FcitxKeyMapping.FcitxKey_Return)

    /** The bar drags the board; a screen reader moves it by its actions. */
    private inner class Bar : View(context) {
        private val slop = ViewConfiguration.get(context).scaledTouchSlop.toFloat()
        private var downX = 0f
        private var downY = 0f
        private var lastX = 0f
        private var lastY = 0f
        private var dragging = false
        private val look = SceneWindow.handle(theme, scenes, top = false)
        private val grip = GradientDrawable().apply {
            setColor(look.color.value)
            cornerRadius = SceneWindow.px(context, look.heightDp) / 2
        }

        init {
            contentDescription = context.getString(R.string.voice_board_move)
            fun action(name: Int, dx: Int, dy: Int) = ViewCompat.addAccessibilityAction(this, context.getString(name)) { _, _ ->
                step(dx, dy)
                true
            }
            action(R.string.voice_board_move_up, 0, -1)
            action(R.string.voice_board_move_down, 0, 1)
            action(R.string.voice_board_move_left, -1, 0)
            action(R.string.voice_board_move_right, 1, 0)
            action(R.string.voice_board_move_first, 0, 0)
            importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_YES
        }

        override fun onDraw(canvas: android.graphics.Canvas) {
            val w = SceneWindow.px(context, look.widthDp).toInt()
            val h = SceneWindow.px(context, look.heightDp).toInt()
            grip.bounds = Rect((width - w) / 2, (height - h) / 2, (width + w) / 2, (height + h) / 2)
            grip.draw(canvas)
        }

        override fun onTouchEvent(e: MotionEvent): Boolean {
            when (e.actionMasked) {
                MotionEvent.ACTION_DOWN -> {
                    downX = e.rawX
                    downY = e.rawY
                    lastX = downX
                    lastY = downY
                    dragging = false
                }
                MotionEvent.ACTION_MOVE -> {
                    if (!dragging && hypot(e.rawX - downX, e.rawY - downY) < slop) return true
                    dragging = true
                    drag(e.rawX - lastX, e.rawY - lastY)
                    lastX = e.rawX
                    lastY = e.rawY
                }
                MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> if (dragging) {
                    dragging = false
                    drop(e.actionMasked == MotionEvent.ACTION_UP)
                }
            }
            return true
        }
    }

    /** Its words over a key of the theme's, accented while it is heard. */
    private inner class TalkKey : FrameLayout(context) {
        private val face = SceneKeyCell(context, theme, ownSize = true).apply {
            attrs = KeyAttrs(kind = "letter")
            isClickable = false
            importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_NO
        }
        private val red = View(context).apply { isVisible = false }
        private val mic = ImageView(context).apply { setImageResource(R.drawable.ic_baseline_keyboard_voice_24) }
        val wave = VoiceWaveView(context).apply { still = !RustMotion.animates(motionSettings()) }
        private val line = words(LINE_SP)
        private val hint = words(HINT_SP)
        private var downY = 0f
        private var finger = false

        private fun words(sp: Float) = TextView(context).apply {
            setTextSize(TypedValue.COMPLEX_UNIT_DIP, sp)
            includeFontPadding = false
            maxLines = 1
            // its end is what was just said
            ellipsize = TextUtils.TruncateAt.START
        }

        init {
            addView(face, LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT))
            addView(red, LayoutParams(0, 0))
            val row = LinearLayout(context).apply {
                gravity = Gravity.CENTER
                val icon = dp(ICON_DP)
                addView(mic, LinearLayout.LayoutParams(icon, icon))
                addView(wave, LinearLayout.LayoutParams(icon, icon))
                addView(
                    LinearLayout(context).apply {
                        orientation = VERTICAL
                        // as wide as its parent, the default, a new text would keep the last one's width
                        for (words in listOf(line, hint)) addView(words, LinearLayout.LayoutParams(LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT))
                    },
                    LinearLayout.LayoutParams(LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT).apply { marginStart = dp(GAP_DP) },
                )
                importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS
            }
            addView(row, LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT).apply { setMargins(dp(GAP_DP), 0, dp(GAP_DP), 0) })
            // reached by a screen reader's double tap alone: a finger's touch is taken below
            setOnClickListener { talk.tapped() }
            accessibilityDelegate = object : AccessibilityDelegate() {
                override fun onInitializeAccessibilityNodeInfo(host: View, info: AccessibilityNodeInfo) {
                    super.onInitializeAccessibilityNodeInfo(host, info)
                    info.className = android.widget.Button::class.java.name
                }
            }
            show(Said(context.getString(R.string.voice_board_talk)), State.IDLE)
        }

        override fun onInterceptTouchEvent(ev: MotionEvent) = true

        override fun onTouchEvent(e: MotionEvent): Boolean {
            when (e.actionMasked) {
                MotionEvent.ACTION_DOWN -> {
                    finger = true
                    downY = e.rawY
                    face.isPressed = true
                    talk.down()
                }
                MotionEvent.ACTION_MOVE -> if (finger) talk.moved((e.rawY - downY) / resources.displayMetrics.density)
                MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> if (finger) {
                    finger = false
                    face.isPressed = false
                    if (e.actionMasked == MotionEvent.ACTION_UP) talk.up() else talk.taken()
                }
            }
            return true
        }

        override fun onLayout(changed: Boolean, left: Int, top: Int, right: Int, bottom: Int) {
            super.onLayout(changed, left, top, right, bottom)
            val k = face.keyNode?.shape?.bounds ?: return
            red.layout(k.left.toInt(), k.top.toInt(), k.right.toInt(), k.bottom.toInt())
        }

        fun show(said: Said, state: State) {
            idle = state == State.IDLE
            val cancel = state == State.CANCEL
            val on = state != State.IDLE
            face.attrs = KeyAttrs(kind = if (on) "enter" else "letter")
            alpha = if (state == State.ENDING) ENDING_ALPHA else 1f
            red.isVisible = cancel
            if (cancel && red.background == null) red.background = GradientDrawable().apply {
                setColor(VoiceStyle.CANCEL_RED)
                cornerRadius = SceneWindow.px(context, ThemeManager.shownLook(theme).keys.radiusDp.toDouble())
            }
            val color = if (cancel) CANCEL_TEXT else if (on) theme.accentKeyTextColor else theme.keyTextColor
            mic.colorFilter = PorterDuffColorFilter(color, PorterDuff.Mode.SRC_IN)
            mic.isVisible = !said.waves && !cancel
            wave.color = color
            wave.isVisible = said.waves
            wave.active = said.waves
            line.text = said.line
            line.setTextColor(color)
            hint.text = said.hint
            hint.setTextColor(color)
            hint.isVisible = said.hint != null
            line.setTextSize(TypedValue.COMPLEX_UNIT_DIP, if (said.hint != null) TWO_LINES_SP else LINE_SP)
            contentDescription = when (state) {
                State.IDLE -> context.getString(R.string.voice_board_talk_said)
                State.TAPPED -> context.getString(R.string.voice_board_listening_said)
                else -> said.line
            }
        }
    }

    companion object {
        /** After the slots' 0 to 3. */
        const val SPACE = 4
        const val BACKSPACE = 5
        const val ENTER = 6
        const val KEYBOARD = 7
        const val HIDE = 8

        private const val SLOTS = 4
        private const val BEFORE_BAR = 3
        private const val PAD_DP = 6
        private const val TOP_SHARE = 42f
        private const val KEYS_SHARE = 50f
        private const val CELL = 43f
        private const val BAR = 58f
        private const val TALK = 252f
        private const val SPACE_SHARE = 104f
        private const val KEY = 94f
        private const val MARK_SP = 22.0
        private const val WORD_SP = 15.0
        private const val LONG_SP = 11.0
        private const val WORD_MAX = 4
        private const val LINE_SP = 16f
        private const val TWO_LINES_SP = 14f
        private const val HINT_SP = 11f
        private const val ICON_DP = 22
        private const val GAP_DP = 6
        private const val STEP_DP = 10
        private const val LINE_DP = 28
        private const val NEVER_DP = 800
        private const val ENDING_ALPHA = 0.7f
        private const val CANCEL_TEXT = 0xFFFFFFFF.toInt()
    }
}
