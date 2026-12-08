/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import org.fcitx.fcitx5.android.input.keyboard.KeyGesture.GestureType
import org.fcitx.fcitx5.android.input.scene.KeyRef
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.input.shortcut.KeyShortcut
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlots
import org.fcitx.fcitx5.android.scene.keys.KeyId
import java.util.Calendar

/**
 * What a key's swipes read of it, as the scene's key gives it: its `shortcut`, whether it has a `swipe` action of its own,
 * whether it swipes both ways. One per key: a touch's reach is kept while its key is this same one.
 */
class SwipeKey(val shortcut: String?, val ownSwipe: Boolean, val bothWays: Boolean)

/** Set by its popup's listener, read by its swipe. */
class LongPopup {
    var shown = false
}

/** What a swipe toward a long press's first types. */
interface SwipeFirst {
    enum class Kind { BuiltIn, None, Output }

    val kind: Kind

    /** The bubble's: [alternative], the key's own swipe's. */
    fun preview(alternative: String): String
}

/** A key's swipes and its bubble while a finger is on it; what the swipes run and show goes to [Port] and the key's [Target]. */
class KeySwipeTouch<F : SwipeFirst>(
    private val threshold: Float,
    private val disabledThreshold: Float,
    /** A character there as far as one it deletes. */
    private val selectThreshold: Float,
    private val lineStep: Float,
    private val calendar: () -> Calendar,
    private val port: Port,
) {
    /** What a key's swipes set of its gesture ([attach]). */
    interface Gesture {
        var swipeEnabled: Boolean
        var swipeThresholdX: Float
        var swipeThresholdY: Float

        /** A key swiped sideways and up. */
        var axisLock: Boolean

        /** [KeyGestureRecognizer.cancelDistanceKeys]. */
        var cancelDistanceKeys: Float

        /** [KeyGestureRecognizer.swipesOff], asked at each down: the setting is live. */
        var swipesOff: () -> Boolean
    }

    /** The keyboard's side. Its settings are each read when a decision needs it, never kept. */
    interface Port {
        val inPasswordField: Boolean
        val slots: SwipeSlots
        val ways: KeySwipe.Ways

        fun lines(steps: Int): List<SpaceCursor.Line>
        fun swipeSelect(steps: Int, lines: List<SpaceCursor.Line>)
        fun beginSwipeSelect()
        fun endSwipeSelect()
        fun runShortcut(shortcut: KeyShortcut)

        fun commandLabel(command: KeyCommand): String
        fun previewUpdate(key: KeyRef, content: String, words: Boolean = false, shown: Boolean = false)
        fun dismiss(key: KeyRef)
        fun popupChangeFocus(key: KeyRef, x: Float, y: Float): Boolean
        fun popupTrigger(key: KeyRef, cancelled: Boolean): Boolean
    }

    /** The key's side. */
    /** [F]: the platform's own [SwipeFirst], handed back to [typeFirst] as [first] gave it. */
    interface Target<F : SwipeFirst> {
        val ref: KeyRef
        val key: SwipeKey

        /** What [SwipeFirst] its long press's first makes of a swipe; asked once a touch. */
        fun first(): F
        fun buzz()
        fun click()

        /** Its bubble shown again over it; nothing where it is nowhere. */
        fun showBubble(content: String)

        /** Whether the menu opened: false with no room, or a key the scene drawn last has not. */
        fun showEditMenu(password: Boolean, down: Boolean): Boolean
        fun showInputMethodMenu(down: Boolean): Boolean

        /** A key the scene drawn last has not has no place for a menu. */
        val placed: Boolean

        /** Its long press's first ([first]) typed, or the key's own swipe where it is [SwipeFirst.Kind.BuiltIn]. */
        fun typeFirst(first: F)
    }

    /** Its bubble names 滑选 till the lift, wherever the finger drifts up or down. */
    private var selecting: KeyRef? = null

    // worked out once a touch: its preview is asked on every move. Shift can change under it from another
    // finger: the swipe types the case its touch began in, as its preview showed it
    private class Reach<F>(val def: SwipeKey, val key: KeySwipe.Key, val first: F)

    private val reaches = HashMap<KeyRef, Reach<F>>()

    fun began(ref: KeyRef) {
        reaches.remove(ref)
        bubbleGone.remove(ref)
    }

    // the keys whose bubble went with their tap ([KeyGesture.Event.tapGone]): a finger on each
    private val bubbleGone = mutableSetOf<KeyRef>()

    /**
     * A move's, for the bubble over [key]: gone while its lift would type nothing, back with a swipe step reached
     * after. Not under a long press's popup, which the finger roams and the dismiss would take too.
     */
    fun bubble(key: Target<F>, event: KeyGesture.Event, alternative: String, content: String, longPopup: LongPopup) {
        val gone = key.ref in bubbleGone
        when {
            gone && (longPopup.shown || event.tapGone) -> Unit
            event.tapGone && !longPopup.shown -> {
                bubbleGone += key.ref
                port.dismiss(key.ref)
            }
            else -> {
                if (gone) {
                    bubbleGone -= key.ref
                    key.showBubble(content)
                }
                preview(key, event.totalY, alternative, content)
            }
        }
    }

    /** Its bubble goes with the last finger on the key: another still down types from it. */
    fun bubbleLifted(key: KeyRef, event: KeyGesture.Event) {
        if (event.lastFinger) port.dismiss(key)
    }

    private fun reach(key: Target<F>): Reach<F> = reaches[key.ref]?.takeIf { it.def === key.key }
        ?: key.first().let { Reach(key.key, swipeKey(key.key, it), it) }.also { reaches[key.ref] = it }

    /** A key of no name (注音九键's ˉ): its built-in swipe the way the slots' orientation puts a long press's first. */
    private fun swipeKey(def: SwipeKey, first: SwipeFirst): KeySwipe.Key {
        val hasFirst = when (first.kind) {
            SwipeFirst.Kind.BuiltIn -> def.ownSwipe
            SwipeFirst.Kind.None -> false
            SwipeFirst.Kind.Output -> true
        }
        val slots = port.slots
        val name = def.shortcut ?: return KeySwipe.Key.unnamed(slots.orientation, hasFirst)
        val key = KeyId.of(name).name
        return KeySwipe.Key(tapsOnNothing(key), slots.resolve(key, up = true), slots.resolve(key, up = false), hasFirst)
    }

    /** [KeySwipe.ownWays] of [def]'s key: the ways a stroke drawn on it gives way to. */
    fun ownWays(def: SwipeKey?): KeySwipe.Ways =
        def?.shortcut?.let { KeySwipe.ownWays(port.slots, KeyId.of(it).name, port.ways) } ?: KeySwipe.Ways.None

    private fun preview(key: Target<F>, totalY: Int, alternative: String, content: String) {
        val preview = if (selecting == key.ref) SWIPE_SELECT else KeySwipe.preview(reach(key).key, port.ways, totalY, port.inPasswordField, calendar)
        when (preview) {
            KeySwipe.Preview.Symbol -> reach(key).first.let {
                port.previewUpdate(key.ref, it.preview(alternative), shown = it.kind == SwipeFirst.Kind.Output)
            }
            is KeySwipe.Preview.Shortcut -> port.previewUpdate(key.ref, shortcutLabel(preview.shortcut), words = true)
            KeySwipe.Preview.Own -> port.previewUpdate(key.ref, content)
        }
    }

    private fun shortcutLabel(shortcut: KeyShortcut): String = when (shortcut) {
        is KeyShortcut.Command -> port.commandLabel(shortcut.command)
        // the clock read only for variables: this runs each Move
        is KeyShortcut.Text -> if (shortcut.variables) shortcut.typed(calendar()) else shortcut.text
        KeyShortcut.None -> ""
    }

    /** Sets [gesture] up for [def]'s swipes; whether it has any to take its touch ([touched]). */
    fun attach(gesture: Gesture, def: SwipeKey): Boolean {
        // with or without its swipes: a tap rolled off toward the next key still types
        gesture.cancelDistanceKeys = if (def.shortcut?.let { tapsOnNothing(KeyId.of(it).name) } == true) TAP_REACH_KEYS else 0f
        gesture.swipesOff = { port.ways.allOff }
        if (!def.ownSwipe && def.shortcut == null) return false
        gesture.swipeEnabled = true
        gesture.swipeThresholdY = threshold
        if (!def.bothWays) gesture.swipeThresholdX = disabledThreshold
        gesture.axisLock = def.bothWays
        return true
    }

    /** The swipe state of a key [attach] took, kept across its touches. */
    class Held {
        internal var menu = false
        internal var select = false
        internal val steps = SwipeSteps()
        internal val lines = CrossSteps()
    }

    /** An attached key's gesture; true where the swipe took it. None after its long press showed a popup ([longPopup]). */
    fun touched(key: Target<F>, event: KeyGesture.Event, held: Held, longPopup: LongPopup): Boolean = when (event.type) {
        GestureType.Down -> {
            began(key.ref)
            held.menu = false
            // a touch taken without an Up (BaseKeyboard's cancel) may have left 滑选 on
            selectLifted(key.ref, held)
            longPopup.shown = false
            false
        }
        GestureType.Move -> when {
            held.menu || held.select -> moved(key.ref, event, held)
            longPopup.shown || event.countY == 0 || event.totalY - event.countY != 0 -> false
            else -> swipeReached(key, event, held)
        }
        GestureType.Up -> when {
            held.menu -> menuLifted(key.ref, event, held)
            held.select -> selectLifted(key.ref, held)
            else -> lifted(key, event, longPopup.shown)
        }
    }

    // one that types a character, ，。 too, on every keyboard
    private fun tapsOnNothing(key: String) = SwipeSlots.typesAChar(key)

    // no cursor moved under the menu either
    private fun moved(key: KeyRef, event: KeyGesture.Event, held: Held): Boolean {
        if (held.menu) {
            port.popupChangeFocus(key, event.x, event.y)
            return true
        }
        val n = held.steps.step(event.x, selectThreshold)
        // once a sideways step was taken, so the swipe that reached 滑选 moves no line
        val lines = port.lines(held.lines.step(event.y, n, lineStep))
        if (n != 0 || lines.isNotEmpty()) port.swipeSelect(n, lines)
        return true
    }

    // let go over nothing (a greyed cell, back down on the key): the menu gone, no tap
    private fun menuLifted(key: KeyRef, event: KeyGesture.Event, held: Held): Boolean {
        held.menu = false
        if (!port.popupTrigger(key, event.cancelled)) port.dismiss(key)
        return true
    }

    // cancelled or not: nothing run, no tap
    private fun selectLifted(key: KeyRef, held: Held): Boolean {
        if (held.select) port.endSwipeSelect()
        held.select = false
        if (selecting == key) selecting = null
        return true
    }

    // a buzz where it reaches anything
    private fun swipeReached(key: Target<F>, event: KeyGesture.Event, held: Held): Boolean {
        val preview = KeySwipe.preview(reach(key).key, port.ways, event.totalY, port.inPasswordField, calendar)
        if (preview == KeySwipe.Preview.Own) return false
        val menu = preview == EDIT_MENU || preview == INPUT_METHOD_MENU
        // a key the scene drawn last has not: nothing opens, so nothing felt
        if (menu && !key.placed) return false
        // a menu's once it opened
        if (!menu) key.buzz()
        if (preview == SWIPE_SELECT) {
            held.select = true
            selecting = key.ref
            held.steps.start(event.x)
            held.lines.reset()
            port.beginSwipeSelect()
            return true
        }
        if (!menu) return false
        val down = event.totalY > 0
        val shown = if (preview == EDIT_MENU) key.showEditMenu(port.inPasswordField, down) else key.showInputMethodMenu(down)
        // no room nor scene for it: as with no bounds, the lift runs the swipe's command (the input methods' picker)
        if (!shown) return false
        key.buzz()
        // where it opened is where back up is measured from: a flick back onto the key is the first move after
        if (down) port.popupChangeFocus(key.ref, event.x, event.y)
        held.menu = true
        return true
    }

    private fun lifted(key: Target<F>, event: KeyGesture.Event, longPopup: Boolean): Boolean {
        val outcome = KeySwipe.decide(reach(key).key, port.ways, event.totalY, event.swipedY, event.consumed || longPopup, event.cancelled, port.inPasswordField, calendar)
        return when (outcome) {
            KeySwipe.Outcome.Symbol -> {
                key.typeFirst(reach(key).first)
                // consumed when it types nothing too, or a swipe that stayed on the key would type it as a tap
                true
            }
            KeySwipe.Outcome.Tap -> {
                // one that left the key is no click to its touch; consumed, so one on it clicks once
                key.click()
                true
            }
            KeySwipe.Outcome.Cancel -> true
            is KeySwipe.Outcome.Shortcut -> {
                port.runShortcut(outcome.shortcut)
                true
            }
            KeySwipe.Outcome.None -> false
        }
    }

    private companion object {
        // a key away: taps rolled toward the next key were logged at 0.72 at most
        const val TAP_REACH_KEYS = 1f
        val SWIPE_SELECT = KeySwipe.Preview.Shortcut(KeyShortcut.Command(KeyCommand.SwipeSelect))
        val EDIT_MENU = KeySwipe.Preview.Shortcut(KeyShortcut.Command(KeyCommand.EditMenu))
        val INPUT_METHOD_MENU = KeySwipe.Preview.Shortcut(KeyShortcut.Command(KeyCommand.ChooseInputMethod))
    }
}
