/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.junit.Assert.assertArrayEquals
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

        /** The example that answers it. */
        val program: String get() = "sameness"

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
    fun layoutsAsked() = asked("layouts-asked", LayoutDoorSameness::case)

    @Test
    fun themesAsked() = asked("themes-asked", ThemeDoorSameness::case)

    @Test
    fun looksAsked() = asked("looks-asked", LookDoorSameness::case)

    @Test
    fun iconsAndSoundsAsked() = asked("media-asked", MediaDoorSameness::case)

    /** The app's way in: whole files, sealed ones, refused ones. */
    @Test
    fun skinsThroughTheDoor() {
        val differ = (0 until count).filter { i -> SkinDoorSameness.made(i).let { (file, name) -> SkinDoorSameness.differs(file, name) } }
        assertTrue("${differ.size} of $count differ: ${differ.take(DIFFER_TOLD)}", differ.isEmpty())
    }

    @Test
    fun realSkinsThroughTheDoor() {
        val skins = System.getenv("YOUMO_SKINS")
        assumeTrue("YOUMO_SKINS names no folder of real skins", skins != null)
        val files = File(skins!!).walk().filter { it.isFile }.sortedBy { it.path }.toList()
        val differ = files.indices.filter { SkinDoorSameness.differs(files[it].readBytes(), files[it].name) }
        File(work, "real-door.txt").writeText("${files.size} files, those refused by both or by Kotlin alone: ${SkinDoorSameness.told}\n")
        // by number: whose they are is not for a log
        assertTrue("${differ.size} of ${files.size} differ: ${differ.take(DIFFER_TOLD)}", differ.isEmpty())
    }

    // [SceneFiles]' answers beside Kotlin's; those that differ are written out, input first
    private fun asked(name: String, cases: (Int) -> List<DoorCase>) {
        val folder = File(work, name).apply {
            deleteRecursively()
            mkdirs()
        }
        val held = sortedMapOf<String, Int>()
        val differ = ArrayList<String>()
        for (i in 0 until count) {
            for (c in cases(i)) {
                held.merge("${c.what} ${c.kotlin.takeWhile { it.isLetter() }}", 1, Int::plus)
                if (c.kotlin == c.rust) continue
                differ += "${c.what} $i"
                File(folder, "${c.what}-$i.txt").writeText("${c.input}\n==== Kotlin\n${c.kotlin}\n==== Rust\n${c.rust}\n")
            }
        }
        File(work, "$name.txt").writeText(held.entries.joinToString("") { (what, n) -> "$n\t$what\n" })
        assertTrue("${differ.size} of ${held.values.sum()} differ, in $folder: ${differ.take(DIFFER_TOLD)}", differ.isEmpty())
    }

    @Test
    fun defaultMarks() = hold("marks", MarkSameness)

    @Test
    fun skinZips() = hold("zips", ZipSameness)

    /** Java's table; Android's was held to it on emulators of 10 and 16. */
    @Test
    fun oldChineseTexts() = hold("gb18030", Gb18030Sameness)

    @Test
    fun pictures() {
        val folder = SamenessFolder(File(work, "png")).apply { clear() }
        val pictures = List(count) { PngSameness.picture(it) }
        val made = made(PngSameness, folder.dir, pictures.map { PngSameness.case(it, folder) })
        for ((i, png) in made.withIndex()) assertArrayEquals("picture $i", pictures[i].argb, PngSameness.read(png).argb)
    }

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
        val made = made(part, dir, run)
        val kotlin = File(dir, "kotlin.txt")
        kotlin.writeText(run.joinToString("") { line(it.answer) })
        // read back: half a surrogate pair is written `?`
        val differ = kotlin.readLines().zip(made).withIndex().filter { (_, v) -> v.first != v.second }
        assertTrue(
            "${part.kind}: ${differ.size} of ${run.size} differ, in $dir:\n" +
                differ.take(TOLD).joinToString("\n") { (i, v) -> "case ${before + i} (line ${i + 1}): ${difference(part, v.first, v.second)}" },
            differ.isEmpty(),
        )
    }

    // Rust's answers, a line a case
    private fun made(part: Part, dir: File, run: List<Case>): List<String> {
        File(dir, "cases.txt").writeText(run.joinToString("") { line(listOf(part.kind) + it.fields) })
        val p = ProcessBuilder(File(System.getProperty("sameness.programs"), part.program).path, dir.path).redirectErrorStream(true).start()
        val said = p.inputStream.bufferedReader().readText()
        assertEquals(said, 0, p.waitFor())
        return File(dir, "rust.txt").readLines().also { assertEquals("$dir: lines", run.size, it.size) }
    }

    // `ok`, `name`, or why not
    private fun outcome(c: Case) = (c.answer[0].substringBefore('\n').split('\t') + c.answer.getOrElse(1) { "" }).let { if (it[0] == "error") it[1] else it[0] }.take(OUTCOME)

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
        const val DIFFER_TOLD = 20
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
