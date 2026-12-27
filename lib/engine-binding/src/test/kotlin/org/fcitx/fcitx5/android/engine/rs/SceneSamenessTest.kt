/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Test
import java.io.File

/**
 * Rust and Kotlin make the same of the same input: each part's cases are written to a folder with Kotlin's answers, the
 * scene crate's `examples/sameness.rs` answers them there too, and the two are compared a case at a time. The cases are
 * made up and spoiled from a fixed seed, `-Psameness.count=<n>` of each part; `YOUMO_SKINS=<folder>` adds real skins,
 * told by number only. contract: the folder's files are read by lib/engine-rs/scene/examples/sameness.rs.
 */
class SceneSamenessTest {
    /** [fields] a case's input, for the program's `answer` of its [Part.kind], [answer] what Kotlin makes of it. */
    class Case(val fields: List<String>, val answer: List<String>)

    interface Part {
        val kind: String

        /** Whose names and texts are not for a log. */
        val private: Boolean get() = false

        /** Made one by one as they are asked for, what goes with each written to [folder] before it is given. */
        fun cases(count: Int, folder: SamenessFolder): Sequence<Case>
    }

    private val work = File(System.getProperty("sameness.dir")!!)
    private val count = System.getProperty("sameness.count")!!.toInt()

    @Test
    fun sogouKeys() = hold("sogou-key", SogouKeys)

    @Test
    fun looks() = hold("looks", LookSameness)

    @Test
    fun skins() = hold("skins", SkinSameness)

    @Test
    fun sealedSogouSkins() = hold("sogou", SogouSameness)

    @Test
    fun realSkins() {
        val skins = System.getenv("YOUMO_SKINS")
        assumeTrue("YOUMO_SKINS names no folder of real skins", skins != null)
        hold("real", RealSkinSameness(File(skins!!)))
    }

    // the files of [name]'s cases stay where they differ, to be run by hand
    private fun hold(name: String, part: Part) {
        val folder = SamenessFolder(File(work, name))
        val outcomes = sortedMapOf<String, Int>()
        val cases = part.cases(count, folder).iterator()
        var held = 0
        folder.clear()
        // a run at a time: all the skins' pictures unpacked would fill a disk
        val run = ArrayList<Case>(RUN)
        while (cases.hasNext()) {
            run += cases.next()
            if (run.size < RUN && cases.hasNext()) continue
            compare(part, folder.dir, run, held)
            for (c in run) outcomes.merge(outcome(c), 1, Int::plus)
            held += run.size
            run.clear()
            folder.clear()
        }
        assertTrue("$name: no cases", held > 0)
        File(work, "$name.txt").writeText("$held cases\n" + outcomes.entries.joinToString("") { (what, n) -> "$n\t${escaped(what)}\n" })
    }

    private fun compare(part: Part, dir: File, run: List<Case>, before: Int) {
        File(dir, "cases.txt").writeText(run.joinToString("") { line(listOf(part.kind) + it.fields) })
        val kotlin = File(dir, "kotlin.txt")
        kotlin.writeText(run.joinToString("") { line(it.answer) })
        val p = ProcessBuilder(System.getProperty("sameness.program"), dir.path).redirectErrorStream(true).start()
        val said = p.inputStream.bufferedReader().readText()
        assertEquals(said, 0, p.waitFor())
        val made = File(dir, "rust.txt").readLines()
        assertEquals("$dir: lines", run.size, made.size)
        // read back: half a surrogate pair is written `?`
        val differ = kotlin.readLines().zip(made).withIndex().filter { (_, v) -> v.first != v.second }
        assertTrue(
            "${part.kind}: ${differ.size} of ${run.size} differ, in $dir:\n" +
                differ.take(TOLD).joinToString("\n") { (i, v) -> "case ${before + i} (line ${i + 1}): ${difference(part, v.first, v.second)}" },
            differ.isEmpty(),
        )
    }

    // `ok`, `name`, or why not
    private fun outcome(c: Case) = c.answer[0].substringBefore('\n').split('\t').take(2).let { if (it[0] == "error") it[1] else it[0] }.take(OUTCOME)

    private fun difference(part: Part, kotlin: String, rust: String): String {
        val at = kotlin.commonPrefixWith(rust).length
        if (part.private) return "from character $at"
        fun near(s: String) = s.substring(maxOf(0, at - NEAR), minOf(s.length, at + NEAR))
        return "\n  Kotlin ${near(kotlin)}\n  Rust   ${near(rust)}"
    }

    private fun line(fields: List<String>) = fields.joinToString("\t", postfix = "\n", transform = ::escaped)

    private companion object {
        const val RUN = 100
        const val TOLD = 5
        const val NEAR = 80
        const val OUTCOME = 40

        // as youmo-golden's
        fun escaped(s: String) =
            s.replace("\\", "\\\\").replace("\t", "\\t").replace("\n", "\\n").replace("\r", "\\r")
    }
}

/** What a run of cases needs beside their fields, for the program to read. */
class SamenessFolder(val dir: File) {
    private val blobs = File(dir, "blobs")
    private val handed = File(dir, "handed")

    fun clear() {
        dir.deleteRecursively()
        blobs.mkdirs()
        handed.mkdirs()
    }

    /** [bytes]' name in the folder. */
    fun blob(bytes: ByteArray): String = hash(bytes).also { name ->
        File(blobs, name).let { if (!it.exists()) it.writeBytes(bytes) }
    }

    /** That the platform makes of [bytes] what follows [head] (0 nothing, 1 [made], 2 it throws, 3 past the limit). */
    fun handed(what: String, bytes: ByteArray, head: Char, made: ByteArray = ByteArray(0)) =
        File(handed, "$what-${hash(bytes)}").outputStream().buffered().use {
            it.write(head.code)
            it.write(made)
        }

    companion object {
        private const val FNV_START = -0x340d631b7bdddcdbL
        private const val FNV_PRIME = 0x100000001b3L

        fun hash(b: ByteArray): String =
            java.lang.Long.toHexString(b.fold(FNV_START) { h, x -> (h xor (x.toLong() and 0xFF)) * FNV_PRIME }).padStart(16, '0')
    }
}
