/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import java.io.File

/** What is decided here and in the Rust crates both, held to the table their tests are held to (lib/engine-rs/parity's [name]): [run] on each line's fields, null for a line of something else. */
fun assertParity(name: String, run: (List<String>) -> List<Any?>?) {
    val dir = File("../engine-rs/parity")
    val lines = File(dir, "$name-in.txt").readLines().zip(File(dir, "$name.tsv").readLines())
    val held = lines.count { (line, answer) ->
        val made = run(line.split('\t').map(::unescaped)) ?: return@count false
        assertEquals(line, answer.split('\t').map(::unescaped), made.map { "$it" })
        true
    }
    assertTrue("nothing of $name", held > 0)
}

private fun unescaped(s: String) = Regex("""\\(.)""").replace(s) { m -> mapOf("t" to "\t", "n" to "\n", "r" to "\r")[m.groupValues[1]] ?: m.groupValues[1] }
