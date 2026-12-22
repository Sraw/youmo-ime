/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.bar

/** The bar's optional buttons; the menu key and [More] are always there. [key] is stored: never rename it. */
enum class ToolbarButton(val key: String) {
    Undo("undo"),
    Redo("redo"),
    CursorMove("cursor_move"),
    Clipboard("clipboard"),

    /** Fixed, the toolbar's last, never in [ToolbarConfig.items]. */
    More("more"),
    Emoji("emoji"),

    /** Never in a password field: nothing said out loud goes into one. */
    Voice("voice"),
    Hide("hide"),

    TradSimp("trad_simp"),

    /** 全角 and 中英文标点: the engine's toggles, where its status area has them as 简繁. */
    FullWidth("full_width"),
    Punctuation("punctuation"),
    Floating("floating"),

    /** Not where the keyboard floats; split, it goes one-handed over the split. */
    OneHanded("one_handed"),
    Habits("habits"),
    ClearRecent("clear_recent"),
    Theme("theme"),
    InputMethodSettings("input_method_settings"),

    Keyboard("keyboard"),

    QuickPhrase("quick_input"),

    /** Not in English nor a password field. */
    Handwriting("handwriting"),

    /** English's alone, and not where it never suggests. */
    WordHint("word_hint"),

    /** A password field's own, the toolbar's first; never in [ToolbarConfig.items]. */
    NumberRow("number_row"),

    /** One character, held to repeat, as the editing panel's arrows. */
    CursorLeft("cursor_left"),
    CursorRight("cursor_right"),

    /** 按键音 and 振动: the settings page's switches (sound_on_keypress, haptic_on_keypress), lit unless 禁用. */
    KeySound("key_sound"),
    Vibration("vibration"),

    /** 🌐: a tap the next input method, a long press the system's list of them, as the key's. */
    Globe("globe");

    companion object {
        fun ofKey(key: String) = entries.firstOrNull { it.key == key }

        val settable: Set<ToolbarButton> = entries.filterTo(LinkedHashSet()) { it != More && it != NumberRow }
    }
}

/**
 * The settings page's lines, as the board crate's `toolbar.rs` reads and writes the stored list (RustBarRules): each
 * [Place]'s heading, the buttons under it its own.
 */
data class ToolbarConfig(val items: List<Item>) {

    /** Where a button is: on the toolbar, shown once it is opened, or pinned at either side, always shown. Ordinals are the crate's. */
    enum class Place { Toolbar, Left, Right }

    /** What a long press on a button offers (the crate's `Choice`, by ordinal). */
    enum class Choice { PinLeft, PinRight, Unpin, Remove, Settings, Show }

    sealed interface Item {
        data class Button(val button: ToolbarButton, val shown: Boolean) : Item

        data class Section(val place: Place) : Item
    }

    data class Situation(
        val voice: Boolean,
        val tradSimp: Boolean,
        val oneHanded: Boolean,
        val keyboards: Boolean,
        /** Not a password field nor English (HandwritingMode.offered); else greyed in its place. */
        val handwriting: Boolean = true,
        val wordHint: Boolean = false,
        val fullWidth: Boolean = false,
        val punctuation: Boolean = false,
        val numberRow: Boolean = false,
        /** The menu key taken off and no screen reader on: its slot the left's. */
        val menuHidden: Boolean = false,
    )

    /** [unavailable] drawn greyed in their place, a tap saying why; [menu]: the menu key has the first slot, [left] after it. */
    data class Layout(
        val toolbar: List<ToolbarButton>,
        val pinned: List<ToolbarButton>,
        val unavailable: Set<ToolbarButton> = emptySet(),
        val left: List<ToolbarButton> = emptyList(),
        val menu: Boolean = true,
    ) {
        /** Nothing of the toolbar's to show: the menu key is ⋯ itself. With no menu key the toolbar opens to ⋯ alone. */
        val moreOnly: Boolean get() = menu && toolbar.all { it == ToolbarButton.More }
    }

    /** [overflow]: the toolbar's with no slot, in ⋯'s panel in this order; [instead]: whose slot one more takes, null while one is free. */
    data class Slots(
        val count: Int,
        val cellPx: Int,
        val toolbar: List<ToolbarButton>,
        val overflow: List<ToolbarButton>,
        val instead: ToolbarButton? = null,
    )

    /** A long press on a button where it is: the menu of [choices], or ([menu] false) the button's own. */
    data class Press(val place: Place, val menu: Boolean, val choices: List<Choice>)
}
