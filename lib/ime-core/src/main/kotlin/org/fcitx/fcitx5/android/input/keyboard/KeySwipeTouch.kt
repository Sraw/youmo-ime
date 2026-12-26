/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import org.fcitx.fcitx5.android.input.keys.LiveText
import org.fcitx.fcitx5.android.input.scene.KeyRef
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.input.shortcut.KeyShortcut
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlots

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

    /** Where [preview] is filled in from variables. */
    val live: LiveText? get() = null

    /** The bubble's: [alternative], the key's own swipe's. */
    fun preview(alternative: String): String
}

/** A key's swipes and its bubble while a finger is on it: what they ask of the keyboard ([Port]) and the key ([Target]). */
object KeySwipeTouch {
    /** What a key's swipes set of its gesture ([attach]). */
    interface Gesture {
        var swipeEnabled: Boolean
        var swipeThresholdX: Float
        var swipeThresholdY: Float

        /** A key swiped sideways and up. */
        var axisLock: Boolean

        /** A finger this many keys past where a swipe began calls it off. */
        var cancelDistanceKeys: Float

        /** Asked at each down: the setting is live. */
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
        fun previewUpdate(key: KeyRef, content: String, words: Boolean = false, shown: Boolean = false, live: LiveText? = null)
        fun dismiss(key: KeyRef)
        fun popupChangeFocus(key: KeyRef, x: Float, y: Float): Boolean
        fun popupTrigger(key: KeyRef, cancelled: Boolean): Boolean
    }

    /** The key's side. [F]: the platform's own [SwipeFirst], handed back to [typeFirst] as [first] gave it. */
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
}
