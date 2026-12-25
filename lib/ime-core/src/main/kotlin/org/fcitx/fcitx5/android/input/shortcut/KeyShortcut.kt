/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.shortcut

import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.phrase.TextVariables
import java.util.Calendar

/** What a key's swipe does on its shortcut layer. */
sealed interface KeyShortcut {

    data class Command(val command: KeyCommand) : KeyShortcut

    /** Committed as is; with [variables], `$year` and the like filled in when run or drawn. */
    data class Text(val text: String, val variables: Boolean = false) : KeyShortcut {
        init {
            require(text.isNotEmpty())
        }

        /** At most [MAX_TEXT] chars where it has [variables]. */
        fun typed(now: Calendar, fill: TextVariables.Fill): String = if (variables) clip(fill.at(text, now), MAX_TEXT) else text
    }

    /** 按键: the key of [c] tapped, so it goes on with what is typed; stored as [key], a command to a version without it. */
    data class Press(val c: Char) : KeyShortcut {
        init {
            require(c in KEYS)
        }

        val key: String get() = PRESS + if (c in 'a'..'z') "$c" else "u%04x".format(c.code)

        companion object {
            /** In the order offered; shortcut.rs's `press_keys`. */
            val KEYS: List<Char> = ('a'..'z') + listOf(';', '\'', '*', '/')

            private const val PRESS = "press_"

            fun of(key: String): Press? = if (key.startsWith(PRESS)) KEYS.map(::Press).firstOrNull { it.key == key } else null
        }
    }

    /** A character key's swipe taken as a tap, a function key's as before. */
    data object None : KeyShortcut

    companion object {
        /** A signature or an address, not a document. */
        const val MAX_TEXT = 200

        /** One fewer where the last would be half a surrogate pair; a longer emoji sequence may still be cut. */
        fun clip(text: String, length: Int): String =
            if (text.length > length && length > 0 && text[length - 1].isHighSurrogate()) text.take(length - 1) else text.take(length)
    }
}

/** By the stored [key], never renamed (0.7.3 skips a line with an unknown key and drops it on its next save); offered in this order. */
enum class KeyCommand(
    val key: String,
    val group: Group,
    val stroke: Char? = null,
    /** The place on the bar it picks, 0 the first, of what is typed alone. */
    val candidate: Int? = null,
    /** The input method it switches to. */
    val method: String? = null,
) {
    SelectAll("select_all", Group.Cursor),
    Copy("copy", Group.Edit),
    Cut("cut", Group.Edit),
    Paste("paste", Group.Edit),
    Undo("undo", Group.Edit),
    Redo("redo", Group.Edit),
    Clear("clear", Group.Edit),
    Restore("restore", Group.Edit),

    /** 重复上屏: what last went into a field, again ([org.fcitx.fcitx5.android.engine.rs.RustLastCommit]). */
    RepeatCommit("repeat_commit", Group.Edit),

    /** One character or line, as the toolbar's 左移 and 右移: a terminal gets the arrow key. */
    CursorLeft("cursor_left", Group.Cursor),
    CursorRight("cursor_right", Group.Cursor),
    CursorUp("cursor_up", Group.Cursor),
    CursorDown("cursor_down", Group.Cursor),
    FieldStart("field_start", Group.Cursor),
    FieldEnd("field_end", Group.Cursor),

    /** To the field's edge as [FieldStart] and [FieldEnd] go, selecting. */
    SelectToStart("select_to_start", Group.Cursor),
    SelectToEnd("select_to_end", Group.Cursor),
    EditMenu("edit_menu", Group.Edit),

    /** Only by a swipe, selecting as the finger moves sideways; run any other way, nothing. */
    SwipeSelect("swipe_select", Group.Cursor),

    /** ⋯'s tap, whatever the bar shows; the panel open, back to the keys. */
    Panel("panel", Group.Panel),
    Clipboard("clipboard", Group.Panel),
    QuickInput("quick_input", Group.Panel),
    Emoji("emoji", Group.Panel),
    Voice("voice", Group.Panel),
    Symbols("symbols", Group.Panel),
    NumberPad("number_pad", Group.Panel),

    /** 拆字, as a long press's U. */
    Chaizi("chaizi", Group.Panel),

    /* This and the two after it are the toolbar's, as [Handwriting] and [Floating] are: one action, one icon. */
    TradSimp("trad_simp", Group.Switch),
    FullWidth("full_width", Group.Switch),
    Punctuation("punctuation", Group.Switch),

    /** 候选词注音 off, and back on in the style it last had. */
    CandidateReading("candidate_reading", Group.Switch),
    Handwriting("handwriting", Group.Switch),
    Floating("floating", Group.Keyboard),
    ChooseKeyboard("choose_keyboard", Group.Keyboard),

    /** As 🌐's tap. */
    SwitchInputMethod("switch_input_method", Group.Keyboard),

    /** By a swipe, a menu of the input methods; run any other way, as 🌐's long press. */
    ChooseInputMethod("choose_input_method", Group.Keyboard),
    HideKeyboard("hide_keyboard", Group.Keyboard),

    /* A stroke for 笔画筛选, as one drawn on the keys; nothing where the input method filters by none. Fixed: never the stroke wanted next. */
    StrokeHeng("stroke_h", Group.Stroke, 'h'),
    StrokeShu("stroke_s", Group.Stroke, 's'),
    StrokePie("stroke_p", Group.Stroke, 'p'),
    StrokeDian("stroke_n", Group.Stroke, 'n'),
    StrokeZhe("stroke_z", Group.Stroke, 'z'),

    /** 筛选方式 the other way, strokes or tones; said above the keys. */
    FilterKind("filter_kind", Group.Stroke),

    /** 展开候选's 全/单, the bar folded or not: lone characters only, or all again. */
    Singles("singles", Group.Stroke),

    /* A tone for 声调筛选, as one drawn on the keys with tones chosen; nothing where the input method has none. */
    Tone1("tone_1", Group.Stroke),
    Tone2("tone_2", Group.Stroke),
    Tone3("tone_3", Group.Stroke),
    Tone4("tone_4", Group.Stroke),

    /** The toolbar opened or folded, as the menu key's tap: the way to it with that key taken off the bar. */
    Toolbar("toolbar", Group.Keyboard),

    /** The second of the candidates of what is typed, and the third ([candidate]). */
    Candidate2("candidate_2", Group.Edit, candidate = 1),
    Candidate3("candidate_3", Group.Edit, candidate = 2),

    /** A line break, never the field's own Return: where it takes none, said. */
    NewLine("new_line", Group.Edit),

    /** The word before the cursor, or the selection; what is typed, while something is. */
    DeleteWord("delete_word", Group.Edit),
    Kaomoji("kaomoji", Group.Panel),
    ClipboardFavorites("clipboard_favorites", Group.Panel),

    /** Chinese to English, and back to the Chinese one last used. */
    SwitchLanguage("switch_language", Group.Keyboard),

    /* To the input method named ([method]), the user's list having it; else that is said. */
    ImPinyin("im_pinyin", Group.Keyboard, method = InputMethodCatalog.PINYIN),
    ImShuangpin("im_shuangpin", Group.Keyboard, method = InputMethodCatalog.SHUANGPIN),
    ImWubi("im_wubi", Group.Keyboard, method = InputMethodCatalog.WUBI),
    ImCangjie("im_cangjie", Group.Keyboard, method = InputMethodCatalog.CANGJIE),
    ImZiranma("im_ziranma", Group.Keyboard, method = InputMethodCatalog.ZIRANMA),
    ImErbi("im_erbi", Group.Keyboard, method = InputMethodCatalog.ERBI),
    ImWubiPinyin("im_wubi_pinyin", Group.Keyboard, method = InputMethodCatalog.WUBI_PINYIN),
    ImStroke("im_stroke", Group.Keyboard, method = InputMethodCatalog.STROKE),
    ImEnglish("im_english", Group.Keyboard, method = InputMethodCatalog.ENGLISH),

    /* This and the two after it are the toolbar's. */
    OneHanded("one_handed", Group.Keyboard),
    KeySound("key_sound", Group.Switch),
    KeyVibration("vibration", Group.Switch);

    /** The board crate's `shortcut::Group`: what a command is, listed under it in this order; [key] its door's. */
    enum class Group(val key: String) { Edit("edit"), Cursor("cursor"), Panel("panel"), Keyboard("keyboard"), Switch("switch"), Stroke("stroke") }

    /** 1–4 for [Tone1]…[Tone4]. */
    val tone: Int? get() = key.removePrefix("tone_").takeIf { it != key }?.toIntOrNull()

    /** Not run in a password, which the editor will not give. */
    val readsField: Boolean get() = this == Copy || this == Cut

    companion object {
        fun ofKey(key: String): KeyCommand? = entries.firstOrNull { it.key == key }
    }
}
