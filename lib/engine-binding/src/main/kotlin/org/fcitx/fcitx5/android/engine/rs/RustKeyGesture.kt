/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import com.sun.jna.internal.Cleaner
import org.fcitx.fcitx5.android.core.CoreLog
import org.fcitx.fcitx5.android.input.keyboard.KeyGesture
import org.fcitx.fcitx5.android.input.keyboard.KeySwipeTouch
import org.fcitx.fcitx5.android.scene.theme.SoundKey
import kotlin.properties.ReadWriteProperty
import kotlin.reflect.KProperty

/** The touch doors' library; where it did not load (said above the keyboard) a touch is a plain press. */
object TouchLibrary {
    /** A panic in a touch, before it is thrown on. */
    @Volatile
    var onPanic: () -> Unit = {}

    /** Asked at each touch: the doors have no lock. */
    @Volatile
    var checkThread: () -> Unit = {}

    /** Called by the touch doors by this name; [trace]: the panic's message, place and backtrace. */
    @JvmStatic
    private fun panicked(trace: String) {
        onPanic()
        error("a touch's code panicked: $trace")
    }

    /** A test's answer in place of the load's, null for the load's; one that throws stands for a panic in every call. */
    @Volatile
    var answerInTests: (() -> Boolean)? = null

    internal val loaded: Boolean get() = answerInTests?.invoke() ?: load

    private val load: Boolean by lazy {
        try {
            JniDoor.load()
            true
        } catch (e: LinkageError) {
            CoreLog.e("the touches' library did not load: $e")
            false
        }
    }
}

/** [ask]'s answer, [none] where its code panicked: for what no caller expects to throw. */
internal inline fun <T> unlessPanicked(none: T, ask: () -> T): T = try {
    ask()
} catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
    CoreLog.e("the engine library's code panicked: $e")
    none
}

/** A touch door's calls: one it refused, from inside a callback that lent nothing, runs as the call it came inside ends. */
internal class TouchCalls {
    var depth = 0
        private set
    private var later: ArrayDeque<() -> Unit>? = null

    inline fun <T> entered(call: () -> T): T {
        enter()
        try {
            return call()
        } finally {
            leave()
        }
    }

    fun enter() {
        depth++
    }

    fun leave() {
        depth--
        if (depth == 0 && later != null) runLater()
    }

    // one that throws keeps none behind it waiting
    private fun runLater() {
        val next = later?.removeFirstOrNull() ?: return
        try {
            next()
        } finally {
            runLater()
        }
    }

    fun later(again: () -> Unit) {
        (later ?: ArrayDeque<() -> Unit>().also { later = it }).addLast(again)
    }
}

/**
 * A key's touch decided by the board crate's `KeyGesture` through plain JNI (the ffi crate's `touch_door.rs`). Main
 * thread only. A listener may come back into it: one that acts ([KeyGesture.Key]'s click, longClick, doubleTap, repeat,
 * onGesture, and [holdBegan]) finds it as it is and its call runs at once; a call from any other callback runs as the
 * call it came inside ends. The handle goes only once this is unreachable, so a keyboard taken away inside its own key's
 * click leaves none freed under the call.
 */
@Suppress("TooManyFunctions")
class RustKeyGesture(
    private val key: KeyGesture.Key,
    private val platform: KeyGesture.Platform,
    private val touchSlop: Float,
) : KeySwipeTouch.Gesture {

    // at the first touch: most keys never have one
    private var handle = 0L
    private var changed = true
    private val calls = TouchCalls()

    private inner class Setting<T>(private var value: T) : ReadWriteProperty<Any?, T> {
        override fun getValue(thisRef: Any?, property: KProperty<*>) = value
        override fun setValue(thisRef: Any?, property: KProperty<*>, value: T) {
            this.value = value
            changed = true
            // the rest of the touch it was set in reads it
            if (calls.depth > 0) {
                TouchLibrary.checkThread()
                configure()
            }
        }
    }

    var longPressEnabled by Setting(false)
    var longPressFeedbackEnabled by Setting(true)
    var repeatEnabled by Setting(false)
    override var swipeEnabled by Setting(false)
    var swipeRepeatEnabled by Setting(false)
    var doubleTapEnabled by Setting(false)
    override var axisLock by Setting(false)
    override var swipeThresholdX by Setting(DEFAULT_THRESHOLD)
    override var swipeThresholdY by Setting(DEFAULT_THRESHOLD)

    /** The space's cursor up and down. */
    var crossStepY by Setting(0f)
    override var cancelDistanceKeys by Setting(0f)

    /** Asked as it would fire: where not, neither felt nor told, the touch still a tap (a named key's list off or empty). */
    var longPressNow: () -> Boolean = { true }

    override var swipesOff: () -> Boolean = { false }

    /** The threshold across, asked at each down where it follows a live setting (左滑, 右滑); NaN where it does not. */
    var across: () -> Float = { Float.NaN }

    var holdBegan: ((RustBackspaceHold) -> Unit)? = null

    private var began: RustBackspaceHold? = null

    /** The hold of the last down on a key that repeats. */
    val hold: RustBackspaceHold get() = began ?: RustBackspaceHold().also { began = it }

    var soundEffect: SoundKey = SoundKey.LETTER

    /** Where no theme's sound plays. */
    var systemSound: SoundKey = SoundKey.LETTER

    /** The file the theme gives this key alone. */
    var ownSound: String? = null

    var touchPointer = KeyGesture.INVALID_POINTER
        private set

    /**
     * For the click listener alone: set as the finger lifts, cleared once the click returns. NaN for a click no touch made
     * (TalkBack), and where the touch slid off or swiped past the threshold.
     */
    val clickAt: Float get() = placeOf(PLACE_CLICK_AT)

    /** 0 top, 1 bottom; for a layout's own groups' taps. */
    val clickDown: Float get() = placeOf(PLACE_CLICK_DOWN)

    /** However far the touch went; NaN for a click no touch made. The engine reads a neighbouring key by it. */
    val fellAt: Float get() = placeOf(PLACE_FELL_AT)
    val fellDown: Float get() = placeOf(PLACE_FELL_DOWN)

    internal fun placeOf(which: Int) = if (handle == 0L) Float.NaN else place(handle, which)

    private fun ready(): Boolean {
        if (!TouchLibrary.loaded) return false
        TouchLibrary.checkThread()
        if (handle == 0L) {
            val made = make(touchSlop)
            handle = made
            Cleaner.getCleaner().register(this) { release(made) }
        }
        if (changed) configure()
        return true
    }

    private fun configure() {
        var flags = 0
        if (longPressEnabled) flags = flags or 1
        if (longPressFeedbackEnabled) flags = flags or (1 shl 1)
        if (repeatEnabled) flags = flags or (1 shl 2)
        if (swipeEnabled) flags = flags or (1 shl 3)
        if (swipeRepeatEnabled) flags = flags or (1 shl 4)
        if (doubleTapEnabled) flags = flags or (1 shl 5)
        if (axisLock) flags = flags or (1 shl 6)
        changed = configure(handle, flags, swipeThresholdX, swipeThresholdY, crossStepY, cancelDistanceKeys) == REFUSED
    }

    fun onTouch(action: Int, x: Float, y: Float, pointerId: Int, eventTime: Long): Boolean {
        if (!ready()) return plainTouch(action)
        val enabled = key.keyEnabled
        if (enabled && (action == KeyGesture.ACTION_DOWN || action == KeyGesture.ACTION_MOVE)) {
            if (action == KeyGesture.ACTION_DOWN) touchPointer = pointerId
            key.hotspot(x, y)
        }
        val answer = calls.entered {
            touch(handle, action, x, y, pointerId, eventTime, key.keyWidth, key.keyHeight, platform.longPressDelayMs, enabled)
        }
        if (answer == REFUSED) calls.later { onTouch(action, x, y, pointerId, eventTime) }
        return answer != 0
    }

    private fun plainTouch(action: Int): Boolean {
        if (!key.keyEnabled) return action != KeyGesture.ACTION_DOWN && action != KeyGesture.ACTION_MOVE
        when (action) {
            KeyGesture.ACTION_DOWN -> key.showPressed(true)
            KeyGesture.ACTION_UP -> {
                key.showPressed(false)
                key.click()
            }
            KeyGesture.ACTION_CANCEL -> key.showPressed(false)
        }
        return true
    }

    /** After its touch was cancelled for a stroke that, lifted short, was none. */
    fun tap(x: Float, y: Float) {
        if (!ready()) {
            if (key.keyEnabled) key.click()
            return
        }
        if (calls.entered { tap(handle, x, y, key.keyWidth, key.keyHeight) } == REFUSED) calls.later { tap(x, y) }
    }

    fun cancelGestures() {
        // no touch yet: nothing but its look
        if (handle == 0L) return key.showPressed(false)
        ready()
        if (calls.entered { cancel(handle) } == REFUSED) calls.later(::cancelGestures)
    }

    fun wake(nowMs: Long): Long {
        if (!ready()) return KeyGesture.NEVER
        val next = calls.entered { wake(handle, nowMs) }
        return if (next == WAKE_REFUSED) nowMs else next
    }

    // what touch_door.rs calls, by these names and signatures

    private fun ask(what: Int): Boolean = when (what) {
        ASK_ENABLED -> key.keyEnabled
        ASK_LONG_PRESS -> longPressNow()
        else -> swipesOff()
    }

    private fun swipeAcross(): Float = across()

    private fun uptime(): Long = platform.uptimeMs

    private fun wakeAt(atMs: Long) = platform.wakeAt(atMs)

    private fun feel(what: Int) = when (what) {
        FEEL_BUZZ -> platform.buzz(longPress = false)
        FEEL_LONG_BUZZ -> platform.buzz(longPress = true)
        FEEL_SOUND -> platform.sound(soundEffect, systemSound, ownSound)
        FEEL_RELEASED -> key.showPressed(false)
        else -> key.showPressed(true)
    }

    private fun act(what: Int): Boolean = when (what) {
        ACT_CLICK -> key.click()
        ACT_LONG_CLICK -> key.longClick()
        ACT_DOUBLE_TAP -> {
            key.doubleTap()
            true
        }
        else -> {
            key.repeat()
            true
        }
    }

    @Suppress("LongParameterList")
    private fun gesture(flags: Int, x: Float, y: Float, countX: Int, countY: Int, totalX: Int, totalY: Int, countCrossY: Int): Boolean = key.onGesture(
        KeyGesture.Event(
            TYPES[flags and 3], flags and (1 shl 2) != 0, x, y, countX, countY, totalX, totalY,
            cancelled = flags and (1 shl 3) != 0,
            swipedY = flags and (1 shl 4) != 0,
            countCrossY = countCrossY,
            tapGone = flags and (1 shl 5) != 0,
            lastFinger = flags and (1 shl 6) != 0,
            swipedX = flags and (1 shl 7) != 0,
        ),
    ) ?: false

    private fun holdBegan(hold: Long) {
        val h = RustBackspaceHold(hold)
        began = h
        holdBegan?.invoke(h)
    }

    // on the object, which each keeps reachable while it runs
    @Suppress("LongParameterList")
    private external fun touch(
        handle: Long, action: Int, x: Float, y: Float, pointerId: Int, eventTime: Long, width: Int, height: Int, longPressDelayMs: Long, enabled: Boolean,
    ): Int
    private external fun tap(handle: Long, x: Float, y: Float, width: Int, height: Int): Int
    private external fun cancel(handle: Long): Int
    private external fun wake(handle: Long, nowMs: Long): Long

    @Suppress("LongParameterList")
    private external fun configure(
        handle: Long, flags: Int, swipeThresholdX: Float, swipeThresholdY: Float, crossStepY: Float, cancelDistanceKeys: Float,
    ): Int
    private external fun place(handle: Long, which: Int): Float

    private companion object {
        const val DEFAULT_THRESHOLD = 24f
        val TYPES = KeyGesture.GestureType.entries.toTypedArray()

        // touch_door.rs's codes
        const val REFUSED = 2
        const val WAKE_REFUSED = Long.MIN_VALUE
        const val ASK_ENABLED = 0
        const val ASK_LONG_PRESS = 1
        const val FEEL_BUZZ = 0
        const val FEEL_LONG_BUZZ = 1
        const val FEEL_SOUND = 2
        const val FEEL_RELEASED = 3
        const val ACT_CLICK = 0
        const val ACT_LONG_CLICK = 1
        const val ACT_DOUBLE_TAP = 2
        const val PLACE_CLICK_AT = 0
        const val PLACE_CLICK_DOWN = 1
        const val PLACE_FELL_AT = 2
        const val PLACE_FELL_DOWN = 3

        @JvmStatic external fun make(touchSlop: Float): Long
        @JvmStatic external fun release(handle: Long)
    }
}
