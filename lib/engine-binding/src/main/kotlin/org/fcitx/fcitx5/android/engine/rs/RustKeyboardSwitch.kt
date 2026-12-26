/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.input.editing.NumberKind
import org.fcitx.fcitx5.android.input.keyboard.AutoCaps
import org.fcitx.fcitx5.android.input.keyboard.AutoCaps.Caps
import org.fcitx.fcitx5.android.input.keyboard.CustomChoice
import org.fcitx.fcitx5.android.input.keyboard.LayoutSwitchPolicy.Outcome
import org.fcitx.fcitx5.android.input.keyboard.LayoutSwitchPolicy.Target
import org.fcitx.fcitx5.android.input.keyboard.NumberPad
import org.fcitx.fcitx5.android.input.keyboard.StickyNumbers
import org.fcitx.fcitx5.android.input.keyboard.StickyNumbers.Mode
import org.fcitx.fcitx5.android.input.voice.VoiceCommit

// Each of these is kept by the board crate's of its name ([KeyPolicyDoor]); main thread only. The ops are
// policy_door.rs's.

private fun Packed.target(target: Target) = when (target) {
    is Target.Keyboard -> number(0).text(target.name)
    Target.Unchanged -> number(1)
    Target.SymbolPicker -> number(2)
}

private fun Packed.Reader.target(): Target = when (number()) {
    0 -> Target.Keyboard(text()!!)
    1 -> Target.Unchanged
    else -> Target.SymbolPicker
}

private fun Packed.field(field: VoiceCommit.Field) =
    text(field.packageName).number(field.fieldId).number(field.inputType).text(field.fieldName).text(field.hintText)

/** Which keyboard shows as layouts switch, the letters' being the input method's: the board's `layout_switch`; switches nowhere where the library did not load. */
class RustLettersLayout(keyboards: Set<String>, text: String, symbolPicker: String) {
    private val kept = KeyPolicyDoor.Kept(0) { texts(keyboards).text(text).text(symbolPicker) }

    var letters = text
        private set

    fun switchTo(requested: String, lastSymbol: String, current: String, remember: Boolean): Outcome =
        kept.call(0) { text(requested).text(lastSymbol).text(current).flag(remember) }?.run { Outcome(target(), text()) } ?: Outcome(Target.Unchanged, null)

    /** The layout to show now; null leaves [current], the new letters waiting for the switch back where it is not the letters. */
    fun inputMethodChanged(layout: String, current: String): String? = kept.call(1) { text(layout).text(current) }?.run {
        letters = text()!!
        text()
    }
}

class RustFieldPad {
    private val kept = KeyPolicyDoor.Kept(1)

    var field: NumberPad? = null

    /** Null: the app's. */
    var numbers: CustomChoice? = null

    fun known(current: String): String = kept.call(0) { text(current) }?.text() ?: current

    fun shown(target: Target, current: String): Target = kept.call(1) {
        flag(field != null).custom(numbers)
        target(target)
        text(current)
    }?.target() ?: target
}

/** [StickyNumbers]; none kept where the library did not load. */
class RustStickyNumbers {
    private val kept = KeyPolicyDoor.Kept(2)

    var mode = Mode.Off
        private set

    val locked: Boolean get() = mode == Mode.Locked

    private fun told(op: Int, values: Packed.() -> Unit = {}): Boolean = kept.call(op, values)?.run {
        mode = Mode.entries[number()]
        flag()
    } == true

    fun fieldStarted(plain: Boolean, number: NumberKind?, field: VoiceCommit.Field, identical: Boolean, restarting: Boolean): Boolean =
        told(0) { flag(plain).flag(number != null).field(field).flag(identical).flag(restarting) }

    fun shown(isNumberPad: Boolean, byUser: Boolean) {
        told(1) { flag(isNumberPad).flag(byUser) }
    }

    fun hidden() {
        told(2)
    }

    fun toggleLock() {
        told(3)
    }
}

/** Each field its own where the library did not load. */
class RustFieldTrack {
    private val kept = KeyPolicyDoor.Kept(3)

    fun started(field: VoiceCommit.Field, identical: Boolean, restarting: Boolean): Boolean =
        kept.call(0) { field(field).flag(identical).flag(restarting) }?.flag() == true
}

/**
 * The board's `MultiTap`, 连按 on the nine keys: a key pressed again within [timeout] ms (0: off) is its next letter,
 * round again; the times are the touches'. Off where the library did not load.
 */
class RustMultiTap(timeout: Long) {
    private val kept = KeyPolicyDoor.Kept(4) { number(timeout) }

    /** Set by whoever commits it: the next press takes back this, not the letter mapped anew (1's marks remap after a commit). */
    var typed: String = ""

    /** 1's marks as the run's first press had them, kept for the run (半角 after a digit would make it , then 。). */
    var marks: List<String> = emptyList()

    private fun afresh() {
        typed = ""
        marks = emptyList()
    }

    /** Null: the key, any of its letters; else the letter replacing the last press. */
    fun press(key: Char, letters: String, time: Long): Char? = kept.call(0) { number(key.code).text(letters).number(time) }?.run {
        if (flag()) afresh()
        text()?.single()
    }

    fun peek(key: Char, letters: String, time: Long): Char? = kept.call(1) { number(key.code).text(letters).number(time) }?.text()?.single()

    /** The next press is a key of its own. */
    fun reset() {
        kept.call(2)
        afresh()
    }
}

/** Never on where the library did not load. */
class RustNineKeyShift {
    private val kept = KeyPolicyDoor.Kept(5)

    var caps = Caps.NONE
        private set

    val upper: Boolean get() = caps != Caps.NONE

    private fun told(op: Int, flag: Boolean = false): Boolean = kept.call(op) { flag(flag) }?.run {
        caps = Caps.entries[number()]
        flag()
    } == true

    fun pressed(lock: Boolean) {
        told(0, lock)
    }

    fun auto(wants: Boolean): Boolean = told(1, wants)

    fun typed(): Boolean = told(2)

    fun reset() {
        told(3)
    }
}

/** [AutoCaps]; Shift left as it is where the library did not load. */
class RustAutoCaps {
    private val kept = KeyPolicyDoor.Kept(6)

    fun next(current: Caps, wants: Boolean): Caps = kept.call(0) { number(current.ordinal).flag(wants) }?.let { Caps.entries[it.number()] } ?: current

    fun changed() {
        kept.call(1)
    }
}
