/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.input.bar.Calculation
import org.fcitx.fcitx5.android.input.bar.CalculationOffer
import org.fcitx.fcitx5.android.input.bar.ClipboardHint
import org.fcitx.fcitx5.android.input.bar.ExpandButtonStateMachine
import org.fcitx.fcitx5.android.input.bar.HideSwipe
import org.fcitx.fcitx5.android.input.bar.IdleBar
import org.fcitx.fcitx5.android.input.bar.IdleUiPolicy.Display
import org.fcitx.fcitx5.android.input.bar.KawaiiBarStateMachine
import org.fcitx.fcitx5.android.input.bar.ToolbarButton
import org.fcitx.fcitx5.android.input.bar.ToolbarConfig
import org.fcitx.fcitx5.android.input.bar.WordHint
import org.fcitx.fcitx5.android.input.keyboard.KeyGesture

// Each of these is kept or answered by the board crate (`bar_state`, `idle_bar`, `hide_swipe`, `toolbar`, `calculation`)
// through [KeyPolicyDoor], as ime-core's of its name; main thread only. The ops are bar_door.rs's.

/** [KawaiiBarStateMachine]; [turned] told each new face. Where the library did not load, a panel still has its title and way back. */
class RustBarState(private val turned: (KawaiiBarStateMachine.State) -> Unit) {
    private val kept = KeyPolicyDoor.Kept(20)

    private var face = KawaiiBarStateMachine.State.Idle

    private fun told(op: Int, empty: Boolean = false, unloaded: KawaiiBarStateMachine.State = face) {
        val to = kept.tell(op, empty)?.let { FACES[it.toInt()] } ?: unloaded
        if (to == face) return
        face = to
        turned(to)
    }

    fun preedit(empty: Boolean) = told(0, empty)

    fun candidates(empty: Boolean) = told(1, empty)

    fun panelOpened() = told(2, unloaded = KawaiiBarStateMachine.State.Title)

    /** Any window's, the keyboard's too. */
    fun windowClosed() = told(3, unloaded = KawaiiBarStateMachine.State.Idle)

    private companion object {
        val FACES = KawaiiBarStateMachine.State.entries
    }
}

/** [ExpandButtonStateMachine]; [turned] told each new state. Hidden where the library did not load. */
class RustExpandButton(private val turned: (ExpandButtonStateMachine.State) -> Unit) {
    private val kept = KeyPolicyDoor.Kept(21)

    private var state = ExpandButtonStateMachine.State.Hidden

    private fun told(op: Int, empty: Boolean = false) {
        val to = STATES[kept.tell(op, empty)?.toInt() ?: return]
        if (to == state) return
        state = to
        turned(to)
    }

    /** [empty]: no candidate past the bar's. */
    fun updated(empty: Boolean) = told(0, empty)

    fun attached() = told(1)

    fun detached(empty: Boolean) = told(2, empty)

    private companion object {
        val STATES = ExpandButtonStateMachine.State.entries
    }
}

/** [IdleBar]; a sum's words stay here. Empty where the library did not load. */
class RustIdleBar {
    private val kept = KeyPolicyDoor.Kept(22)

    /** [IdleBar.wakeAt]. */
    val wakeAt: Long get() = kept.tell(13) ?: Long.MAX_VALUE

    /** The sum offered. */
    var calculation: Calculation.Worked? = null
        private set

    val offersNumberRow: Boolean get() = kept.tell(12) == 1L

    private fun display(told: Long?): Display? = told?.let { DISPLAYS.getOrNull(it.toInt()) }

    /** [IdleBar.decide]. */
    fun decide(moreOnly: Boolean): Display? = display(kept.tell(0, moreOnly))

    /** [IdleBar.menuTapped]. */
    fun menuTapped(now: Long): Display? = display(kept.tell(1, now))

    /** [IdleBar.copied]. */
    fun copied(empty: Boolean, now: Long) {
        kept.tell(2, empty, now)
    }

    /** [IdleBar.dropClip]. */
    fun dropClip() {
        kept.tell(3)
    }

    fun fieldStarted(isPassword: Boolean) {
        kept.tell(4, isPassword)
        calculation = null
    }

    fun layoutSwitched(isNumber: Boolean) {
        kept.tell(5, isNumber)
    }

    /** [IdleBar.keyboardsRemade]. */
    fun keyboardsRemade() {
        kept.tell(6)
    }

    fun askNumberRow(asked: Boolean) {
        kept.tell(7, asked)
    }

    fun inlineSuggestions(present: Boolean) {
        kept.tell(8, present)
    }

    /** [IdleBar.offer]. */
    fun offer(worked: Calculation.Worked, at: Int) {
        if (kept.tell(9, at.toLong()) != null) calculation = worked
    }

    /** [IdleBar.dropCalculation]. */
    fun dropCalculation(): Boolean = (kept.tell(10) == 1L).also { calculation = null }

    /** [IdleBar.cursorMoved]; at every key, so with no sum offered the crate is not asked. */
    fun cursorMoved(start: Int, end: Int): Boolean {
        if (calculation == null || kept.tell(11, start.toLong(), end.toLong()) != 1L) return false
        calculation = null
        return true
    }

    private companion object {
        val DISPLAYS = Display.entries
    }
}

private fun Packed.buttons(buttons: List<ToolbarButton>) = apply {
    number(buttons.size)
    buttons.forEach { number(it.ordinal) }
}

private fun Packed.Reader.buttons(): List<ToolbarButton> = List(number()) { ToolbarButton.entries[number()] }

private fun Packed.gesture(e: KeyGesture.Event) =
    number(e.type.ordinal).flag(e.cancelled).number(e.x).number(e.y).number(e.totalX).number(e.totalY)

/** The bar's rules that keep nothing. */
object RustBarRules {
    /** [HideSwipe.of]; nothing where the library did not load. */
    fun hideSwipe(e: KeyGesture.Event, button: HideSwipe.Button, offersNumberRow: Boolean, rtl: Boolean): HideSwipe.Answer = KeyPolicyDoor.ask(40) {
        number(button.width).number(button.height).number(button.thresholdX).number(button.thresholdY).flag(offersNumberRow).flag(rtl).gesture(e)
    }?.run { HideSwipe.Answer(HideSwipe.Does.entries.getOrNull(number()), text()?.toFloat()) } ?: HideSwipe.Answer(null, null)

    /** [HideSwipe.hides]. */
    fun hides(e: KeyGesture.Event): Boolean = KeyPolicyDoor.ask(41) { gesture(e) }?.flag() == true

    /** [ClipboardHint.recent]. */
    fun clipRecent(copiedAt: Long, now: Long): Boolean = KeyPolicyDoor.ask(42) { number(copiedAt).number(now) }?.flag() == true

    /** [ClipboardHint.preview]. */
    fun clipPreview(text: String, masked: Boolean): String = KeyPolicyDoor.ask(43) {
        // a clip may be a whole document: no more of it than can show
        val end = minOf(text.length, 2 * CLIP_CHARS)
        text(text.substring(0, end)).flag(masked)
    }?.text().orEmpty()

    /** [CalculationOffer.read]; no sum where the library did not load. */
    fun calculation(sensitive: Boolean, notText: Boolean, chars: Int, textBefore: (Int) -> CharSequence?): Calculation.Worked? {
        if (sensitive || notText) return null
        val before = textBefore(chars) ?: return null
        return KeyPolicyDoor.ask(44) { text(before.toString()).flag(before.length == chars) }?.run { text()?.let { Calculation.Worked(it, text()!!) } }
    }

    /** [ToolbarConfig.layout] of the buttons as [stored]; ⋯ and 收起 where the library did not load. */
    fun toolbar(stored: String, s: ToolbarConfig.Situation): ToolbarConfig.Layout = KeyPolicyDoor.ask(45) {
        text(stored).flag(s.voice).flag(s.tradSimp).flag(s.oneHanded).flag(s.keyboards).flag(s.handwriting).flag(s.wordHint)
        flag(s.fullWidth).flag(s.punctuation).flag(s.numberRow)
    }?.run { ToolbarConfig.Layout(buttons(), buttons(), buttons().toSet()) }
        ?: ToolbarConfig.Layout(listOf(ToolbarButton.More), listOf(ToolbarButton.Hide))

    /** [WordHint.offered]. */
    fun wordHintOffered(im: String, capabilities: Long): Boolean = KeyPolicyDoor.ask(46) { text(im).number(capabilities) }?.flag() == true

    /** 按键音's or 振动's mode (InputFeedbackMode's name) a toolbar tap sets, [systemOn] the system's switch; [mode] kept where the library did not load. */
    fun feedbackFlipped(mode: String, systemOn: Boolean): String = KeyPolicyDoor.ask(48) { text(mode).flag(systemOn) }?.text() ?: mode

    /** 按键音 or 振动 as the keys have it now (跟随系统 [systemOn]), lit on the bar; on unless Disabled where the library did not load. */
    fun feedbackOn(mode: String, systemOn: Boolean): Boolean = KeyPolicyDoor.ask(49) { text(mode).flag(systemOn) }?.flag() ?: (mode != "Disabled")

    /** [ToolbarConfig.Layout.slots]; the buttons squeezed side by side where the library did not load. */
    fun slots(layout: ToolbarConfig.Layout, rowPx: Int, preferredPx: Int, reserved: Int = 0): ToolbarConfig.Slots = KeyPolicyDoor.ask(47) {
        buttons(layout.toolbar).buttons(layout.pinned).number(rowPx).number(preferredPx).number(reserved)
    }?.run { ToolbarConfig.Slots(number(), number(), buttons(), buttons()) } ?: ToolbarConfig.Slots(0, preferredPx, layout.toolbar, emptyList())

    private const val CLIP_CHARS = 42
}
