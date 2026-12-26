/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import com.sun.jna.internal.Cleaner
import org.fcitx.fcitx5.android.input.keyboard.KeyGesture
import org.fcitx.fcitx5.android.input.keyboard.KeyGesture.GestureType
import org.fcitx.fcitx5.android.input.keyboard.KeySwipe
import org.fcitx.fcitx5.android.input.keyboard.KeySwipeTouch
import org.fcitx.fcitx5.android.input.keyboard.KeySwipeTouch.Target
import org.fcitx.fcitx5.android.input.keyboard.LongPopup
import org.fcitx.fcitx5.android.input.keyboard.SpaceCursor
import org.fcitx.fcitx5.android.input.keyboard.SwipeFirst
import org.fcitx.fcitx5.android.input.keyboard.SwipeKey
import org.fcitx.fcitx5.android.input.keys.LiveText
import org.fcitx.fcitx5.android.input.scene.KeyRef
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.input.shortcut.KeyShortcut
import org.fcitx.fcitx5.android.input.shortcut.SwipeWay
import java.util.Calendar
import kotlin.math.abs

/**
 * The swipes of a keyboard's keys and the bubble over one, decided by the board crate's `KeySwipeTouch` through plain JNI
 * (the ffi crate's `swipe_door.rs`). Main thread only; what a swipe runs may send another
 * touch, as [RustKeyGesture]'s listeners. [slotsText]: [KeySwipeTouch.Port.slots] as stored, read here instead of it.
 * Where the library did not load no key has a swipe.
 */
@Suppress("TooManyFunctions")
class RustKeySwipes<F : SwipeFirst>(
    private val threshold: Float,
    private val disabledThreshold: Float,
    private val selectThreshold: Float,
    private val lineStep: Float,
    private val calendar: () -> Calendar,
    private val slotsText: () -> String,
    private val port: KeySwipeTouch.Port,
    // the key is one a stroke starts on and typing goes on, the guard on: its swipes that edit do nothing
    private val guarded: (SwipeKey) -> Boolean = { false },
) {
    /** A key by its number, and what its touch's swipe was worked out from. */
    private class Key<F>(val number: Int) {
        var def: SwipeKey? = null
        var first: F? = null
        // by way: up, down, left, right
        val shortcuts = arrayOfNulls<KeyShortcut>(WAYS)
    }

    private val keys = HashMap<KeyRef, Key<F>>()
    private var heldKeys = 0

    /** The swipe state of a key [attach] took, kept across its touches. */
    inner class Held {
        internal val number = heldKeys++
    }

    private var handle = 0L
    private val calls = TouchCalls()

    // the slots the crate has
    private var sent = ""

    private fun ready(): Boolean {
        if (!TouchLibrary.loaded) return false
        TouchLibrary.checkThread()
        if (handle == 0L) {
            val made = make(threshold, disabledThreshold, selectThreshold, lineStep)
            handle = made
            Cleaner.getCleaner().register(this) { release(made) }
        }
        return true
    }

    private fun keyOf(ref: KeyRef) = keys.getOrPut(ref) { Key(keys.size) }

    private fun flagsOf(key: Key<F>, def: SwipeKey, event: KeyGesture.Event, longPopup: LongPopup): Int {
        var flags = event.type.ordinal
        if (key.def === def) flags = flags or SAME_KEY
        if (def.ownSwipe) flags = flags or OWN_SWIPE
        if (longPopup.shown) flags = flags or LONG_POPUP
        if (event.tapGone) flags = flags or TAP_GONE
        return flags
    }

    fun began(ref: KeyRef) {
        if (ready() && began(handle, keyOf(ref).number) == REFUSED) calls.later { began(ref) }
    }

    fun bubble(target: Target<F>, event: KeyGesture.Event, alternative: String, content: String, longPopup: LongPopup) {
        if (!ready()) return
        val key = keyOf(target.ref)
        var flags = flagsOf(key, target.key, event, longPopup) or (bits(port.ways) shl WAYS_SHIFT)
        if (port.inPasswordField) flags = flags or PASSWORD
        val answer = calls.entered { bubble(handle, target, key.number, flags, event.totalX, event.totalY) }
        if (answer == REFUSED) return calls.later { bubble(target, event, alternative, content, longPopup) }
        if (answer and SHOWN_AGAIN != 0) target.showBubble(content)
        when (answer and SHOWS) {
            DISMISS -> port.dismiss(target.ref)
            SHOWS_OWN -> port.previewUpdate(target.ref, content)
            SHOWS_FIRST -> key.first?.let { port.previewUpdate(target.ref, it.preview(alternative), shown = it.kind == SwipeFirst.Kind.Output, live = it.live) }
            SHOWS_SHORTCUT -> shortcut(key, answer shr SHOWS_WAY_SHIFT).let { port.previewUpdate(target.ref, label(it), words = true, live = live(it)) }
            SHOWS_SELECT -> port.previewUpdate(target.ref, port.commandLabel(KeyCommand.SwipeSelect), words = true)
        }
    }

    fun bubbleLifted(key: KeyRef, event: KeyGesture.Event) {
        if (event.lastFinger) port.dismiss(key)
    }

    private fun label(shortcut: KeyShortcut): String = when (shortcut) {
        is KeyShortcut.Command -> port.commandLabel(shortcut.command)
        // the clock read only for variables: this runs each Move
        is KeyShortcut.Text -> if (shortcut.variables) filled(shortcut) else shortcut.text
        is KeyShortcut.Press -> "${shortcut.c}"
        KeyShortcut.None -> ""
    }

    private fun live(shortcut: KeyShortcut): LiveText? =
        (shortcut as? KeyShortcut.Text)?.takeIf { it.variables }?.let { LiveText(it.text) { filled(it) } }

    // the bubble's text with variables, filled in once a second: each Move asks
    private var filledOf: KeyShortcut.Text? = null
    private var filledAt = 0L
    private var filled = ""

    private fun filled(shortcut: KeyShortcut.Text): String {
        val now = calendar()
        val at = clockNumber(now)
        if (filledOf != shortcut || filledAt != at) {
            filled = shortcut.typed(now, RustTextVariables)
            filledOf = shortcut
            filledAt = at
        }
        return filled
    }

    /** [way]: 0 up, 1 down, 2 left, 3 right. */
    private fun shortcut(key: Key<F>, way: Int): KeyShortcut =
        key.shortcuts[way] ?: read(slot(handle, key.number, way)).also { key.shortcuts[way] = it }

    // a command this build lacks (a newer settings side, a backup edited by hand) is no shortcut, not a throw each move
    private fun read(slot: String?): KeyShortcut = when (slot?.firstOrNull()) {
        null -> KeyShortcut.None
        'c' -> KeyCommand.ofKey(slot.substring(1))?.let(KeyShortcut::Command) ?: KeyShortcut.None
        'p' -> KeyShortcut.Press(slot[1])
        else -> KeyShortcut.Text(slot.substring(1), variables = slot[0] == 'v')
    }

    fun ownWays(def: SwipeKey?): KeySwipe.Ways {
        val name = def?.shortcut
        if (name == null || !ready()) return KeySwipe.Ways.None
        val own = ownWays(handle, name, bits(port.ways) or (if (guarded(def)) WAYS_GUARDED else 0))
        return KeySwipe.Ways(own and UP != 0, own and DOWN != 0, own and LEFT != 0, own and RIGHT != 0)
    }

    /** [def]'s key's swipe down, left or right is a command or text, that way on (只从没有下滑命令的键起笔). */
    fun hasDownCommand(def: SwipeKey?): Boolean {
        val name = def?.shortcut
        if (name == null || !ready()) return false
        return ownWays(handle, name, bits(port.ways) or WAYS_DOWN_COMMAND) != 0
    }

    /** A screen reader's action on a key: its swipe [way], what the key shows of it ([label], 显示为) and what it runs. */
    data class Action(val way: SwipeWay, val label: String?, val shortcut: KeyShortcut)

    /** A screen reader's actions on [def]'s key: each way whose swipe runs something now, as its lift would. */
    fun actions(def: SwipeKey): List<Action> {
        if (!ready()) return emptyList()
        val on = bits(port.ways) or if (port.inPasswordField) ACTIONS_PASSWORD else 0
        val said = actions(handle, def.shortcut, def.ownSwipe, def.bothWays, on) ?: return emptyList()
        return said.split(RECORD).filter { it.isNotEmpty() }.mapNotNull { action ->
            val (way, label, code) = action.split(FIELD, limit = 3).takeIf { it.size == 3 } ?: return@mapNotNull null
            val shortcut = read(code).takeIf { it != KeyShortcut.None } ?: return@mapNotNull null
            SwipeWay.entries.getOrNull(way.toIntOrNull() ?: -1)?.let { Action(it, label.ifEmpty { null }, shortcut) }
        }
    }

    /** One of [actions] picked: run as the swipe's lift runs it. */
    fun run(action: Action) = port.runShortcut(action.shortcut)

    fun attach(gesture: KeySwipeTouch.Gesture, def: SwipeKey): Boolean {
        gesture.swipesOff = { port.ways.allOff }
        if (gesture is RustKeyGesture) gesture.across = across(gesture, def)
        if (!ready()) return false
        val settings = floatArrayOf(0f, gesture.swipeThresholdX, gesture.swipeThresholdY, if (gesture.axisLock) 1f else 0f, 0f)
        val taken = attach(handle, def.shortcut, def.ownSwipe, def.bothWays, bits(port.ways), settings)
        // a character key's swipes are off with all four ways (a function key's with up and down, its tap kept)
        if (settings[4] != 0f) gesture.swipesOff = { port.ways.charsOff }
        gesture.cancelDistanceKeys = settings[0]
        if (!taken) return false
        gesture.swipeEnabled = true
        gesture.swipeThresholdX = settings[1]
        gesture.swipeThresholdY = settings[2]
        gesture.axisLock = settings[3] != 0f
        return true
    }

    /**
     * [def]'s threshold across as the ways now on have it (左滑 and 右滑 change while the keyboard shows); NaN for a key
     * whose own swipe goes across. Asked of the crate again only where the ways changed.
     */
    private fun across(gesture: KeySwipeTouch.Gesture, def: SwipeKey): () -> Float {
        var asked = -1
        var across = Float.NaN
        return {
            val ways = bits(port.ways)
            if (def.bothWays || !ready()) {
                Float.NaN
            } else {
                if (ways != asked) {
                    val settings = floatArrayOf(0f, gesture.swipeThresholdX, gesture.swipeThresholdY, if (gesture.axisLock) 1f else 0f, 0f)
                    across = if (attach(handle, def.shortcut, def.ownSwipe, def.bothWays, ways, settings)) settings[1] else Float.NaN
                    asked = ways
                }
                across
            }
        }
    }

    /** Some key's swipe holds its touch (滑选, a menu it opened) till the lift. */
    val holds: Boolean get() = ready() && holds(handle)

    fun touched(target: Target<F>, event: KeyGesture.Event, held: Held, longPopup: LongPopup): Boolean {
        if (!ready()) return false
        val key = keyOf(target.ref)
        var flags = flagsOf(key, target.key, event, longPopup)
        if (event.consumed) flags = flags or CONSUMED
        if (event.cancelled) flags = flags or CANCELLED
        if (event.swipedY) flags = flags or SWIPED
        if (event.swipedX) flags = flags or SWIPED_X
        val answer = calls.entered {
            touched(handle, target, key.number, held.number, flags, event.x, event.y, event.countX, event.countY, event.totalX, event.totalY)
        }
        if (answer == REFUSED) calls.later { touched(target, event, held, longPopup) }
        if (event.type == GestureType.Down) longPopup.shown = false
        return answer == 1
    }

    /** The key's touch taken with no lift told: 滑选 ended, a menu's hold gone, nothing run. */
    fun letGo(target: Target<F>, held: Held) {
        if (!ready()) return
        if (calls.entered { letGo(handle, target, keyOf(target.ref).number, held.number) } == REFUSED) calls.later { letGo(target, held) }
    }

    // what swipe_door.rs calls, by these names and signatures

    // an Object there: a name kept whatever R8 makes of the interface
    @Suppress("UNCHECKED_CAST")
    private fun own(target: Any) = target as Target<F>

    private fun ask(what: Int, of: Any): Int = when (what) {
        ASK_WAYS -> bits(port.ways)
        ASK_PASSWORD -> if (port.inPasswordField) 1 else 0
        ASK_PLACED -> if (own(of).placed) 1 else 0
        ASK_GUARDED -> if (guarded(own(of).key)) 1 else 0
        else -> {
            val target = own(of)
            val key = keyOf(target.ref)
            val first = target.first()
            key.def = target.key
            key.first = first
            key.shortcuts.fill(null)
            first.kind.ordinal
        }
    }

    private fun name(of: Any): String? = own(of).key.shortcut

    /** Null where the crate has them. */
    private fun slots(): String? = slotsText().takeIf { it != sent }?.also { sent = it }

    private fun now(): Long = clockNumber(calendar())

    /** How many, up negative. */
    private fun lines(steps: Int): Int = port.lines(steps).let { if (it.firstOrNull() == SpaceCursor.Line.Up) -it.size else it.size }

    private fun select(steps: Int, lines: Int) =
        port.swipeSelect(steps, List(abs(lines)) { if (lines < 0) SpaceCursor.Line.Up else SpaceCursor.Line.Down })

    /** [on]: up or left (a shortcut's), down (a menu's) or cancelled (its lift's); [also]: across (a shortcut's) or the password field (the edit menu's). */
    private fun act(what: Int, of: Any, on: Boolean, also: Boolean): Boolean {
        val target = own(of)
        when (what) {
            ACT_CLICK -> target.click()
            ACT_TYPE_FIRST -> keyOf(target.ref).first?.let(target::typeFirst)
            ACT_EDIT_MENU -> return target.showEditMenu(also, down = on)
            ACT_INPUT_METHOD_MENU -> return target.showInputMethodMenu(down = on)
            ACT_BEGIN_SELECT -> port.beginSwipeSelect()
            ACT_END_SELECT -> port.endSwipeSelect()
            ACT_RUN -> port.runShortcut(shortcut(keyOf(target.ref), (if (on) 0 else 1) + (if (also) 2 else 0)))
            else -> return port.popupTrigger(target.ref, cancelled = on)
        }
        return true
    }

    private fun feel(what: Int, of: Any, x: Float, y: Float) {
        val target = own(of)
        when (what) {
            FEEL_BUZZ -> target.buzz()
            FEEL_DISMISS -> port.dismiss(target.ref)
            else -> port.popupChangeFocus(target.ref, x, y)
        }
    }

    // on the object, which each keeps reachable while it runs
    private external fun began(handle: Long, key: Int): Int
    @Suppress("LongParameterList")
    private external fun bubble(handle: Long, target: Any, key: Int, flags: Int, totalX: Int, totalY: Int): Int

    @Suppress("LongParameterList")
    private external fun touched(
        handle: Long, target: Any, key: Int, held: Int, flags: Int, x: Float, y: Float,
        countX: Int, countY: Int, totalX: Int, totalY: Int,
    ): Int
    private external fun letGo(handle: Long, target: Any, key: Int, held: Int): Int
    private external fun slot(handle: Long, key: Int, way: Int): String?
    private external fun holds(handle: Long): Boolean
    private external fun ownWays(handle: Long, name: String, ways: Int): Int
    @Suppress("LongParameterList")
    private external fun attach(handle: Long, name: String?, ownSwipe: Boolean, bothWays: Boolean, ways: Int, settings: FloatArray): Boolean
    private external fun actions(handle: Long, name: String?, ownSwipe: Boolean, bothWays: Boolean, ways: Int): String?

    internal companion object {
        /** swipe_door.rs' ways: up, down, left, right from the lowest bit. */
        fun bits(ways: KeySwipe.Ways) =
            (if (ways.up) UP else 0) or (if (ways.down) DOWN else 0) or (if (ways.left) LEFT else 0) or (if (ways.right) RIGHT else 0)

        const val UP = 1
        const val DOWN = 2
        const val LEFT = 4
        const val RIGHT = 8
        const val WAYS = 4

        // swipe_door.rs's codes
        const val REFUSED = -1
        const val SAME_KEY = 1 shl 2
        const val OWN_SWIPE = 1 shl 3
        const val LONG_POPUP = 1 shl 4
        const val CONSUMED = 1 shl 5
        const val CANCELLED = 1 shl 6
        const val SWIPED = 1 shl 7
        const val TAP_GONE = 1 shl 8
        const val WAYS_SHIFT = 9
        const val PASSWORD = 1 shl 13
        const val SWIPED_X = 1 shl 14
        const val WAYS_GUARDED = 16
        const val WAYS_DOWN_COMMAND = 32
        const val ACTIONS_PASSWORD = 16
        const val FIELD = '\u001E'
        const val RECORD = '\u001F'
        const val ASK_WAYS = 0
        const val ASK_PASSWORD = 1
        const val ASK_PLACED = 2
        const val ASK_GUARDED = 4
        const val ACT_CLICK = 0
        const val ACT_TYPE_FIRST = 1
        const val ACT_EDIT_MENU = 2
        const val ACT_INPUT_METHOD_MENU = 3
        const val ACT_BEGIN_SELECT = 4
        const val ACT_END_SELECT = 5
        const val ACT_RUN = 6
        const val FEEL_BUZZ = 0
        const val FEEL_DISMISS = 1
        const val SHOWS = 7
        const val DISMISS = 1
        const val SHOWS_OWN = 2
        const val SHOWS_FIRST = 3
        const val SHOWS_SHORTCUT = 4
        const val SHOWS_SELECT = 5
        const val SHOWN_AGAIN = 1 shl 3
        const val SHOWS_WAY_SHIFT = 4

        @JvmStatic external fun make(threshold: Float, disabledThreshold: Float, selectThreshold: Float, lineStep: Float): Long
        @JvmStatic external fun release(handle: Long)
    }
}

private const val HUNDRED = 100
private val DAY_TO_SECOND = intArrayOf(Calendar.DAY_OF_MONTH, Calendar.HOUR_OF_DAY, Calendar.MINUTE, Calendar.SECOND)

/** yyyyMMddHHmmss, as swipe_door.rs reads it. */
internal fun clockNumber(calendar: Calendar): Long = calendar.run {
    var now = get(Calendar.YEAR).toLong()
    now = now * HUNDRED + get(Calendar.MONTH) + 1
    for (field in DAY_TO_SECOND) now = now * HUNDRED + get(field)
    now
}
