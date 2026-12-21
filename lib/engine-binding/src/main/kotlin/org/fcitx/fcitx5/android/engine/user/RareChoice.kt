/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.user

import org.fcitx.fcitx5.android.engine.data.CharLevels
import org.fcitx.fcitx5.android.engine.data.CharLevel
import org.fcitx.fcitx5.android.engine.rs.ffi.RsRareChange
import org.fcitx.fcitx5.android.engine.rs.ffi.RsRareChoice
import org.fcitx.fcitx5.android.engine.rs.ffi.rareChoiceFormat
import org.fcitx.fcitx5.android.engine.rs.ffi.rareChoiceRead

/**
 * The user's 生僻字屏蔽 choice: [on], the [groups] held whole, and per-character [allow]/[block] exceptions; its file is
 * read and written by the engine's rules. A [newer] file is off and never overwritten.
 */
class RareChoice private constructor(private val of: RsRareChoice) {

    val on: Boolean get() = of.on
    val groups: Set<CharLevel> = of.groups.mapTo(LinkedHashSet(), CharLevel::valueOf)
    val allow: Set<Int> = of.allow.toSet()
    val block: Set<Int> = of.block.toSet()
    val newer: Boolean get() = of.newer

    fun holdsGroup(level: CharLevel): Boolean = level in CharLevel.GRID && level in groups

    /** Whether [codePoint] in [level] is held back: never L1, L2 or ungrouped; else [block] holds, [allow] lets through (both: held), else its group. */
    fun holds(codePoint: Int, level: CharLevel?): Boolean = when {
        level == null || level !in CharLevel.GRID -> false
        codePoint in block -> true
        codePoint in allow -> false
        else -> level in groups
    }

    /** The characters of [text] held back, each once, in its order. */
    fun heldIn(text: String, levels: CharLevels): List<String> =
        if (!on) emptyList() else text.codePoints().distinct().filter { holds(it, levels.of(it)) }.toArray().map(Character::toString)

    sealed class Change {
        data class On(val on: Boolean) : Change()

        data class Group(val level: CharLevel, val held: Boolean) : Change()

        data class One(val codePoint: Int, val held: Boolean) : Change()

        /** 恢复默认: [CharLevel.EXT] alone, no exceptions, no unknown groups or lines; the switch as it is. */
        data object Reset : Change()
    }

    /** This choice with [changes] applied in turn; exceptions that now agree with their group are dropped. Not for a [newer] one. */
    fun with(changes: List<Change>, levels: CharLevels): RareChoice {
        check(!newer) { "rare characters: a later version's file, not written over" }
        val told = changes.map {
            when (it) {
                is Change.On -> RsRareChange.On(it.on)
                is Change.Group -> RsRareChange.Group(it.level.name, it.held)
                is Change.One -> RsRareChange.One(it.codePoint, it.held)
                Change.Reset -> RsRareChange.Reset
            }
        }
        return RareChoice(dictionaryCall { levels.read { it.changed(of, told) } })
    }

    fun format(): String = dictionaryCall { rareChoiceFormat(of) }

    override fun equals(other: Any?) = other is RareChoice && of == other.of

    override fun hashCode() = of.hashCode()

    override fun toString() = if (newer) "RareChoice(newer)" else format()

    companion object {
        val NONE by lazy { parse("") }

        fun parse(text: String) = RareChoice(dictionaryCall { rareChoiceRead(text) })
    }
}
