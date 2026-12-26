/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import android.view.View
import androidx.annotation.Keep
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.prefs.ManagedPreference
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.engine.rs.RustKeySwipes
import org.fcitx.fcitx5.android.input.keyboard.canvas.KeyboardCanvasView
import org.fcitx.fcitx5.android.input.keys.LiveText
import org.fcitx.fcitx5.android.input.popup.PopupAction
import org.fcitx.fcitx5.android.input.scene.KeyRef
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.input.shortcut.KeyShortcut
import org.fcitx.fcitx5.android.input.shortcut.SwipeWay

/** Apart from [BaseKeyboard], which makes the keys and has the rest of their touch; the decisions are [RustKeySwipes]'. */
internal class KeySwipes(
    private val board: View,
    threshold: Float,
    disabledThreshold: Float,
    /** A character there as far as one it deletes. */
    selectThreshold: Float,
    lineStep: Float,
    private val keyboard: Keyboard,
    private val typing: KeyboardTyping? = null,
) {
    interface Keyboard {
        val inPasswordField: Boolean

        /** Its swipe runs it all the same. */
        val charShortcutMarks: Boolean

        fun swipeText(def: KeyDef): BaseKeyboard.SwipeChoice
        fun onAction(action: KeyAction, source: KeyActionListener.Source = KeyActionListener.Source.Keyboard)
        fun onPopupAction(action: PopupAction)
        fun onPopupChangeFocus(key: KeyRef, x: Float, y: Float): Boolean
        fun onPopupTrigger(key: KeyRef, cancelled: Boolean): Boolean

        fun lines(steps: Int): List<SpaceCursor.Line>


        fun marksChanged()
    }

    private val prefs = AppPrefs.getInstance()

    private val touch = RustKeySwipes<BaseKeyboard.SwipeChoice>(threshold, disabledThreshold, selectThreshold, lineStep, KeyClock::calendar, prefs.internal.keySwipes::getValue, object : KeySwipeTouch.Port {
        override val inPasswordField get() = keyboard.inPasswordField
        override val slots get() = SwipeSlotsCache.current
        override val ways get() = swipeWays()
        override fun lines(steps: Int) = keyboard.lines(steps)
        override fun swipeSelect(steps: Int, lines: List<SpaceCursor.Line>) = keyboard.onAction(KeyAction.SwipeSelectAction(steps, lines))
        override fun beginSwipeSelect() = keyboard.onAction(KeyAction.BeginSwipeSelectAction)
        override fun endSwipeSelect() = keyboard.onAction(KeyAction.EndSwipeSelectAction)
        override fun runShortcut(shortcut: KeyShortcut) = keyboard.onAction(KeyAction.ShortcutAction(shortcut))
        override fun commandLabel(command: KeyCommand) = board.context.getString(KeyShortcutLooks.of(command).label)
        override fun previewUpdate(key: KeyRef, content: String, words: Boolean, shown: Boolean, live: LiveText?) =
            keyboard.onPopupAction(PopupAction.PreviewUpdateAction(key, content, words, shown || live != null, live))
        override fun dismiss(key: KeyRef) = keyboard.onPopupAction(PopupAction.DismissAction(key))
        override fun popupChangeFocus(key: KeyRef, x: Float, y: Float) = keyboard.onPopupChangeFocus(key, x, y)
        override fun popupTrigger(key: KeyRef, cancelled: Boolean) = keyboard.onPopupTrigger(key, cancelled)
    }, { typing?.guarded(it) == true })

    @Keep
    private val slotsListener = ManagedPreference.OnChangeListener<String> { _, _ -> showMarks() }
    @Keep
    private val waysListener = ManagedPreference.OnChangeListener<Boolean> { _, _ -> showMarks() }
    @Keep
    private val markPositionListener = ManagedPreference.OnChangeListener<KeyMarkPosition> { _, _ -> showMarks() }
    // 滑行输入 takes left and right away
    @Keep
    private val drawingListener = ManagedPreference.OnChangeListener<KeyDrawing> { _, _ -> showMarks() }

    init {
        // the keys of no name have marks too (their built-in swipe), placed by the same settings
        with(prefs.keyboard) {
            listOf(swipeUpPosition, swipeDownPosition, swipeLeftPosition, swipeRightPosition).forEach { it.registerOnChangeListener(markPositionListener) }
            listOf(swipeUp, swipeDown, swipeLeft, swipeRight).forEach { it.registerOnChangeListener(waysListener) }
            keyDrawing.registerOnChangeListener(drawingListener)
        }
        prefs.internal.keySwipes.registerOnChangeListener(slotsListener)
    }

    private inner class Target(private val handle: KeyHandle, private val def: KeyDef) : KeySwipeTouch.Target<BaseKeyboard.SwipeChoice> {
        override val ref get() = handle.ref
        override val key get() = def.swipeKey
        override val placed get() = handle.bounds != null
        override fun first() = keyboard.swipeText(def)
        override fun buzz() = handle.platform.buzz(longPress = false)
        override fun click() {
            handle.click()
        }

        override fun showBubble(content: String) {
            handle.previewBounds?.let { keyboard.onPopupAction(PopupAction.PreviewAction(handle.ref, content, it)) }
        }

        override fun showEditMenu(password: Boolean, down: Boolean): Boolean {
            val bounds = handle.bounds ?: return false
            return PopupAction.ShowEditMenuAction(handle.ref, bounds, password, down).also(keyboard::onPopupAction).outShown
        }

        override fun showInputMethodMenu(down: Boolean): Boolean {
            val bounds = handle.bounds ?: return false
            return PopupAction.ShowInputMethodMenuAction(handle.ref, bounds, down).also(keyboard::onPopupAction).outShown
        }

        override fun typeFirst(first: BaseKeyboard.SwipeChoice) {
            when (first) {
                is BaseKeyboard.SwipeChoice.Output -> keyboard.onAction(first.output, KeyActionListener.Source.Popup)
                else -> builtIn(def)?.let { first.typed(it) }?.let { (action, source) -> keyboard.onAction(action, source) }
            }
        }
    }

    private fun builtIn(def: KeyDef) = def.behaviors.firstNotNullOfOrNull { (it as? KeyDef.Behavior.Swipe)?.action }

    fun began(ref: KeyRef) = touch.began(ref)

    /** Some key's swipe holds its touch (滑选, a menu it opened) till the lift: no glide takes it. */
    val holds: Boolean get() = touch.holds

    /** Its bubble while a finger is on it. */
    fun bubble(key: KeyHandle, def: KeyDef, event: KeyGesture.Event, popup: KeyDef.Popup.AltPreview, content: String, longPopup: LongPopup) =
        touch.bubble(Target(key, def), event, popup.alternative, content, longPopup)

    fun bubbleLifted(key: KeyHandle, event: KeyGesture.Event) = touch.bubbleLifted(key.ref, event)

    /** Of [def]'s key: the ways a stroke drawn on it gives way to. */
    fun ownWays(def: KeyDef?): KeySwipe.Ways = touch.ownWays(def?.swipeKey)

    /** A screen reader's actions on [def]'s key: each swipe that runs something now, as 右滑：粘贴. */
    fun actions(def: KeyDef): List<KeyboardCanvasView.Action> = touch.actions(def.swipeKey).map { action ->
        val ctx = board.context
        val way = ctx.getString(
            when (action.way) {
                SwipeWay.Up -> R.string.swipe_up
                SwipeWay.Down -> R.string.swipe_down
                SwipeWay.Left -> R.string.swipe_left
                SwipeWay.Right -> R.string.swipe_right
            },
        )
        val what = action.label ?: when (val s = action.shortcut) {
            is KeyShortcut.Text -> s.text
            is KeyShortcut.Command -> ctx.getString(KeyShortcutLooks.of(s.command).label)
            is KeyShortcut.Press -> ctx.getString(R.string.shortcut_press_said, "${s.c}")
            KeyShortcut.None -> ""
        }
        KeyboardCanvasView.Action(action.way.ordinal, ctx.getString(R.string.a11y_swipe_action, way, what)) { touch.run(action) }
    }

    /** [def]'s key's swipe down is a command or text (只从没有下滑命令的键起笔). */
    fun hasDownCommand(def: KeyDef?): Boolean = touch.hasDownCommand(def?.swipeKey)

    /** None after its long press showed a popup ([longPopup]). */
    fun attach(key: KeyHandle, def: KeyDef, longPopup: LongPopup) {
        if (!touch.attach(key.keyGesture, def.swipeKey)) return
        val held = touch.Held()
        // the key calls its listener with itself: one target, not one per move
        val target = Target(key, def)
        val old = key.gestureListener
        key.gestureListener = { v, event ->
            touch.touched(target, event, held, longPopup) || old?.invoke(v, event) ?: false
        }
        key.cancelListener = { touch.letGo(target, held) }
    }

    fun showMarks() = keyboard.marksChanged()
}
