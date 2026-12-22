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

    fun menuTapped(now: Long): Display? = display(kept.tell(1, now))

    fun copied(empty: Boolean, now: Long) {
        kept.tell(2, empty, now)
    }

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

// bar_door.rs' rows: a heading -1 - its Place, a button its ordinal twice, plus one where shown
private fun rowOf(code: Int): ToolbarConfig.Item =
    if (code < 0) ToolbarConfig.Item.Section(ToolbarConfig.Place.entries[-1 - code])
    else ToolbarConfig.Item.Button(ToolbarButton.entries[code / 2], code % 2 == 1)

private fun codeOf(item: ToolbarConfig.Item): Int = when (item) {
    is ToolbarConfig.Item.Section -> -1 - item.place.ordinal
    is ToolbarConfig.Item.Button -> 2 * item.button.ordinal + if (item.shown) 1 else 0
}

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
    }?.run { ToolbarConfig.Layout(buttons(), buttons(), buttons().toSet(), buttons(), flag()) }
        ?: ToolbarConfig.Layout(listOf(ToolbarButton.More), listOf(ToolbarButton.Hide))

    /** The settings page's lines of [stored]; none where the library did not load. */
    fun toolbarConfig(stored: String): ToolbarConfig = ToolbarConfig(
        KeyPolicyDoor.ask(52) { text(stored) }?.run { List(number()) { rowOf(number()) } }.orEmpty()
    )

    /** [config]'s lines stored, a button under the heading above it; [fallback] where the library did not load. */
    fun toolbarStored(config: ToolbarConfig, fallback: String): String = KeyPolicyDoor.ask(53) {
        number(config.items.size)
        config.items.forEach { number(codeOf(it)) }
    }?.text() ?: fallback

    /**
     * [stored] after [choice] on [button]; null where a pin leaves less than two slots between the bar's sides, [rowPx]
     * wide in slots of about [preferredPx] with the menu key or not ([menu]), or the library did not load. Show takes the
     * slot of [instead] ([ToolbarConfig.Slots]), null while one is free.
     */
    @Suppress("LongParameterList")
    fun toolbarEdited(
        stored: String, button: ToolbarButton, choice: ToolbarConfig.Choice, rowPx: Int, preferredPx: Int, menu: Boolean, instead: ToolbarButton? = null,
    ): String? = KeyPolicyDoor.ask(54) {
        text(stored).number(button.ordinal).number(choice.ordinal).number(rowPx).number(preferredPx).flag(menu).buttons(listOfNotNull(instead))
    }?.text()

    /** What a long press on [button] does where [stored] has it; its own where the library did not load. */
    fun toolbarPress(stored: String, button: ToolbarButton): ToolbarConfig.Press = KeyPolicyDoor.ask(55) { text(stored).number(button.ordinal) }?.run {
        ToolbarConfig.Press(ToolbarConfig.Place.entries[number()], flag(), List(number()) { ToolbarConfig.Choice.entries[number()] })
    } ?: ToolbarConfig.Press(ToolbarConfig.Place.Toolbar, false, emptyList())

    /** What a long press on [button] offers in ⋯'s panel, null one no bar can have; nothing where the library did not load. */
    fun panelChoices(stored: String, button: ToolbarButton?): List<ToolbarConfig.Choice> =
        KeyPolicyDoor.ask(539) { text(stored).number(button?.ordinal ?: -1) }?.run { List(number()) { ToolbarConfig.Choice.entries[number()] } }.orEmpty()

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

    /** Whether the bar, as [toolbarEdited] measures it, holds what [stored] pins with two slots between; yes where the library did not load. */
    fun toolbarFits(stored: String, rowPx: Int, preferredPx: Int, menu: Boolean): Boolean =
        KeyPolicyDoor.ask(58) { text(stored).number(rowPx).number(preferredPx).flag(menu) }?.flag() != false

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
        buttons(layout.toolbar).buttons(layout.pinned).buttons(layout.left).number(rowPx).number(preferredPx).number(reserved).flag(layout.menu)
    }?.run { ToolbarConfig.Slots(number(), number(), buttons(), buttons(), buttons().firstOrNull()) } ?: ToolbarConfig.Slots(0, preferredPx, layout.toolbar, emptyList())

    private const val CLIP_CHARS = 42
}
