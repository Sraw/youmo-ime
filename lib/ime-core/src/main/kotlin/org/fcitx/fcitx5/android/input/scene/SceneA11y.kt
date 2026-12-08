/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.scene

import org.fcitx.fcitx5.android.scene.Box
import org.fcitx.fcitx5.android.scene.KeyNode
import org.fcitx.fcitx5.android.scene.KeyState
import org.fcitx.fcitx5.android.scene.Op
import org.fcitx.fcitx5.android.scene.Scene
import kotlin.math.roundToInt
import org.fcitx.fcitx5.android.scene.rules.KeyNames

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
    private val RESOURCE = Regex("a11y_[a-z0-9_]+")

    // the keys said with their state in their words ([onOrOff])
    private val TOGGLES = setOf("lock")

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

    private const val LOCK_SAID = "a11y_key_panel_lock"

    /** Where the layout names an app string (`a11y_key_shift`), that string, else [label]; nothing at all, the label. */
    fun spoken(a11y: String, label: String?, string: (String) -> String?): String = when {
        RESOURCE.matches(a11y) -> string(a11y) ?: label ?: a11y
        a11y.isEmpty() -> label.orEmpty()
        else -> a11y
    }

    /** Shift's once or locked, a key held to lock's locked; null for none and for every other key (a press is no state to tell). */
    fun state(role: String?, states: Set<KeyState>, longPress: String? = null): String? = when {
        longPress == KeyNames.PANEL_LOCK && KeyState.Locked in states -> LOCKED
        role != "shift" -> null
        KeyState.Locked in states -> CAPS_LOCK
        KeyState.Shifted in states -> SHIFT_ONCE
        else -> null
    }

    // what holding a lock key does (锁定 / 解锁), in its board's words; none, the plain long click
    private fun longClick(key: KeyNode, string: (String) -> String?): String? =
        if (key.actions["long-press"] != KeyNames.PANEL_LOCK) null
        else string(LOCK_SAID + if (KeyState.Locked in key.states) "_on" else "_off")

    /** A toggle's (the symbol panel's lock) a11y with its state, as the views said it (`_on`/`_off`); a non-resource name as is. */
    private fun onOrOff(key: KeyNode): String = when {
        key.role !in TOGGLES || !RESOURCE.matches(key.a11y) -> key.a11y
        KeyState.On in key.states || KeyState.Locked in key.states -> key.a11y + "_on"
        else -> key.a11y + "_off"
    }

    fun of(key: KeyNode, string: (String) -> String?): KeySpeech = of(key, null, string)

    /** Its resource name may be its board's ([KeyNames.BOARD_RESOURCES]). */
    fun of(key: KeyNode, board: String?, string: (String) -> String?): KeySpeech = KeySpeech(
        text = key.label.orEmpty(),
        description = spoken(onOrOff(key), key.label, string),
        resourceName = board?.let { KeyNames.BOARD_RESOURCES["$it/${key.id}"] } ?: key.role?.let(KeyNames.RESOURCES::get),
        state = state(key.role, key.states, key.actions["long-press"])?.let { string(it) ?: it },
        alt = key.alt?.takeIf { it.isNotEmpty() },
        id = key.id,
        enabled = KeyState.Disabled !in key.states,
        longClick = longClick(key, string),
    )

    /** What the keyboard has of a drawn key. */
    class Taps(val enabled: Boolean, val longClickable: Boolean)

    /** [taps] null: a key that does nothing. */
    fun node(key: KeyNode, board: String?, taps: Taps?, string: (String) -> String?): KeyA11y {
        val said = of(key, board, string)
        return KeyA11y(said, rounded(key.bounds), said.enabled && taps?.enabled != false, taps != null, taps?.longClickable == true)
    }

    private fun rounded(b: Box) = intArrayOf(b.left.roundToInt(), b.top.roundToInt(), b.right.roundToInt(), b.bottom.roundToInt())

    /** The place among [scene]'s keys of the one under the finger, its node's number; -1 for none. */
    fun at(scene: Scene, x: Double, y: Double): Int = scene.keyAt(x, y)?.let(scene.keys::indexOf) ?: -1

    /** What was told of a key, to tell a change once its scene is made again. */
    class Told(val id: String, val copy: Int, val state: String?, val description: String)

    /** The nodes whose state changed, and those whose words did. */
    class Changes(val states: List<Int>, val words: List<Int>)

    /** A key new to the keyboard is neither. */
    fun changed(was: List<Told>, now: List<Told>): Changes {
        val states = ArrayList<Int>()
        val words = ArrayList<Int>()
        now.forEachIndexed { i, n ->
            // in its old place but for a new layout
            val w = was.getOrNull(i)?.takeIf { it.of(n) } ?: was.firstOrNull { it.of(n) } ?: return@forEachIndexed
            if (w.state != n.state) states += i
            if (w.description != n.description) words += i
        }
        return Changes(states, words)
    }

    private fun Told.of(other: Told) = id == other.id && copy == other.copy

    /** Every key that has words; [left] and [top]: the room round the scene. No click: picked as the finger lifts. */
    fun popupNodes(scene: Scene, left: Int, top: Int): List<PopupA11y> = scene.keys.mapIndexedNotNull { i, k ->
        if (k.a11y.isEmpty()) return@mapIndexedNotNull null
        val b = rounded(k.bounds)
        PopupA11y(
            i, k.a11y, k.label.orEmpty(), intArrayOf(b[0] + left, b[1] + top, b[2] + left, b[3] + top),
            KeyState.Selected in k.states, KeyState.Disabled !in k.states, k.ops(false).any { it is Op.Icon },
        )
    }

    /** The popup key with words under the finger; -1 for none. */
    fun popupAt(scene: Scene, left: Int, top: Int, x: Double, y: Double): Int =
        scene.keys.indexOfFirst { it.a11y.isNotEmpty() && it.bounds.contains(x - left, y - top) }
}
