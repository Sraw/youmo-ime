/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.graphics.Rect
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.util.Log
import android.view.MotionEvent
import android.view.ViewConfiguration
import android.view.ViewGroup
import android.view.accessibility.AccessibilityManager
import androidx.annotation.VisibleForTesting
import org.fcitx.fcitx5.android.BuildConfig
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.engine.glide.GlideLayout
import org.fcitx.fcitx5.android.engine.rs.RustBoardTouch
import org.fcitx.fcitx5.android.engine.rs.RustTwoFinger
import org.fcitx.fcitx5.android.input.keyboard.GlideInputTouch.Out
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.input.shortcut.KeyShortcut
import splitties.dimensions.dp

/**
 * [keyboard]'s side of [GlideInputTouch]: its touch events, its keys' places, the trail drawn.
 *
 * In debug builds each touch down on a letter is logged as `YoumoStrokeTap`, for the stroke threshold.
 */
class GlideInput(
    private val keyboard: ViewGroup,
    theme: Theme,
    // an input method that reads one, the setting on, a field where words are typed
    private val enabled: () -> Boolean,
    // where the scene draws it: the nine keys' several on one
    private val letters: () -> List<Pair<Char, KeyPlace>>,
    private val longPressMillis: () -> Long,
    // in key heights
    down: Float = GlideGesture.DOWN,
    private val strokes: () -> Boolean = { false },
    // a stroke or tone drawn, a two-finger swipe's command
    private val act: (KeyAction) -> Unit = {},
    // 笔画筛选灵敏度
    private val strokeLift: () -> StrokeLift = { AppPrefs.getInstance().keyboard.strokeLift.getValue() },
    // the key at a down never starts a stroke (只从没有下滑命令的键起笔)
    private val keyOnly: (x: Float, y: Float) -> Boolean = { _, _ -> false },
    // in the keyboard's pixels: a stroke lifted too short to be one
    private val tapKey: (x: Float, y: Float) -> Unit = { _, _ -> },
    // besides the letters (九键's 1), by their cells: the gap between one and a letter goes as between two letters
    private val strokeKeys: () -> List<KeyPlace> = { emptyList() },
    // the user's own swipe ways of the key at a stroke's down which a stroke along gives way to
    private val ownWays: (x: Float, y: Float) -> KeySwipe.Ways = { _, _ -> KeySwipe.Ways.None },
    // a key's own swipe holds its touch now (滑选, a menu it opened)
    private val keyHolds: () -> Boolean = { false },
    private val ink: KeyInk? = null,
    private val writes: () -> Boolean = { false },
    // the letters' hit areas and Shift's
    private val writingArea: (x: Float, y: Float) -> Boolean = { _, _ -> false },
    // 筛选方式 is tones: the line drawn in another colour, so the kind shows as it is drawn
    private val tones: () -> Boolean = { false },
    private val glided: (path: FloatArray, layout: GlideLayout) -> Unit,
) {
    private val trail = Path()

    private val twoFingerGestures = AppPrefs.getInstance().internal.twoFingerGestures
    private val a11y = keyboard.context.getSystemService(AccessibilityManager::class.java)

    // asked at every second finger down: read into commands only when the setting changed
    private var gesturesOf: Pair<String, List<String?>>? = null

    // TalkBack takes two fingers itself
    private fun gestures(): List<String?> {
        if (a11y?.isTouchExplorationEnabled == true) return emptyList()
        val stored = twoFingerGestures.getValue()
        val read = gesturesOf?.takeIf { it.first == stored } ?: (stored to RustTwoFinger.commands(stored)).also { gesturesOf = it }
        return read.second
    }

    private val rect = Rect()

    private val touch = RustBoardTouch(
        down,
        strokeStart = keyboard.dp(STROKE_START_DP),
        // debug builds alone; its gap= is from the last lift on this keyboard, a switch starts it anew
        trace = if (BuildConfig.DEBUG) {
            StrokeTapTrace(keyboard.resources.displayMetrics.density, ViewConfiguration.get(keyboard.context).scaledTouchSlop.toFloat())
        } else {
            null
        },
        traced = keyboard.javaClass.simpleName,
        port = object : GlideInputTouch.Port<KeyPlace> {
            override val enabled get() = this@GlideInput.enabled()
            override fun letters() = this@GlideInput.letters()
            override fun place(key: KeyPlace, out: GlideInputTouch.Box) {
                key.place(keyboard, rect)
                out.set(rect.left, rect.top, rect.right, rect.bottom)
            }
            override val longPressMillis get() = this@GlideInput.longPressMillis()
            override val strokes get() = this@GlideInput.strokes()
            override fun stroked(path: FloatArray) {
                KeyAction.SymAction.drawn(path, tones())?.let(act)
            }
            override val strokeLiftLevel get() = this@GlideInput.strokeLift().ordinal
            override val density get() = keyboard.resources.displayMetrics.density
            override fun keyOnly(x: Float, y: Float) = this@GlideInput.keyOnly(x, y)
            override fun tapKey(x: Float, y: Float) = this@GlideInput.tapKey(x, y)
            override fun strokeKeys() = this@GlideInput.strokeKeys()
            override fun ownWays(x: Float, y: Float) = this@GlideInput.ownWays(x, y)
            override val keyHolds get() = this@GlideInput.keyHolds()
            override val ink get() = this@GlideInput.ink
            override val writes get() = this@GlideInput.writes()
            override fun writingArea(x: Float, y: Float) = this@GlideInput.writingArea(x, y)
            override fun glided(path: FloatArray, layout: GlideLayout) = this@GlideInput.glided(path, layout)
            override fun log(line: String) {
                Log.i(TRACE_TAG, line)
            }
            override val twoFingers get() = gestures().any { it != null }
            override fun twoFinger(way: Int) {
                gestures().getOrNull(way)?.let(KeyCommand::ofKey)?.let { act(KeyAction.ShortcutAction(KeyShortcut.Command(it))) }
            }
        },
    )

    private val strokeColor = theme.accentKeyBackgroundColor
    private val toneColor = theme.keyTextColor

    private val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
        strokeWidth = keyboard.dp(TRAIL_DP)
        color = theme.accentKeyBackgroundColor
        alpha = TRAIL_ALPHA
    }

    // one, set at each dispatch: none kept past it, the MotionEvent recycled after; not one more allocation a move
    private class Event : GlideInputTouch.Event {
        lateinit var e: MotionEvent

        override val action get() = when (e.actionMasked) {
            MotionEvent.ACTION_DOWN -> GlideInputTouch.Action.DOWN
            MotionEvent.ACTION_POINTER_DOWN -> GlideInputTouch.Action.POINTER_DOWN
            MotionEvent.ACTION_MOVE -> GlideInputTouch.Action.MOVE
            MotionEvent.ACTION_POINTER_UP -> GlideInputTouch.Action.POINTER_UP
            MotionEvent.ACTION_UP -> GlideInputTouch.Action.UP
            MotionEvent.ACTION_CANCEL -> GlideInputTouch.Action.CANCEL
            else -> GlideInputTouch.Action.OTHER
        }
        override val index get() = e.actionIndex
        override val time get() = e.eventTime
        override val historySize get() = e.historySize
        override fun id(i: Int) = e.getPointerId(i)
        override fun x(i: Int) = e.getX(i)
        override fun y(i: Int) = e.getY(i)
        override fun historicalX(i: Int, h: Int) = e.getHistoricalX(i, h)
        override fun historicalY(i: Int, h: Int) = e.getHistoricalY(i, h)
    }

    private val wrapped = Event()

    private val woken = Runnable { touch.wake(SystemClock.uptimeMillis()) }

    // not the view's: one detached meanwhile would run it only when attached again, the stroke long stale
    private val handler = Handler(Looper.getMainLooper())

    /** True where it is the glide's; [toKeys] told a cancel as a glide starts. */
    fun dispatch(event: MotionEvent, toKeys: (MotionEvent) -> Boolean): Boolean {
        val out = touch.dispatch(wrapped.also { it.e = event }, event.pointerCount)
        // a quick short stroke waits after its lift for the next key
        if (event.actionMasked == MotionEvent.ACTION_UP) {
            val at = touch.wakeAt
            if (at != KeyGesture.NEVER) {
                handler.removeCallbacks(woken)
                handler.postDelayed(woken, at - SystemClock.uptimeMillis())
            }
        }
        when (out) {
            Out.TAKEN -> return true
            Out.KEYS -> return toKeys(event)
            Out.KEYS_KEPT -> {
                toKeys(event)
                return true
            }
            Out.CANCEL_KEYS -> {
                val cancel = MotionEvent.obtain(event).apply { action = MotionEvent.ACTION_CANCEL }
                toKeys(cancel)
                cancel.recycle()
            }
            Out.REDRAW -> Unit
        }
        keyboard.invalidate()
        return true
    }

    /** A stroke held after its lift (its timer with it) or a tap waiting dropped: the field they were for ended. */
    fun forget() {
        handler.removeCallbacks(woken)
        touch.forget()
    }

    /** Logged after the touches traced: a stroke taken back is a misread. */
    fun backspaced(time: Long) = touch.backspaced(time)

    @VisibleForTesting
    internal fun inGap(x: Float, y: Float): Boolean = touch.inGap(x, y)

    @VisibleForTesting
    internal val trailShown: Boolean get() = touch.shown

    fun draw(canvas: Canvas) {
        ink?.draw(canvas)
        if (!touch.trailDrawn) return
        touch.readPoints()
        val p = touch.points
        trail.rewind()
        trail.moveTo(p[0], p[1])
        for (k in 2 until touch.count step 2) trail.lineTo(p[k], p[k + 1])
        paint.color = if (strokes() && tones()) toneColor else strokeColor
        paint.alpha = TRAIL_ALPHA
        canvas.drawPath(trail, paint)
    }

    companion object {
        private const val TRAIL_DP = 6f

        /** Its keys cancelled before their swipe (36dp) or long press. */
        const val STROKE_START_DP = 12f
        private const val TRAIL_ALPHA = 0xB0
        private const val TRACE_TAG = "YoumoStrokeTap"
    }
}
