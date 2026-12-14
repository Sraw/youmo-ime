/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene

import org.fcitx.fcitx5.android.scene.rules.KeyMarks
import kotlin.test.Test
import kotlin.test.assertTrue

/**
 * With no mark of the user's, every board in every form draws its built-in marks as committed, for every place
 * the two ways' marks may be put: what gives way to a user's mark only ever moves for one. The data file's header names
 * the commit the hashes were recorded at; record anew (-Psnapshots.record=true, with the snapshots) only
 * for a change reviewed as meant, its reason in the commit, else this stops proving the built-in marks unchanged.
 */
class BuiltInMarksAsBeforeTest {

    private val boards = listOf("qwerty", "nine", "k14", "k18", "zhuyin", "zhuyin-nine", "number", "symbols")

    // left and right: drawn by the Rust scene alone
    private val upDown = KeyMarks.At.entries - KeyMarks.At.Left - KeyMarks.At.Right
    private val places = upDown.flatMap { up -> upDown.filter { it != up || it == KeyMarks.At.None }.map { up to it } }

    private fun line(board: String, form: String): String {
        val env = Forms.env(board, Forms.all.getValue(form))
        val hashes = places.map { (up, down) ->
            hash(SceneText.of(Forms.scene(board, env.copy(marks = env.marks.copy(upAt = up, downAt = down)))))
        }
        return "$board $form ${hashes.joinToString(" ")}"
    }

    @Test
    fun builtInMarksAreDrawnAsBefore() {
        val path = "$TEST_DATA/built-in-marks.txt"
        val header = "# recorded at c474e75e9 (Return's 换行 menu item); record anew only for a reviewed change, its reason in the commit. " +
            "board form, then a hash of the scene for each up/down place: " + places.joinToString(" ") { (u, d) -> "${u.name}/${d.name}" }
        val lines = listOf(header) + boards.flatMap { b -> Forms.all.keys.map { f -> line(b, f) } }
        if (recording()) return writeText(path, lines.joinToString("\n", postfix = "\n"))
        val committed = readText(path)?.lines()?.filter { it.isNotEmpty() } ?: error("no $path: run the JVM tests with -Psnapshots.record=true")
        val changed = lines.zip(committed).filter { (now, was) -> now != was }.map { (now, was) ->
            val n = now.split(" ")
            val w = was.split(" ")
            "${n[0]} in form ${n[1]}, up at / down at: " +
                places.indices.filter { n.getOrNull(it + 2) != w.getOrNull(it + 2) }.joinToString { "${places[it].first}/${places[it].second}" }
        }
        assertTrue(
            changed.isEmpty() && lines.size == committed.size,
            "built-in marks drawn otherwise (Forms.scene of the board, form and places below; SnapshotTest shows the default places):\n" +
                changed.joinToString("\n"),
        )
    }

    // FNV-1a over UTF-16 units, so the JVM and JS agree
    private fun hash(s: String): String {
        var h = 0x811c9dc5L
        for (c in s) h = ((h xor c.code.toLong()) * 0x01000193L) and 0xffffffffL
        return h.toString(16).padStart(8, '0')
    }
}
