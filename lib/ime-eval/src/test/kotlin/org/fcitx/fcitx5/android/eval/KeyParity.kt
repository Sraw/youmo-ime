/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.junit.Rule
import java.io.File
import kotlin.random.Random

/**
 * The golden files of lib/engine-rs/parity/[folder]: made-up cases and what Kotlin's code says of each. A line's fields are
 * apart by tabs, a tab, line break or backslash in one escaped. `-Pparity.record=true` writes them anew.
 * contract: read by lib/engine-rs/board/tests/keys/mod.rs.
 */
abstract class KeyParity(seed: Int, private val folder: String = "keys") {
    @get:Rule
    val golden = SameLines()

    protected val random = Random(seed)

    protected fun check(name: String, case: () -> List<String>, run: (List<String>) -> List<Any?>, cases: Int = CASES) {
        val dir = File(System.getProperty("parity.dir") ?: "../engine-rs/parity", folder)
        val input = File(dir, "$name-in.txt")
        val output = File(dir, "$name.tsv")
        val made = List(cases) { case().joinToString("\t", transform = ::escape) }
        fun said(line: String) = run(line.split('\t').map(::unescape)).joinToString("\t") { escape("$it") }
        if (System.getProperty("parity.record") == "true") {
            dir.mkdirs()
            input.writeText(made.joinToString("") { "$it\n" })
            output.writeText(made.joinToString("") { said(it) + "\n" })
        }
        golden.check(input.name, input.readText().split('\n').dropLast(1), made)
        golden.check(output.name, output.readText().split('\n').dropLast(1), input.readText().split('\n').dropLast(1).map(::said))
    }

    protected fun <T> pick(from: List<T>): T = from[random.nextInt(from.size)]

    protected fun ints(vararg from: IntRange) = from.map { "${it.random(random)}" }

    /** One [line] a step, `new` now and then and first: the script runs twice while recorded. */
    protected fun script(line: () -> String): () -> List<String> {
        var started = false
        return { listOf(if (started && random.nextInt(60) > 0) line() else "new".also { started = true }) }
    }

    private fun escape(s: String) = s.replace("\\", "\\\\").replace("\t", "\\t").replace("\n", "\\n").replace("\r", "\\r")

    private fun unescape(s: String) = Regex("\\\\(.)").replace(s) { m ->
        when (m.groupValues[1]) {
            "t" -> "\t"
            "n" -> "\n"
            "r" -> "\r"
            else -> "\\"
        }
    }

    /** Lines under a header, now and then with Windows' line ends or a character lost or put in. */
    protected fun stored(headers: List<String>, line: () -> String): String {
        val lines = listOf(pick(headers)) + List(random.nextInt(9)) { line() }
        val text = lines.joinToString(if (random.nextInt(8) == 0) "\r\n" else "\n")
        if (text.isEmpty() || random.nextInt(5) > 0) return text
        val at = random.nextInt(text.length)
        // no half of a pair: a settings file holds none
        if (text[at].isSurrogate()) return text
        return if (random.nextBoolean()) text.take(at) + pick(BREAKS) + text.drop(at) else text.removeRange(at, at + 1)
    }

    private companion object {
        const val CASES = 700
        val BREAKS = listOf("\t", "\\", "|", "\r", "\n", ":", "@", "/", " ", "\u3000", "\uFEFF", "x")
    }
}
