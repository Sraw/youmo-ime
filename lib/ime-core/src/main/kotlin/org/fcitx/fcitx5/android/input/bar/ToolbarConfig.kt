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

    /** Fixed, the toolbar's last, never set by the user. */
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

    /** A password field's own, the toolbar's first; never set by the user. */
    NumberRow("number_row"),

    /** One character, held to repeat, as the editing panel's arrows. */
    CursorLeft("cursor_left"),
    CursorRight("cursor_right"),

    /** 按键音 and 振动: the settings page's switches (sound_on_keypress, haptic_on_keypress), lit unless 禁用. */
    KeySound("key_sound"),
    Vibration("vibration"),

    /** 🌐: a tap the next input method, a long press the system's list of them, as the key's. */
    Globe("globe"),

    /** 按键: its settings page. */
    KeySettings("key_settings");

    companion object {
        fun ofKey(key: String) = entries.firstOrNull { it.key == key }

        val settable: Set<ToolbarButton> = entries.filterTo(LinkedHashSet()) { it != NumberRow }
    }
}

/** The stored list as the board crate's `toolbar.rs` reads and writes it (RustBarRules). */
object ToolbarConfig {

    /**
     * Where a button is: on the toolbar, shown once it is opened; pinned at either side, always shown; in ⋯'s panel;
     * hidden, seen on the settings page alone. Ordinals are the crate's.
     */
    enum class Place { Toolbar, Left, Right, Panel, Hidden }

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
        /** ⋯'s, after those of [Slots.overflow] not in it: its own are, on the bar or not, till the user moves a button. */
        val panel: List<ToolbarButton> = emptyList(),
        /** ⋯, the toolbar's last, keeps a slot whoever is before it: the user never moved it. */
        val moreLast: Boolean = true,
    ) {
        /**
         * Nothing of the toolbar's to show but ⋯: the menu key is ⋯ itself. Not even that: no menu key, nothing to open.
         * With the menu key taken off the toolbar opens to ⋯ alone.
         */
        val moreOnly: Boolean get() = toolbar.isEmpty() || menu && toolbar.all { it == ToolbarButton.More }
    }

    /** [overflow]: the toolbar's with no slot, in ⋯'s panel in this order. */
    data class Slots(val count: Int, val cellPx: Int, val toolbar: List<ToolbarButton>, val overflow: List<ToolbarButton>)

    /** The bar a button has to fit on: the menu key there or not, [reserved] slots a pet's. */
    data class Room(val rowPx: Int, val preferredPx: Int, val menu: Boolean, val reserved: Int = 0)

    /**
     * Where a button may go, one menu for a long press on the keyboard and a tap on the settings page: [places] in order,
     * each with whether the bar has room for it there. [here] null: the toolbar's, with no slot. [toLeft] and [toRight]:
     * whether it can go one on among those beside it.
     */
    data class Menu(val here: Place?, val toLeft: Boolean, val toRight: Boolean, val places: List<Pair<Place, Boolean>>)

    /** [displaced] lost their slot on the bar by it, now first in ⋯'s panel. */
    data class Moved(val stored: String, val displaced: List<ToolbarButton>)

    /** The settings page: the bar's slots, then every button where it is, ⋯ with no slot among the [hidden]. */
    data class Page(
        val count: Int,
        val cellPx: Int,
        val left: List<ToolbarButton> = emptyList(),
        val toolbar: List<ToolbarButton> = emptyList(),
        val pinned: List<ToolbarButton> = emptyList(),
        val overflow: List<ToolbarButton> = emptyList(),
        val panel: List<ToolbarButton> = emptyList(),
        val hidden: List<ToolbarButton> = emptyList(),
    )
}
