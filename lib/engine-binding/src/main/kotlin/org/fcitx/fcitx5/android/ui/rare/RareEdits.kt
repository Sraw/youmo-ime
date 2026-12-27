/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.rare

import org.fcitx.fcitx5.android.core.CoreLog
import org.fcitx.fcitx5.android.engine.data.CharLevel
import org.fcitx.fcitx5.android.engine.data.CharLevels
import org.fcitx.fcitx5.android.engine.user.RareCells
import org.fcitx.fcitx5.android.engine.user.RareChoice
import org.fcitx.fcitx5.android.engine.user.RareChoice.Change
import java.io.IOException

/**
 * 生僻字屏蔽's page as edited: [changes] over the choice read, saved on stop over the file as it is then; each but the switch
 * undoable. Counted as it is made: @throws IOException where the engine cannot.
 */
class RareEdits(private val cells: RareCells, private val levels: CharLevels, read: RareChoice) {

    private val grid get() = cells.grid

    var choice: RareChoice = read
        private set

    private val made = ArrayList<Change>()

    /** None: nothing to save. */
    val changes: List<Change> get() = made

    /** A later version's file: nothing may change. */
    val readOnly: Boolean get() = choice.newer

    // a step taken before a save is no more to take back
    private var saves = 0

    /** The choice before it and how many changes there were. */
    class Undo internal constructor(internal val before: RareChoice, internal val count: Int, internal val saves: Int)

    private fun apply(vararg changes: Change): Undo {
        check(!readOnly) { "a later version's file" }
        val undo = Undo(choice, made.size, saves)
        choice = choice.with(changes.asList(), levels)
        made += changes
        return undo
    }

    fun setOn(on: Boolean) {
        apply(Change.On(on))
    }

    fun held(i: Int): Boolean = choice.holds(grid.chars[i], grid.level(i))

    fun toggle(i: Int): Undo = apply(Change.One(grid.chars[i], !held(i)))

    /** One undo for them all. */
    fun set(cells: Collection<Int>, held: Boolean): Undo = apply(*cells.map { Change.One(grid.chars[it], held) }.toTypedArray())

    fun setGroup(level: CharLevel, held: Boolean): Undo = apply(Change.Group(level, held))

    /** 恢复默认: 扩展 B alone, no exceptions. */
    fun reset(): Undo = apply(Change.Reset)

    /** False, nothing done, for one made before the last save. */
    fun undo(undo: Undo): Boolean {
        if (undo.saves != saves) return false
        choice = undo.before
        while (made.size > undo.count) made.removeAt(made.size - 1)
        return true
    }

    /** Changes made since (the page made anew while the save ran) laid over [file], still to save. */
    fun saved(file: RareChoice, sent: Int) {
        val later = made.drop(sent)
        // first: a save it throws on leaves the page's changes as they were, as the Rust core does
        val next = file.with(later, levels)
        made.clear()
        made += later
        choice = next
        saves++
    }

    enum class Box { ALL, SOME, NONE }

    // held cells by level, counted once a choice: the page asks a dozen times a step
    private var countedFor = read
    private var counts = cells.held(read)

    private fun counts(): IntArray {
        val c = choice
        if (countedFor !== c) {
            countedFor = c
            try {
                counts = cells.held(c)
            } catch (e: IOException) {
                // the last count stays: a tap on the page has nowhere to throw to
                CoreLog.e("rare characters: not counted: $e")
            }
        }
        return counts
    }

    fun heldIn(level: CharLevel): Int = counts()[level.ordinal]

    fun box(level: CharLevel): Box {
        val held = heldIn(level)
        return when (held) {
            0 -> Box.NONE
            cells.sorted[level]?.size -> Box.ALL
            else -> Box.SOME
        }
    }

    /** 「已屏蔽 N 个字」: off counts none, whatever the phone can draw. */
    fun heldCount(): Int = if (!choice.on || choice.newer) 0 else counts().sum()
}
