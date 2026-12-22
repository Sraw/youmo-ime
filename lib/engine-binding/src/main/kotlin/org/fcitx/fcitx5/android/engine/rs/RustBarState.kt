/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.input.bar.Calculation
import org.fcitx.fcitx5.android.input.bar.ExpandButtonStateMachine
import org.fcitx.fcitx5.android.input.bar.HideSwipe
import org.fcitx.fcitx5.android.input.bar.IdleUiPolicy.Display
import org.fcitx.fcitx5.android.input.bar.KawaiiBarStateMachine
import org.fcitx.fcitx5.android.input.bar.ToolbarButton
import org.fcitx.fcitx5.android.input.bar.ToolbarConfig
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboards
import org.fcitx.fcitx5.android.input.keyboard.KeyGesture

// Each of these is kept or answered by the board crate (`bar_state`, `idle_bar`, `hide_swipe`, `toolbar`, `calculation`)
// through [KeyPolicyDoor]; main thread only. The ops are bar_door.rs's.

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

/** A sum's words stay here. Empty where the library did not load. */
class RustIdleBar {
    private val kept = KeyPolicyDoor.Kept(22)

    val wakeAt: Long get() = kept.tell(13) ?: Long.MAX_VALUE

    /** The sum offered. */
    var calculation: Calculation.Worked? = null
        private set

    val offersNumberRow: Boolean get() = kept.tell(12) == 1L

    private fun display(told: Long?): Display? = told?.let { DISPLAYS.getOrNull(it.toInt()) }

    fun decide(moreOnly: Boolean): Display? = display(kept.tell(0, moreOnly))

    /** 按钮均匀排开 now: told before [decide]. */
    fun evenly(even: Boolean) {
        kept.tell(15, even)
    }

    /** Other address suggestions than before, or none; on an evenly spaced bar they cover it. */
    fun addresses(offered: Boolean) {
        kept.tell(16, offered)
    }

    fun menuTapped(now: Long): Display? = display(kept.tell(1, now))

    fun copied(empty: Boolean, now: Long) {
        kept.tell(2, empty, now)
    }

    fun dropClip() {
        kept.tell(3)
    }

    /** [again]: the one it was in, restarted in place. */
    fun fieldStarted(isPassword: Boolean, again: Boolean = false) {
        kept.tell(4, isPassword, if (again) 1 else 0)
        calculation = null
    }

    fun layoutSwitched(isNumber: Boolean) {
        kept.tell(5, isNumber)
    }

    fun keyboardsRemade() {
        kept.tell(6)
    }

    fun askNumberRow(asked: Boolean) {
        kept.tell(7, asked)
    }

    fun inlineSuggestions(present: Boolean) {
        kept.tell(8, present)
    }

    /** [reported]: read once the field told its cursor at [at]; else reports of the keys before may still come. */
    fun offer(worked: Calculation.Worked, at: Int, reported: Boolean) {
        if (kept.tell(9, at.toLong(), if (reported) 1L else 0L) != null) calculation = worked
    }

    fun dropCalculation(): Boolean = (kept.tell(10) == 1L).also { calculation = null }

    /** At every key, so with no sum offered the crate is not asked. */
    fun cursorMoved(start: Int, end: Int): Boolean {
        if (calculation == null || kept.tell(11, start.toLong(), end.toLong()) != 1L) return false
        calculation = null
        return true
    }

    /** A swipe across the empty bar ([RustBarRules.swipedAcross]): the menu key's tap while the bar is empty or the toolbar open, else nothing. */
    fun swiped(now: Long): Display? = display(kept.tell(14, now))

    private companion object {
        val DISPLAYS = Display.entries
    }
}

private fun Packed.buttons(buttons: List<ToolbarButton>) = apply {
    number(buttons.size)
    buttons.forEach { number(it.ordinal) }
}

private fun Packed.Reader.buttons(): List<ToolbarButton> = List(number()) { ToolbarButton.entries[number()] }

private fun Packed.room(room: ToolbarConfig.Room) = number(room.rowPx).number(room.preferredPx).flag(room.menu).number(room.reserved).flag(room.digits)

private fun Packed.Reader.moved(): ToolbarConfig.Moved? = text()?.let { ToolbarConfig.Moved(it, buttons()) }

private fun Packed.gesture(e: KeyGesture.Event) =
    number(e.type.ordinal).flag(e.cancelled).number(e.x).number(e.y).number(e.totalX).number(e.totalY)

/** The bar's rules that keep nothing. */
object RustBarRules {
    /** Nothing where the library did not load. */
    fun hideSwipe(e: KeyGesture.Event, button: HideSwipe.Button, offersNumberRow: Boolean, rtl: Boolean): HideSwipe.Answer = KeyPolicyDoor.ask(40) {
        number(button.width).number(button.height).number(button.thresholdX).number(button.thresholdY).flag(offersNumberRow).flag(rtl).gesture(e)
    }?.run { HideSwipe.Answer(HideSwipe.Does.entries.getOrNull(number()), text()?.toFloat()) } ?: HideSwipe.Answer(null, null)

    fun hides(e: KeyGesture.Event): Boolean = KeyPolicyDoor.ask(41) { gesture(e) }?.flag() == true

    fun clipRecent(copiedAt: Long, now: Long): Boolean = KeyPolicyDoor.ask(42) { number(copiedAt).number(now) }?.flag() == true

    fun clipPreview(text: String, masked: Boolean): String = KeyPolicyDoor.ask(43) {
        // a clip may be a whole document: no more of it than can show
        val end = minOf(text.length, 2 * CLIP_CHARS)
        text(text.substring(0, end)).flag(masked)
    }?.text().orEmpty()

    /** No sum where the library did not load, nor where [textAfter] goes on with it (`10*2|5`). */
    fun calculation(
        sensitive: Boolean,
        notText: Boolean,
        chars: Int,
        textBefore: (Int) -> CharSequence?,
        textAfter: () -> CharSequence?,
    ): Calculation.Worked? {
        if (sensitive || notText) return null
        val before = textBefore(chars)?.toString() ?: return null
        fun worked(after: String?) = KeyPolicyDoor.ask(44) { text(before).flag(before.length == chars).text(after) }
            ?.run { text()?.let { Calculation.Worked(it, text()!!, text()!!) } }
        // the text after is read only where a sum ends at the cursor: a round trip each digit otherwise
        worked(null) ?: return null
        return worked(textAfter()?.take(1)?.toString())
    }

    /** Of the buttons as [stored]; ⋯ and 收起 where the library did not load. */
    fun toolbar(stored: String, s: ToolbarConfig.Situation): ToolbarConfig.Layout = KeyPolicyDoor.ask(45) {
        text(stored).flag(s.voice).flag(s.tradSimp).flag(s.oneHanded).flag(s.keyboards).flag(s.handwriting).flag(s.wordHint)
        flag(s.fullWidth).flag(s.punctuation).flag(s.numberRow).flag(s.menuHidden)
    }?.run { ToolbarConfig.Layout(buttons(), buttons(), buttons().toSet(), buttons(), flag(), buttons(), flag()) }
        ?: ToolbarConfig.Layout(listOf(ToolbarButton.More), listOf(ToolbarButton.Hide))

    /** Every button where [stored] has it on a bar of [room], those only at times on offer too; empty where the library did not load. */
    fun toolbarPage(stored: String, room: ToolbarConfig.Room): ToolbarConfig.Page = KeyPolicyDoor.ask(52) { text(stored).room(room) }?.run {
        ToolbarConfig.Page(number(), number(), buttons(), buttons(), buttons(), buttons(), buttons(), buttons())
    } ?: ToolbarConfig.Page(0, room.preferredPx)

    /**
     * [button] put [to] a place, before the [at]th shown there where given, else where the menu puts it; null where the
     * bar's [room] cannot hold one more pinned, or the library did not load. [here]: those the keyboard shows now, of which
     * some make way; none, all.
     */
    @Suppress("LongParameterList")
    fun toolbarMoved(
        stored: String, button: ToolbarButton, to: ToolbarConfig.Place, room: ToolbarConfig.Room, at: Int? = null, here: List<ToolbarButton> = emptyList(),
    ): ToolbarConfig.Moved? =
        KeyPolicyDoor.ask(53) { text(stored).number(button.ordinal).number(to.ordinal).number(at ?: -1).room(room).buttons(here) }?.moved()

    /** [button] one to the left or the [right] among those beside it; null at the end. */
    fun toolbarStepped(stored: String, button: ToolbarButton, right: Boolean, room: ToolbarConfig.Room): ToolbarConfig.Moved? =
        KeyPolicyDoor.ask(54) { text(stored).number(button.ordinal).flag(right).room(room) }?.moved()

    /** Where [button] held over the settings page's bar would go, [x] of the way along it, over the [open] one or the shut, [even]: evenly spaced; for [toolbarMoved]. */
    @Suppress("LongParameterList")
    fun toolbarHeld(
        stored: String, button: ToolbarButton, open: Boolean, x: Float, room: ToolbarConfig.Room, even: Boolean = false,
    ): Pair<ToolbarConfig.Place, Int>? =
        KeyPolicyDoor.ask(539) { text(stored).number(button.ordinal).flag(open).flag(even).text(x.toString()).room(room) }?.run { ToolbarConfig.Place.entries[number()] to number() }

    /** Null for 数字行, or where the library did not load; ⋯'s has no [ToolbarConfig.Place.Panel]. [here]: as [toolbarMoved]'s. */
    fun toolbarMenu(stored: String, button: ToolbarButton, room: ToolbarConfig.Room, here: List<ToolbarButton> = emptyList()): ToolbarConfig.Menu? =
        KeyPolicyDoor.ask(55) { text(stored).number(button.ordinal).room(room).buttons(here) }?.takeIf { it.flag() }?.run {
            ToolbarConfig.Menu(ToolbarConfig.Place.entries.getOrNull(number()), flag(), flag(), List(number()) { ToolbarConfig.Place.entries[number()] to flag() }, flag())
        }

    /** Whether a long press on [button] is the menu where [stored] has it, or (🌐 and the arrows pinned) its own. */
    fun longPressIsMenu(stored: String, button: ToolbarButton): Boolean =
        KeyPolicyDoor.ask(58) { text(stored).number(button.ordinal) }?.flag() == true

    /** 手写 shown first at the bar's right ([AppPrefs] as 0.6.0's handwriting input method goes); [stored] where the library did not load. */
    fun withHandwritingPinned(stored: String): String = KeyPolicyDoor.ask(56) { number(0).text(stored) }?.text() ?: stored

    /** 手写 shown after 表情 at the right, for a bar arranged before it was offered ([handwritingNeverOffered]). */
    fun withHandwritingOffered(stored: String): String = KeyPolicyDoor.ask(56) { number(1).text(stored) }?.text() ?: stored

    /** Whether [stored] predates 手写 on the list: 0.6.0's, or with [firstLook] the first test build's; null where the library did not load. */
    fun handwritingNeverOffered(stored: String, firstLook: Boolean): Boolean? =
        KeyPolicyDoor.ask(56) { number(2).text(stored).flag(firstLook) }?.flag()

    /** A finger moved [x] and [y] px on the bar's empty middle: a swipe across, past [threshold], which opens or folds the toolbar. */
    fun swipedAcross(x: Float, y: Float, threshold: Float): Boolean =
        KeyPolicyDoor.ask(57) { text(x.toString()).text(y.toString()).text(threshold.toString()) }?.flag() == true

    /** Whether [button] shows anywhere on the bar as [stored]: on the toolbar or pinned. */
    fun toolbarShows(stored: String, button: ToolbarButton): Boolean = KeyPolicyDoor.ask(59) { text(stored).number(button.ordinal) }?.flag() == true

    fun wordHintOffered(im: String, capabilities: Long): Boolean = KeyPolicyDoor.ask(46) { text(im).number(capabilities) }?.flag() == true

    /** The 候选词注音 command's, by the engine's stored values (ReadingStyle's keys): off, or back to the one it [last] had. */
    fun readingFlipped(now: String, last: String): String = KeyPolicyDoor.ask(50) { text(now).text(last) }?.text() ?: now

    /** What the 拆字 command types on [im]'s keyboard; null where nothing opens it, [on] the setting's. */
    fun chaiziKey(im: String, typed: ImKeyboards.TypedWith, on: Boolean): Int? =
        KeyPolicyDoor.ask(51) { text(im).number(typed.layout.ordinal).flag(typed.groups != null).flag(on) }?.number()?.takeIf { it >= 0 }

    /** 按键音's or 振动's mode (InputFeedbackMode's name) a toolbar tap sets, [systemOn] the system's switch; [mode] kept where the library did not load. */
    fun feedbackFlipped(mode: String, systemOn: Boolean): String = KeyPolicyDoor.ask(48) { text(mode).flag(systemOn) }?.text() ?: mode

    /** 按键音 or 振动 as the keys have it now (跟随系统 [systemOn]), lit on the bar; on unless Disabled where the library did not load. */
    fun feedbackOn(mode: String, systemOn: Boolean): Boolean = KeyPolicyDoor.ask(49) { text(mode).flag(systemOn) }?.flag() ?: (mode != "Disabled")

    /** The buttons squeezed side by side where the library did not load. */
    fun slots(layout: ToolbarConfig.Layout, rowPx: Int, preferredPx: Int, reserved: Int = 0): ToolbarConfig.Slots = KeyPolicyDoor.ask(47) {
        buttons(layout.toolbar).buttons(layout.pinned).buttons(layout.left).number(rowPx).number(preferredPx).number(reserved).flag(layout.menu).flag(layout.arranged)
    }?.run { ToolbarConfig.Slots(number(), number(), buttons(), buttons(), flag(), flag(), flag(), flag()) } ?: ToolbarConfig.Slots(0, preferredPx, layout.toolbar, emptyList())

    /**
     * The closed bar's [left] and [right] buttons spread evenly over all [rowPx] of it, the first and the last at its ends;
     * [petStartPx] and [petEndPx]: how far in from there a pet in the bar reaches. Empty where the library did not load.
     */
    @Suppress("LongParameterList")
    fun spread(rowPx: Int, cellPx: Int, left: Int, right: Int, petStartPx: Int = 0, petEndPx: Int = 0): List<ToolbarConfig.Spot> = KeyPolicyDoor.ask(538) {
        text("$rowPx").text("$cellPx").number(left).number(right).text("$petStartPx").text("$petEndPx")
    }?.run { List(left + right) { ToolbarConfig.Spot(number(), number(), number()) } }.orEmpty()

    private const val CLIP_CHARS = 42
}
