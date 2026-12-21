/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.handwriting

import org.fcitx.fcitx5.android.core.FcitxKeyMapping
import org.fcitx.fcitx5.android.engine.handwriting.InkReading
import org.fcitx.fcitx5.android.input.keyboard.KeyAction

/**
 * A key pressed while a stroke is read goes in after its reading, and not at all if another input started
 * meanwhile. Backspace takes the pad's last stroke back while it has one; a key for the engine commits the piece.
 */
class InkKeys(
    private val recognition: HandwritingRecognition,
    private val pad: Pad,
    private val deliver: (InkReading, piece: Int) -> Unit,
) {

    interface Pad {
        val pad: InkPad
        fun undo(): Boolean
        fun next()
    }

    // those before were another input's
    private var since = pad.pad.piece

    fun restart() {
        pad.next()
        since = pad.pad.piece
        recognition.goneOff()
    }

    // the piece last delivered, and its reading
    private var offered = NONE
    private var offeredReading: InkReading? = null

    private fun numbered(piece: Int) = recognition.numbered(piece)

    /**
     * A piece that goes on under a new number: the engine is to take back the reading of [was] before its focus out
     * would put it in, and be given [reading] (null: none was given) again as [now].
     */
    class GoesOn(val was: Int, val now: Int, val reading: InkReading?)

    /**
     * The same field's input restarting, before the engine's focus out, which puts in what it was given and ends the
     * piece's number: the ink stays and goes on as another piece. Null with no stroke finished, which nothing ends.
     */
    fun restartSameField(): GoesOn? {
        if (pad.pad.finished.isEmpty()) return null
        val piece = pad.pad.piece
        pad.pad.renumber()
        recognition.goesOn(piece, pad.pad.piece)
        val reading = offeredReading.takeIf { offered == piece }
        if (reading != null) offered = pad.pad.piece
        return GoesOn(piece, pad.pad.piece, reading)
    }

    fun read(read: InkPad.Read) {
        recognition.read(read) { reading ->
            if (read.piece >= since) {
                offered = numbered(read.piece)
                offeredReading = reading
                deliver(reading, offered)
            }
        }
    }

    /** Dropped if another input started, or [attached] says the keyboard is gone: it was not typed for that one. */
    fun onAction(attached: () -> Boolean, act: () -> Unit) {
        if (recognition.busy) {
            val at = since
            // strokes drawn while it waited (a tap's dot taken back and the stroke after) are not the piece it commits
            val pressed = pad.pad.piece.takeIf { pad.pad.finished.isNotEmpty() } ?: NONE
            val strokes = pad.pad.finished.size
            recognition.afterReads {
                if (!attached() || at != since) return@afterReads
                commits = numbered(pressed)
                commitsStrokes = strokes
                try {
                    act()
                } finally {
                    commits = null
                }
            }
        } else {
            act()
        }
    }

    // [NONE]: none; null, now
    private var commits: Int? = null

    private var commitsStrokes = 0

    /**
     * Decided in its turn: behind a held key, the strokes it would take back are of the piece that key commits.
     * A key for the engine wipes its strokes now, not once the engine's end comes back, else a backspace right
     * behind takes back a stroke of what is committed. A held backspace goes to the engine where the pad had none.
     */
    fun took(action: KeyAction): Boolean {
        // the host does not see the strokes: something typed as its hold begins
        if (action is KeyAction.BackspaceDownAction) {
            if (pad.pad.finished.isNotEmpty()) action.hold.taken()
            return false
        }
        if (action is KeyAction.SymAction && action.sym.sym == FcitxKeyMapping.FcitxKey_BackSpace) {
            val held = commits
            when {
                // as pressed: not one drawn while it waited
                held == null || held == NONE -> if (held == null && pad.undo()) return taken(action)
                held == pad.pad.piece && pad.pad.finished.size > commitsStrokes -> return taken(action)
                held == pad.pad.piece && pad.undo() -> return taken(action)
            }
        }
        val wipes = commits?.let { it == pad.pad.piece } ?: pad.pad.finished.isNotEmpty()
        if ((action is KeyAction.SymAction || action is KeyAction.HostKeyAction) && wipes) pad.next()
        return false
    }

    // something was typed as its hold began, which stops short of the field for it
    private fun taken(action: KeyAction.SymAction): Boolean {
        action.hold?.taken()
        return true
    }

    private companion object {
        const val NONE = Int.MIN_VALUE
    }
}
