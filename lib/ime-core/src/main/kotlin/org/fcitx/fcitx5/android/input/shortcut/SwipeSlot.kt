/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.shortcut

import org.fcitx.fcitx5.android.engine.phrase.TextVariables
import org.fcitx.fcitx5.android.scene.layout.LayoutCheck
import java.text.BreakIterator

/** What one way of a key's swipe reaches: every key has an up and a down slot, a character key a left and a right one too. */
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

    /** 按键: the key of [c] tapped. */
    data class Press(val c: Char) : SwipeSlot

    /** A character key's swipe this way is its tap; a function key's does nothing. */
    data object Empty : SwipeSlot

    /** 显示为: the key's face alone; what the swipe does, its bubble and what is said are [shortcut]'s. */
    val label: String? get() = null

    val shortcut: KeyShortcut
        get() = when (this) {
            is Text -> KeyShortcut.Text(text, variables)
            is Command -> KeyShortcut.Command(command)
            is Press -> KeyShortcut.Press(c)
            First, Empty -> KeyShortcut.None
        }

    companion object {
        /** As typed in 显示为: blank is none, the rest clipped as a text slot's. */
        fun labelOf(typed: String): String? = KeyShortcut.clip(typed, KeyShortcut.MAX_TEXT).takeIf { it.isNotBlank() }

        fun of(shortcut: KeyShortcut): SwipeSlot = when (shortcut) {
            is KeyShortcut.Text -> Text(shortcut.text, shortcut.variables)
            is KeyShortcut.Command -> Command(shortcut.command)
            is KeyShortcut.Press -> Press(shortcut.c)
            KeyShortcut.None -> Empty
        }
    }
}

/** A way a key is swiped; the board crate's `Way`, in its order (the doors pass [ordinal]). */
enum class SwipeWay(val key: String) {
    Up("up"),
    Down("down"),
    Left("left"),
    Right("right");

    /** Up and down's slots flip with the orientation; left and right have no preset to flip. */
    val vertical: Boolean get() = this == Up || this == Down

    companion object {
        fun of(up: Boolean) = if (up) Up else Down

        fun ofKey(key: String): SwipeWay? = entries.firstOrNull { it.key == key }

        /** Of a stored name (`full/a.left`). */
        fun ofName(name: String): SwipeWay? = ofKey(name.substringAfterLast('.', ""))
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
    fun of(key: String, up: Boolean, orientation: SwipeOrientation): SwipeSlot = of(key, SwipeWay.of(up), orientation)

    /** Left and right have none: a character key's types it, a function key has no such swipe. */
    fun of(key: String, way: SwipeWay, orientation: SwipeOrientation): SwipeSlot {
        if (!way.vertical) return SwipeSlot.Empty
        if (SwipeSlots.isFunction(key)) return SwipeSlot.of(KeyShortcutPreset.of(SwipeSlots.wayName(key, way)))
        val firstHere = (way == SwipeWay.Up) == (orientation == SwipeOrientation.FirstUp)
        return if (firstHere) SwipeSlot.First else SwipeSlot.of(KeyShortcutPreset.of(key))
    }
}

/**
 * The user's slots over [SwipeSlotPreset]'s. Stored as text: `@1<TAB>orientation`, then `key.up|down|left|right<TAB>value`
 * (`first`, `none`, `text:`…, `vtext:`…, or a command's key), a command drawn as text followed by
 * `key.<way>.look<TAB>text`, and a text or such a command with its own label by `key.<way>.label<TAB>`…. A slot at its preset is not stored; a line that does not parse is skipped, never a crash;
 * a command this version does not know is kept as it is and read as the preset.
 */
class SwipeSlots private constructor(
    val orientation: SwipeOrientation,
    private val table: Map<String, SwipeSlot>,
    /** One-time copies done ([COPIED] lines, which older builds skip); kept by every change. */
    val copied: Set<String> = emptySet(),
    private val later: Map<String, Later> = emptyMap(),
) {
    /** A later version's command as stored, till its way is set. */
    private data class Later(val value: String, val asText: Boolean, val label: String?)

    fun resolve(key: String, up: Boolean): SwipeSlot = resolve(key, SwipeWay.of(up))

    /** A function key's left and right are none, whatever a backup says. */
    fun resolve(key: String, way: SwipeWay): SwipeSlot {
        if (!way.vertical && isFunction(key)) return SwipeSlot.Empty
        return table[wayName(key, way)] ?: SwipeSlotPreset.of(key, way, orientation)
    }

    fun isSet(key: String, up: Boolean): Boolean = isSet(key, SwipeWay.of(up))

    fun isSet(key: String, way: SwipeWay): Boolean = wayName(key, way) in table

    /** Outlined on the settings page. */
    fun isSet(key: String): Boolean = SwipeWay.entries.any { wayName(key, it) in table }

    /** A later version's command is kept on one of [key]'s ways. */
    fun holdsLater(key: String): Boolean = SwipeWay.entries.any { wayName(key, it) in later }

    val keys: Set<String> get() = table.keys.mapTo(LinkedHashSet()) { it.substringBeforeLast('.') }

    /** The preset is no setting of the user's, so not kept. */
    fun with(key: String, up: Boolean, slot: SwipeSlot): SwipeSlots = with(key, SwipeWay.of(up), slot)

    fun with(key: String, way: SwipeWay, slot: SwipeSlot): SwipeSlots {
        val t = LinkedHashMap(table)
        if (slot == SwipeSlotPreset.of(key, way, orientation)) t.remove(wayName(key, way)) else t[wayName(key, way)] = slot
        return SwipeSlots(orientation, t, copied, later - wayName(key, way))
    }

    /** [new]'s way as [from] has [old]'s set, a later version's command too; none over the user's. */
    fun copiedWay(from: SwipeSlots, old: String, new: String, way: SwipeWay): SwipeSlots {
        val to = wayName(new, way)
        if (to in table || to in later) return this
        if (from.isSet(old, way)) return with(new, way, from.resolve(old, way))
        val kept = from.later[wayName(old, way)] ?: return this
        return SwipeSlots(orientation, table, copied, later + (to to kept))
    }

    /** 恢复默认. */
    fun without(keys: Collection<String>): SwipeSlots {
        val names = keys.flatMap { k -> SwipeWay.entries.map { wayName(k, it) } }.toSet()
        return SwipeSlots(orientation, table.filterKeys { it !in names }, copied, later - names)
    }

    /** [up] null all four, as the board crate's `set_all`: 设为长按首选、设为空. */
    fun withAll(keys: Collection<String>, up: Boolean?, slot: SwipeSlot): SwipeSlots = withAll(keys, up?.let(SwipeWay::of), slot)

    /** [way] null all four; a function key's left and right left alone (it has none). */
    fun withAll(keys: Collection<String>, way: SwipeWay?, slot: SwipeSlot): SwipeSlots =
        keys.fold(this) { s, k ->
            SwipeWay.entries.filter { (way == null || it == way) && (it.vertical || !isFunction(k)) }.fold(s) { t, w -> t.with(k, w, slot) }
        }

    fun flipped(keys: Collection<String>): SwipeSlots =
        keys.fold(this) { s, k ->
            val up = s.resolve(k, true)
            val down = s.resolve(k, false)
            s.with(k, true, down).with(k, false, up).withLater(later.filterKeys { it.substringBeforeLast('.') == k }.mapKeys { turned(it.key) })
        }

    /** Character keys by flipping the orientation; [functionKeys] each swapped explicitly (their presets have their own ways). */
    fun flippedAll(functionKeys: Collection<String>): SwipeSlots {
        val fns = (functionKeys + (keys + later.keys.map { it.substringBeforeLast('.') }).filter(::isFunction)).toSet()
        val now = fns.associateWith { resolve(it, true) to resolve(it, false) }
        val swapped = LinkedHashMap<String, SwipeSlot>()
        table.forEach { (name, slot) ->
            val key = name.substringBeforeLast('.')
            if (isFunction(key)) return@forEach
            swapped[turned(name)] = slot
        }
        return now.entries.fold(SwipeSlots(orientation.flipped, swapped, copied)) { s, (k, ways) ->
            s.with(k, true, ways.second).with(k, false, ways.first)
        }.withLater(later.mapKeys { turned(it.key) })
    }

    // a way with one has no slot set: it reads as its preset
    private fun withLater(added: Map<String, Later>) = SwipeSlots(orientation, table - added.keys, copied, later + added)

    // left and right have no preset to flip with the orientation
    private fun turned(name: String) = when (SwipeWay.ofName(name)) {
        SwipeWay.Up -> wayName(name.substringBeforeLast('.'), SwipeWay.Down)
        SwipeWay.Down -> wayName(name.substringBeforeLast('.'), SwipeWay.Up)
        else -> name
    }

    fun applied(orientation: SwipeOrientation): SwipeSlots = SwipeSlots(orientation, emptyMap(), copied)

    fun copied(name: String): SwipeSlots = SwipeSlots(orientation, table, copied + name, later)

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
        later.forEach { (name, kept) ->
            append('\n').append(name).append('\t').append(kept.value)
            if (kept.asText) append('\n').append(name).append(LOOK).append('\t').append(AS_TEXT)
            kept.label?.let { append('\n').append(name).append(LABEL).append('\t').append(KeyShortcuts.escape(it)) }
        }
    }

    // the marks are no setting: a list reset is the default with them or without
    override fun equals(other: Any?): Boolean = other is SwipeSlots && other.orientation == orientation && other.table == table && other.later == later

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

        fun wayName(key: String, way: SwipeWay) = "$key.${way.key}"

        private fun valueOf(slot: SwipeSlot): String = when (slot) {
            SwipeSlot.First -> FIRST
            SwipeSlot.Empty -> NONE
            is SwipeSlot.Text -> (if (slot.variables) VARIABLES_TEXT else TEXT) + KeyShortcuts.escape(slot.text)
            is SwipeSlot.Command -> slot.command.key
            is SwipeSlot.Press -> KeyShortcut.Press(slot.c).key
        }

        /** What a later version may store where this one knows no such command. */
        private val COMMAND_KEY = Regex("[a-z0-9_]+")

        private fun parseValue(value: String): SwipeSlot? = when {
            value == FIRST -> SwipeSlot.First
            value == NONE -> SwipeSlot.Empty
            value.startsWith(TEXT) -> text(value.removePrefix(TEXT), variables = false)
            value.startsWith(VARIABLES_TEXT) -> text(value.removePrefix(VARIABLES_TEXT), variables = true)
            else -> KeyCommand.ofKey(value)?.let { SwipeSlot.Command(it) } ?: KeyShortcut.Press.of(value)?.let { SwipeSlot.Press(it.c) }
        }

        private fun text(stored: String, variables: Boolean): SwipeSlot? =
            KeyShortcut.clip(KeyShortcuts.unescape(stored), KeyShortcut.MAX_TEXT).takeIf { it.isNotEmpty() }?.let { SwipeSlot.Text(it, variables) }

        private fun slotLine(name: String, value: String, table: MutableMap<String, SwipeSlot>, later: MutableMap<String, String>) {
            val slot = parseValue(value)
            if (slot != null) table[name] = slot else if (COMMAND_KEY.matches(value)) later[name] = value
        }

        /** The .look and .label lines onto their slots: a label is kept on a text, or on a command drawn as text, alone. */
        private fun applyLooksAndLabels(table: MutableMap<String, SwipeSlot>, asText: Set<String>, labels: Map<String, String>) {
            for (name in asText) (table[name] as? SwipeSlot.Command)?.let { table[name] = it.copy(asText = true, label = labels[name]) }
            for ((name, label) in labels) (table[name] as? SwipeSlot.Text)?.let { table[name] = it.copy(label = label) }
        }

        /** Another version's, which [parse] reads as [Default] and which is not this version's to write over. */
        fun isLater(text: String): Boolean = text.lineSequence().first().substringBefore('\t').removeSuffix("\r").let { it.startsWith(VERSION) && it != HEADER }

        // a line at its preset (a backup edited by hand) is no setting, nor a function key's left or right: it has none
        private fun isSetting(name: String, slot: SwipeSlot, orientation: SwipeOrientation): Boolean {
            val key = name.substringBeforeLast('.')
            val way = SwipeWay.ofName(name)!!
            // 空 on a key of a layout's own name is kept as the user's, though it is the default there
            val own = slot == SwipeSlot.Empty && way.vertical && KeyShortcuts.formOf(key) !in LayoutCheck.NAME_PREFIXES
            return (own || slot != SwipeSlotPreset.of(key, way, orientation)) && (way.vertical || !isFunction(key))
        }

        /**
         * Never throws: a missing or unknown header is [SwipeOrientation.FirstUp]; another version's (`@2`) is [Default]
         * whole, its lines may mean something else. Reading never rewrites the stored text, so a newer app finds its own.
         */
        fun parse(text: String): SwipeSlots {
            var orientation = SwipeOrientation.FirstUp
            val table = LinkedHashMap<String, SwipeSlot>()
            val later = LinkedHashMap<String, String>()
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
                    '/' in name && SwipeWay.ofName(name) != null -> slotLine(name, value, table, later)
                    '/' in name && name.endsWith(LOOK) && value == AS_TEXT -> asText += name.removeSuffix(LOOK)
                    '/' in name && name.endsWith(LABEL) -> SwipeSlot.labelOf(KeyShortcuts.unescape(value))?.let { labels[name.removeSuffix(LABEL)] = it }
                }
            }
            // before the preset is dropped: a preset's command drawn as text is a setting
            applyLooksAndLabels(table, asText, labels)
            val clean = table.filter { (name, slot) -> isSetting(name, slot, orientation) }
            // a way both known and not is this version's
            val kept = later.filterKeys { it !in table }.mapValues { (name, value) -> Later(value, name in asText, labels[name]) }
            return SwipeSlots(orientation, clean, copied, kept)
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
