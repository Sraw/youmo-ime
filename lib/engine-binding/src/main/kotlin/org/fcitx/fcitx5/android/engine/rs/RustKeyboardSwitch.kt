/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.input.editing.NumberKind
import org.fcitx.fcitx5.android.input.keyboard.AutoCaps
import org.fcitx.fcitx5.android.input.keyboard.AutoCaps.Caps
import org.fcitx.fcitx5.android.input.keyboard.CustomChoice
import org.fcitx.fcitx5.android.input.keyboard.FieldPad
import org.fcitx.fcitx5.android.input.keyboard.FieldTrack
import org.fcitx.fcitx5.android.input.keyboard.LayoutSwitchPolicy.Outcome
import org.fcitx.fcitx5.android.input.keyboard.LayoutSwitchPolicy.Target
import org.fcitx.fcitx5.android.input.keyboard.LettersLayout
import org.fcitx.fcitx5.android.input.keyboard.MultiTap
import org.fcitx.fcitx5.android.input.keyboard.NineKeyShift
import org.fcitx.fcitx5.android.input.keyboard.NumberPad
import org.fcitx.fcitx5.android.input.keyboard.StickyNumbers
import org.fcitx.fcitx5.android.input.keyboard.StickyNumbers.Mode
import org.fcitx.fcitx5.android.input.voice.VoiceCommit

// Each of these is kept by the board crate's of its name ([KeyPolicyDoor]), as ime-core's; main thread only. The ops are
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

/** [LettersLayout]; switches nowhere where the library did not load. */
class RustLettersLayout(keyboards: Set<String>, text: String, symbolPicker: String) {
    private val kept = KeyPolicyDoor.Kept(0) { texts(keyboards).text(text).text(symbolPicker) }

    var letters = text
        private set

    /** [LettersLayout.switchTo]. */
    fun switchTo(requested: String, lastSymbol: String, current: String, remember: Boolean): Outcome =
        kept.call(0) { text(requested).text(lastSymbol).text(current).flag(remember) }?.run { Outcome(target(), text()) } ?: Outcome(Target.Unchanged, null)

    /** [LettersLayout.inputMethodChanged]. */
    fun inputMethodChanged(layout: String, current: String): String? = kept.call(1) { text(layout).text(current) }?.run {
        letters = text()!!
        text()
    }
}

/** [FieldPad]. */
class RustFieldPad {
    private val kept = KeyPolicyDoor.Kept(1)

    var field: NumberPad? = null

    /** Null: the app's. */
    var numbers: CustomChoice? = null

    /** [FieldPad.known]. */
    fun known(current: String): String = kept.call(0) { text(current) }?.text() ?: current

    /** [FieldPad.shown]. */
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

    /** [StickyNumbers.fieldStarted]. */
    fun fieldStarted(plain: Boolean, number: NumberKind?, field: VoiceCommit.Field, identical: Boolean, restarting: Boolean): Boolean =
        told(0) { flag(plain).flag(number != null).field(field).flag(identical).flag(restarting) }

    /** [StickyNumbers.shown]. */
    fun shown(isNumberPad: Boolean, byUser: Boolean) {
        told(1) { flag(isNumberPad).flag(byUser) }
    }

    /** [StickyNumbers.hidden]. */
    fun hidden() {
        told(2)
    }

    /** [StickyNumbers.toggleLock]. */
    fun toggleLock() {
        told(3)
    }
}

/** [FieldTrack]; each field its own where the library did not load. */
class RustFieldTrack {
    private val kept = KeyPolicyDoor.Kept(3)

    /** [FieldTrack.started]. */
    fun started(field: VoiceCommit.Field, identical: Boolean, restarting: Boolean): Boolean =
        kept.call(0) { field(field).flag(identical).flag(restarting) }?.flag() == true
}

/** [MultiTap]; off where the library did not load. */
class RustMultiTap(timeout: Long) {
    private val kept = KeyPolicyDoor.Kept(4) { number(timeout) }

    /** [MultiTap.typed]. */
    var typed: String = ""

    /** [MultiTap.marks]. */
    var marks: Map<String, String> = emptyMap()

    private fun afresh() {
        typed = ""
        marks = emptyMap()
    }

    /** [MultiTap.press]. */
    fun press(key: Char, letters: String, time: Long): Char? = kept.call(0) { number(key.code).text(letters).number(time) }?.run {
        if (flag()) afresh()
        text()?.single()
    }

    /** [MultiTap.peek]. */
    fun peek(key: Char, letters: String, time: Long): Char? = kept.call(1) { number(key.code).text(letters).number(time) }?.text()?.single()

    /** [MultiTap.reset]. */
    fun reset() {
        kept.call(2)
        afresh()
    }
}

/** [NineKeyShift]; never on where the library did not load. */
class RustNineKeyShift {
    private val kept = KeyPolicyDoor.Kept(5)

    var caps = Caps.NONE
        private set

    val upper: Boolean get() = caps != Caps.NONE

    private fun told(op: Int, flag: Boolean = false): Boolean = kept.call(op) { flag(flag) }?.run {
        caps = Caps.entries[number()]
        flag()
    } == true

    /** [NineKeyShift.pressed]. */
    fun pressed(lock: Boolean) {
        told(0, lock)
    }

    /** [NineKeyShift.auto]. */
    fun auto(wants: Boolean): Boolean = told(1, wants)

    /** [NineKeyShift.typed]. */
    fun typed(): Boolean = told(2)

    /** [NineKeyShift.reset]. */
    fun reset() {
        told(3)
    }
}

/** [AutoCaps]; Shift left as it is where the library did not load. */
class RustAutoCaps {
    private val kept = KeyPolicyDoor.Kept(6)

    /** [AutoCaps.next]. */
    fun next(current: Caps, wants: Boolean): Caps = kept.call(0) { number(current.ordinal).flag(wants) }?.let { Caps.entries[it.number()] } ?: current

    /** [AutoCaps.changed]. */
    fun changed() {
        kept.call(1)
    }
}
