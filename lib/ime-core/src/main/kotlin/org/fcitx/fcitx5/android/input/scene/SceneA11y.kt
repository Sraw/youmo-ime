/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.scene

/**
 * All from the scene's key; [resourceName] the old view's id (null for a letter); [alt] the corner, an extra not read out;
 * [longClick] what holding it does where that has words (the number pad's 返回 locks), else null.
 */
data class KeySpeech(
    val text: String,
    val description: String,
    val resourceName: String?,
    val state: String?,
    val alt: String?,
    val id: String,
    val enabled: Boolean,
    val longClick: String? = null,
)

/** A drawn key's node: [bounds] left, top, right and bottom in the keyboard's pixels; nothing offered of a disabled one is done. */
class KeyA11y(val said: KeySpeech, val bounds: IntArray, val enabled: Boolean, val clickable: Boolean, val longClickable: Boolean) {
    val clicks: Boolean get() = enabled && clickable
    val longClicks: Boolean get() = enabled && longClickable
}

/** A popup's node, [key] its place among the scene's keys: [bounds] in its view's pixels, [selected] the one in focus, [image] an icon, not words. */
class PopupA11y(val key: Int, val words: String, val text: String, val bounds: IntArray, val selected: Boolean, val enabled: Boolean, val image: Boolean)

/** What a screen reader finds on a drawn keyboard or popup: a node a key, its box, its words, what it does. */
object SceneA11y {
    /** UAT's (Dumper's `alt`); TalkBack reads no extras. */
    const val EXTRA_ALT = "youmo.alt"

    /** What UAT and tests find a key by (Dumper's `key`). */
    const val EXTRA_KEY = "youmo.key"

    /** The old key views' class, for which TalkBack says no role ("button"), so keys read as they did. */
    const val CLASS_NAME = "android.widget.FrameLayout"

    /** As the views' state descriptions were (TextKeyboard, T9Keyboard). */
    const val SHIFT_ONCE = "a11y_state_shift_once"
    const val CAPS_LOCK = "a11y_state_caps_lock"

    /** A key held to lock (`long-press="panel-lock"`) while locked. */
    const val LOCKED = "a11y_state_locked"

    /** What the keyboard has of a drawn key. */
    class Taps(val enabled: Boolean, val longClickable: Boolean)

    /** The nodes whose state changed, and those whose words did. */
    class Changes(val states: List<Int>, val words: List<Int>)
}
