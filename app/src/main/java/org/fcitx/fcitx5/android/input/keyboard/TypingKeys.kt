/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import org.fcitx.fcitx5.android.core.KeyStates
import org.fcitx.fcitx5.android.core.KeySym
import org.fcitx.fcitx5.android.core.UNICODE
import org.fcitx.fcitx5.android.engine.pinyin.KeyBoxes
import org.fcitx.fcitx5.android.engine.pinyin.Touch
import org.fcitx.fcitx5.android.engine.rs.RustLetterBoard
import org.fcitx.fcitx5.android.input.keyboard.canvas.KeyboardCanvasView
import org.fcitx.fcitx5.android.input.scene.KeyRef
import org.fcitx.fcitx5.android.scene.KeyNode
import kotlin.math.roundToInt

internal interface TypingKeys {
    fun typingKeys(): List<TypingKey>
}

/** What a tap on [key] is filed by; read by where down it it fell if [stacked]: its layout puts its letters one over another. */
data class TypingKey(val char: Char, val key: KeyRef, val stacked: Boolean = false)

internal fun RustLetterBoard.typingKeys(nodes: List<KeyNode>): List<TypingKey> =
    typing(nodes).map { TypingKey(it.char, KeyRef(it.node.id, it.node.copy == 1), it.stacked) }

/** As the keyboard sends it: a key of the engine's by its code, a digit or ' as a hardware keyboard's. */
internal fun RustLetterBoard.Sent.action(touch: Touch? = null): KeyAction = when (this) {
    is RustLetterBoard.Sent.Commit -> KeyAction.CommitAction(text, replacing = replacing)
    is RustLetterBoard.Sent.Key ->
        if (code < ASCII_END) KeyAction.HostKeyAction(code.toChar().toString()) else KeyAction.SymAction(KeySym(UNICODE + code), KeyStates.Virtual, touch)
}

private const val ASCII_END = 0x80

/** As it is where no place is known, and on a keyboard none of whose taps carry it. */
internal fun withTouch(action: KeyAction, k: KeyHandle, typing: TypingKeys?, density: Float, canvas: KeyboardCanvasView?): KeyAction {
    val at = k.keyGesture.fellAt
    val down = k.keyGesture.fellDown
    // nothing to measure, the keys not even asked for
    val types = action is KeyAction.HostKeyAction || action is KeyAction.SymAction
    val measured = types && !at.isNaN() && !down.isNaN()
    if (typing == null || canvas == null || !measured) return action
    val keys = typing.typingKeys()
    val typed = keys.associate { it.key to it.char }
    if (k.ref !in typed) return action
    // one pass over the keys drawn, not each key's cell searched for
    val boxes = ArrayList<Pair<Char, KeyBoxes.Box>>(typed.size)
    var hitBox = -1
    for (node in canvas.shownKeys) {
        val ref = KeyRef(node.id, node.copy != 0)
        val ch = typed[ref] ?: continue
        if (ref == k.ref && hitBox < 0) hitBox = boxes.size
        // in whole pixels, as the cells drawn are
        val r = node.bounds
        boxes += ch to KeyBoxes.Box(r.left.roundToInt() / density, r.top.roundToInt() / density, r.right.roundToInt() / density, r.bottom.roundToInt() / density)
    }
    val box = boxes.getOrNull(hitBox)?.second
    val placed = box?.let { KeyBoxes.touch(boxes, hitBox, it.left + at * it.w, it.top + down * it.h) } ?: return action
    // placed down the stacked letters, as a tap on it is sent
    val stacked = keys.filter { it.stacked }.mapTo(HashSet()) { it.char }
    val touch = if (stacked.isEmpty()) placed else placed.copy(
        near = placed.near.map { n -> if (n.char in stacked) n.copy(stacked = true) else n }, stacked = boxes[hitBox].first in stacked,
    )
    return when (action) {
        is KeyAction.HostKeyAction -> action.copy(touch = touch)
        is KeyAction.SymAction -> action.copy(touch = touch)
        else -> action
    }
}
