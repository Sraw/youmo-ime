/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.pet

import org.fcitx.fcitx5.android.input.shortcut.KeyCommand

/**
 * What tapping, double-tapping and swiping the pet run (`pet_actions`, an app setting: a theme only says how the pet
 * looks): [HEADER] then `gesture<TAB>command key` lines, none for nothing. A line this version cannot read is written
 * back as it was, so a backup restored to an older version loses nothing. [parse] never throws.
 */
class PetActionStore private constructor(
    private val lines: Map<String, String>,
    /** A later version's: read as none and never written over. */
    val newer: Boolean,
    private val newerText: String? = null,
) {
    enum class Gesture(val id: String) { TAP("tap"), DOUBLE("double"), SWIPE("swipe") }

    /** The command [g] runs, null for none or one this version does not offer the pet. */
    operator fun get(g: Gesture): KeyCommand? = lines[g.id]?.let(KeyCommand::ofKey)?.takeIf { it in OFFERED }

    val isEmpty: Boolean get() = Gesture.entries.none { get(it) != null }

    fun with(g: Gesture, command: KeyCommand?): PetActionStore {
        if (newer) return this
        val kept = LinkedHashMap(lines)
        if (command == null) kept.remove(g.id) else kept[g.id] = command.key
        return PetActionStore(kept, newer = false)
    }

    fun serialize(): String = newerText ?: buildString {
        append(HEADER)
        for ((k, v) in lines) append('\n').append(k).append('\t').append(v)
    }

    // a later version's text is what is written back, so two of them differ by it
    override fun equals(other: Any?): Boolean = other is PetActionStore && other.lines == lines && other.newer == newer && other.newerText == newerText

    override fun hashCode(): Int = 31 * lines.hashCode() + newerText.hashCode()

    companion object {
        const val HEADER = "@1"

        /**
         * What a pet can run, in the picker's order: the panels first (a wrong one is closed again), 清除 last. Not 划动选择
         * (only a swipe across a key selects) nor the strokes (one stroke off the keys means nothing).
         */
        val OFFERED: List<KeyCommand> = KeyCommand.entries.filter { it.group == KeyCommand.Group.Panel } +
            KeyCommand.entries.filter { it.group == KeyCommand.Group.Switch } +
            KeyCommand.entries.filter { it.group == KeyCommand.Group.Edit && it != KeyCommand.SwipeSelect && it != KeyCommand.Clear } +
            KeyCommand.Clear

        val Empty = PetActionStore(emptyMap(), newer = false)

        fun parse(text: String?): PetActionStore {
            val (lines, newer) = PetLines.parse(text, HEADER) ?: return Empty
            if (newer) return PetActionStore(emptyMap(), newer = true, newerText = text)
            val read = LinkedHashMap<String, String>()
            for (parts in lines) if (parts.size == 2 && parts[0].isNotEmpty() && parts[1].isNotEmpty()) read[parts[0]] = parts[1]
            return PetActionStore(read, newer = false)
        }
    }
}

/** The `@1` text both pet settings are: its tab-split lines after the header, and whether a later version wrote it. */
internal object PetLines {
    private val VERSION = Regex("@([0-9]+)")

    fun parse(text: String?, header: String): Pair<List<List<String>>, Boolean>? {
        val lines = text?.trimStart { it.isWhitespace() || it == '﻿' }?.lines() ?: return null
        val digits = VERSION.matchEntire(lines.first().trimEnd())?.groupValues?.get(1) ?: return null
        // past an Int is still a later version's, never one to write over
        if ((digits.toIntOrNull() ?: Int.MAX_VALUE) > header.drop(1).toInt()) return emptyList<List<String>>() to true
        return lines.drop(1).map { it.trimEnd('\r').split('\t') } to false
    }
}
