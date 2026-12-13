/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.shortcut

import org.fcitx.fcitx5.android.engine.phrase.TextVariables
import java.text.BreakIterator

/** What one way of a key's swipe reaches: every key has an up and a down slot. */
sealed interface SwipeSlot {

    /** 长按首选: the key's long-press first (its corner); nothing where that is off. */
    data object First : SwipeSlot

    /** [label]: drawn on the key instead of the text, its variables filled in as the text's are. */
    data class Text(val text: String, val variables: Boolean = false, override val label: String? = null) : SwipeSlot {
        init {
            require(text.isNotEmpty() && (label == null || label.isNotBlank()))
        }

        companion object {
            /** 使用变量 [ticked]: of variables only where they type the text or draw the label differently. */
            fun of(text: String, ticked: Boolean, label: String? = null) =
                Text(text, ticked && (TextVariables.fillsIn(text) || label?.let(TextVariables::fillsIn) == true), label)
        }
    }

    /** [asText]: drawn as text, the user's [label] if any, else the command's short name, not its icon. */
    data class Command(val command: KeyCommand, val asText: Boolean = false, override val label: String? = null) : SwipeSlot {
        init {
            require(label == null || asText && label.isNotBlank())
        }
    }

    /** A character key's swipe this way is its tap; a function key's does nothing. */
    data object Empty : SwipeSlot

    /** 显示为: the key's face alone; what the swipe does, its bubble and what is said are [shortcut]'s. */
    val label: String? get() = null

    val shortcut: KeyShortcut
        get() = when (this) {
            is Text -> KeyShortcut.Text(text, variables)
            is Command -> KeyShortcut.Command(command)
            First, Empty -> KeyShortcut.None
        }

    companion object {
        /** As typed in 显示为: blank is none, the rest clipped as a text slot's. */
        fun labelOf(typed: String): String? = KeyShortcut.clip(typed, KeyShortcut.MAX_TEXT).takeIf { it.isNotBlank() }

        fun of(shortcut: KeyShortcut): SwipeSlot = when (shortcut) {
            is KeyShortcut.Text -> Text(shortcut.text, shortcut.variables)
            is KeyShortcut.Command -> Command(shortcut.command)
            KeyShortcut.None -> Empty
        }
    }
}

/** Which way a character key's preset reaches its long-press first; function keys' presets follow neither. */
enum class SwipeOrientation(val key: String) {
    FirstUp("first-up"),
    FirstDown("first-down");

    val flipped: SwipeOrientation get() = if (this == FirstUp) FirstDown else FirstUp

    companion object {
        fun ofKey(key: String): SwipeOrientation? = entries.firstOrNull { it.key == key }
    }
}

/** The slots before the user sets any; keys named as the layout's `shortcut=` names them (`full/a`, `t9/2`, `fn/<name>`). */
object SwipeSlotPreset {
    fun of(key: String, up: Boolean, orientation: SwipeOrientation): SwipeSlot {
        if (SwipeSlots.isFunction(key)) return SwipeSlot.of(KeyShortcutPreset.of(SwipeSlots.wayName(key, up)))
        val firstHere = up == (orientation == SwipeOrientation.FirstUp)
        return if (firstHere) SwipeSlot.First else SwipeSlot.of(KeyShortcutPreset.of(key))
    }
}

/**
 * The user's slots over [SwipeSlotPreset]'s. Stored as text: `@1<TAB>orientation`, then `key.up|down<TAB>value`
 * (`first`, `none`, `text:`…, `vtext:`…, or a command's key), a command drawn as text followed by
 * `key.up|down.look<TAB>text`, and a text or such a command with its own label by `key.up|down.label<TAB>`…. A slot at its preset is not stored; a line that does not parse is skipped, never a crash.
 */
class SwipeSlots private constructor(
    val orientation: SwipeOrientation,
    private val table: Map<String, SwipeSlot>,
    /** One-time copies done ([COPIED] lines, which older builds skip); kept by every change. */
    val copied: Set<String> = emptySet(),
) {

    fun resolve(key: String, up: Boolean): SwipeSlot = table[wayName(key, up)] ?: SwipeSlotPreset.of(key, up, orientation)

    fun isSet(key: String, up: Boolean): Boolean = wayName(key, up) in table

    /** Outlined on the settings page. */
    fun isSet(key: String): Boolean = wayName(key, true) in table || wayName(key, false) in table

    /** Then its marks are drawn anew each minute (KeyState.minute). */
    val fillsIn: Boolean get() = table.values.any { it is SwipeSlot.Text && it.variables }

    /** 首页单字 then reorders what one filters too. */
    val strokes: Boolean get() = table.values.any { it is SwipeSlot.Command && it.command.stroke != null }

    val keys: Set<String> get() = table.keys.mapTo(LinkedHashSet()) { it.substringBeforeLast('.') }

    /** The preset is no setting of the user's, so not kept. */
    fun with(key: String, up: Boolean, slot: SwipeSlot): SwipeSlots {
        val t = LinkedHashMap(table)
        if (slot == SwipeSlotPreset.of(key, up, orientation)) t.remove(wayName(key, up)) else t[wayName(key, up)] = slot
        return SwipeSlots(orientation, t, copied)
    }

    /** 恢复默认. */
    fun without(keys: Collection<String>): SwipeSlots {
        val names = keys.flatMap { listOf(wayName(it, true), wayName(it, false)) }.toSet()
        return SwipeSlots(orientation, table.filterKeys { it !in names }, copied)
    }

    /** [up] null both: 设为长按首选、设为空. */
    fun withAll(keys: Collection<String>, up: Boolean?, slot: SwipeSlot): SwipeSlots =
        keys.fold(this) { s, k ->
            listOfNotNull(true.takeIf { up != false }, false.takeIf { up != true }).fold(s) { t, way -> t.with(k, way, slot) }
        }

    fun flipped(keys: Collection<String>): SwipeSlots =
        keys.fold(this) { s, k ->
            val up = s.resolve(k, true)
            val down = s.resolve(k, false)
            s.with(k, true, down).with(k, false, up)
        }

    /** Character keys by flipping the orientation; [functionKeys] each swapped explicitly (their presets have their own ways). */
    fun flippedAll(functionKeys: Collection<String>): SwipeSlots {
        val fns = (functionKeys + keys.filter(::isFunction)).toSet()
        val now = fns.associateWith { resolve(it, true) to resolve(it, false) }
        val swapped = LinkedHashMap<String, SwipeSlot>()
        table.forEach { (name, slot) ->
            val key = name.substringBeforeLast('.')
            if (!isFunction(key)) swapped[wayName(key, !name.endsWith(UP))] = slot
        }
        return now.entries.fold(SwipeSlots(orientation.flipped, swapped, copied)) { s, (k, ways) ->
            s.with(k, true, ways.second).with(k, false, ways.first)
        }
    }

    fun applied(orientation: SwipeOrientation): SwipeSlots = SwipeSlots(orientation, emptyMap(), copied)

    fun copied(name: String): SwipeSlots = SwipeSlots(orientation, table, copied + name)

    fun serialize(): String = buildString {
        append(HEADER).append('\t').append(orientation.key)
        for (c in copied.sorted()) append('\n').append(COPIED).append('\t').append(c)
        table.forEach { (name, slot) ->
            append('\n').append(name).append('\t').append(valueOf(slot))
            // a line of its own: 0.6.3 reads only lines ending in .up or .down, so it keeps the command and draws its icon
            if (slot is SwipeSlot.Command && slot.asText) append('\n').append(name).append(LOOK).append('\t').append(AS_TEXT)
            // apart from .look: a build that knows .look alone still draws the command's short name
            slot.label?.let { append('\n').append(name).append(LABEL).append('\t').append(KeyShortcuts.escape(it)) }
        }
    }

    // the marks are no setting: a list reset is the default with them or without
    override fun equals(other: Any?): Boolean = other is SwipeSlots && other.orientation == orientation && other.table == table

    override fun hashCode(): Int = orientation.hashCode() * 31 + table.hashCode()

    override fun toString(): String = "SwipeSlots($orientation, $table, $copied)"

    companion object {
        /** No [copied] marks: a save starts from the stored text's [parse], which keeps them. */
        val Default = SwipeSlots(SwipeOrientation.FirstUp, emptyMap())

        private const val VERSION = "@"
        private const val HEADER = "${VERSION}1"
        private const val FIRST = "first"
        private const val NONE = "none"
        private const val TEXT = "text:"
        private const val VARIABLES_TEXT = "vtext:"
        private const val LOOK = ".look"
        private const val AS_TEXT = "text"
        private const val LABEL = ".label"

        /** KeyLists' too: no `/`, so 0.6.x skips the line. */
        const val COPIED = "#copied"
        /** KeyShortcutPreset reads the same names. */
        internal const val UP = ".up"
        internal const val DOWN = ".down"

        fun functionKey(name: String) = "${KeyShortcuts.FUNCTION}/$name"

        fun isFunction(key: String) = KeyShortcuts.formOf(key) == KeyShortcuts.FUNCTION

        /**
         * The comma and full stop are function keys that type one (swiped to nothing, they are tapped); 笔画's 0 is not a
         * function key but types none, as the nine keys' 0 it stands for.
         */
        fun typesAChar(key: String) = (!isFunction(key) && key != STROKE_ZERO) || key == functionKey("comma") || key == functionKey("period")

        private const val STROKE_ZERO = "${KeyShortcutPreset.STROKE}/0"

        fun wayName(key: String, up: Boolean) = key + if (up) UP else DOWN

        private fun valueOf(slot: SwipeSlot): String = when (slot) {
            SwipeSlot.First -> FIRST
            SwipeSlot.Empty -> NONE
            is SwipeSlot.Text -> (if (slot.variables) VARIABLES_TEXT else TEXT) + KeyShortcuts.escape(slot.text)
            is SwipeSlot.Command -> slot.command.key
        }

        private fun parseValue(value: String): SwipeSlot? = when {
            value == FIRST -> SwipeSlot.First
            value == NONE -> SwipeSlot.Empty
            value.startsWith(TEXT) -> text(value.removePrefix(TEXT), variables = false)
            value.startsWith(VARIABLES_TEXT) -> text(value.removePrefix(VARIABLES_TEXT), variables = true)
            else -> KeyCommand.ofKey(value)?.let { SwipeSlot.Command(it) }
        }

        private fun text(stored: String, variables: Boolean): SwipeSlot? =
            KeyShortcut.clip(KeyShortcuts.unescape(stored), KeyShortcut.MAX_TEXT).takeIf { it.isNotEmpty() }?.let { SwipeSlot.Text(it, variables) }

        /** The .look and .label lines onto their slots: a label is kept on a text, or on a command drawn as text, alone. */
        private fun applyLooksAndLabels(table: MutableMap<String, SwipeSlot>, asText: Set<String>, labels: Map<String, String>) {
            for (name in asText) (table[name] as? SwipeSlot.Command)?.let { table[name] = it.copy(asText = true, label = labels[name]) }
            for ((name, label) in labels) (table[name] as? SwipeSlot.Text)?.let { table[name] = it.copy(label = label) }
        }

        /** Another version's, which [parse] reads as [Default] and which is not this version's to write over. */
        fun isLater(text: String): Boolean = text.lineSequence().first().substringBefore('\t').removeSuffix("\r").let { it.startsWith(VERSION) && it != HEADER }

        /**
         * Never throws: a missing or unknown header is [SwipeOrientation.FirstUp]; another version's (`@2`) is [Default]
         * whole, its lines may mean something else. Reading never rewrites the stored text, so a newer app finds its own.
         */
        fun parse(text: String): SwipeSlots {
            var orientation = SwipeOrientation.FirstUp
            val table = LinkedHashMap<String, SwipeSlot>()
            val asText = HashSet<String>()
            val labels = HashMap<String, String>()
            val copied = LinkedHashSet<String>()
            // lines end at \n alone: a text's \r is stored escaped (KeyShortcuts)
            for (raw in text.splitToSequence('\n')) {
                val line = raw.removeSuffix("\r")
                val tab = line.indexOf('\t')
                val name = if (tab < 0) line else line.substring(0, tab)
                val value = if (tab < 0) "" else line.substring(tab + 1)
                when {
                    name == HEADER -> SwipeOrientation.ofKey(value)?.let { orientation = it }
                    name == COPIED && value.isNotEmpty() -> copied += value
                    name.startsWith(VERSION) -> return Default
                    '/' in name && (name.endsWith(UP) || name.endsWith(DOWN)) -> parseValue(value)?.let { table[name] = it }
                    '/' in name && name.endsWith(LOOK) && value == AS_TEXT -> asText += name.removeSuffix(LOOK)
                    '/' in name && name.endsWith(LABEL) -> SwipeSlot.labelOf(KeyShortcuts.unescape(value))?.let { labels[name.removeSuffix(LABEL)] = it }
                }
            }
            // before the preset is dropped: a preset's command drawn as text is a setting
            applyLooksAndLabels(table, asText, labels)
            // a line at its preset (a backup edited by hand) is no setting
            val clean = table.filter { (name, slot) ->
                slot != SwipeSlotPreset.of(name.substringBeforeLast('.'), name.endsWith(UP), orientation)
            }
            return SwipeSlots(orientation, clean, copied)
        }
    }
}

/** At most [SHOWN] graphemes then [ELLIPSIS]; whitespace runs as one space, a text of nothing else as signs (␣ ↵ ⇥). */
object KeyMarkText {
    const val SHOWN = 2
    const val ELLIPSIS = "…"

    private val SPACES = Regex("\\s+")

    /** A key with nothing seen on it would look unset. */
    private fun signs(text: String) = text.replace("\r\n", "\n").map {
        when (it) {
            '\n', '\r' -> '↵'
            '\t' -> '⇥'
            else -> '␣'
        }
    }.joinToString("")

    /** Whitespace runs as one space, trimmed: a label as every reader shows it, the key's face and the summary alike. */
    fun line(text: String): String = text.replace(SPACES, " ").trim()

    fun of(text: String): String {
        val line = line(text).ifEmpty { signs(text) }
        val bounds = BreakIterator.getCharacterInstance().apply { setText(line) }
        var end = 0
        repeat(SHOWN) {
            val next = bounds.following(end)
            if (next == BreakIterator.DONE) return line
            end = next
        }
        return if (end >= line.length) line else line.substring(0, end).trimEnd() + ELLIPSIS
    }

    /** Null where it is that short already. */
    fun shorter(text: String): String? {
        val shown = of(text)
        val bounds = BreakIterator.getCharacterInstance().apply { setText(shown) }
        val first = bounds.following(0).takeIf { it != BreakIterator.DONE } ?: return null
        val cut = shown.substring(0, first).trimEnd()
        return (cut + ELLIPSIS).takeIf { cut.isNotEmpty() && it != shown && first < shown.length }
    }
}
