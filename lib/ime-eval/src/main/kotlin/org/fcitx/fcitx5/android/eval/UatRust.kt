/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.platform.Blobs
import java.io.File
import java.io.FileNotFoundException
import java.io.RandomAccessFile
import java.nio.ByteBuffer
import java.nio.channels.FileChannel
import java.util.concurrent.TimeUnit

/**
 * The UAT cases through the Rust engine (specs/rust-engine.md): each `<case>.script` the replay wrote (`uatTest` with
 * `uat.record`) run by [EngineDump] into `<case>.kotlin` and by `youmo-engine engine-dump` into `<case>.rust`, over the
 * app's data under [roots]. The Rust lines must be the Kotlin ones; the Kotlin ones are held to what the case saw
 * (`<case>.live`'s kept answers), which tells a script that does not replay the case. `report.tsv` lists each case.
 */
internal object UatRust {
    class Result(val cases: Int, val stopped: Int, val unlike: Int, val mismatched: Int)

    fun run(dir: File, rust: File, roots: List<File>, out: Appendable): Result {
        val scripts = dir.listFiles { f -> f.name.endsWith(SCRIPT) }.orEmpty().sortedBy { it.name }
        val blobs = mapped(roots)
        val kotlinStart = System.nanoTime()
        for (s in scripts) {
            val lines = s.readLines()
            val text = StringBuilder()
            try {
                EngineDump.run(blobs, lines.asSequence(), text)
            } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
                text.append("#error\t").append(e.toString().replace('\n', ' ')).append('\n')
            }
            File(dir, s.name.removeSuffix(SCRIPT) + ".kotlin").writeText(text.toString())
        }
        val kotlinMs = (System.nanoTime() - kotlinStart) / 1_000_000
        val rustStart = System.nanoTime()
        val pinyin = roots.map { File(it, InputMethodCatalog.PINYIN_DATA) }.firstOrNull { it.isFile }
            ?: error("no ${InputMethodCatalog.PINYIN_DATA} under $roots")
        val process = ProcessBuilder(rust.path, "engine-dump", pinyin.path, dir.path, roots.joinToString(":") { it.path })
            .redirectErrorStream(true).redirectOutput(File(dir, "rust.log")).start()
        if (!process.waitFor(RUST_MINUTES, TimeUnit.MINUTES)) {
            // left running it would hold the scripts directory and race the next run
            process.destroyForcibly().waitFor()
            error("youmo-engine still running after $RUST_MINUTES minutes")
        }
        val rustMs = (System.nanoTime() - rustStart) / 1_000_000
        check(process.exitValue() == 0) { "youmo-engine failed: ${File(dir, "rust.log").readText().takeLast(LOG_TAIL)}" }

        var stopped = 0
        var unlike = 0
        var mismatched = 0
        var lineCount = 0L
        val reasons = HashMap<String, Int>()
        File(dir, "report.tsv").bufferedWriter().use { report ->
            report.append("case\tscript lines\tstopped\tkotlin as seen\trust as kotlin\n")
            for (s in scripts) {
                val name = s.name.removeSuffix(SCRIPT)
                val script = s.readLines().filter { it.isNotBlank() }
                val kotlin = File(dir, "$name.kotlin").readLines()
                val rustLines = File(dir, "$name.rust").takeIf { it.isFile }?.readLines().orEmpty()
                val live = File(dir, "$name.live").takeIf { it.isFile }?.readLines().orEmpty()
                val stop = File(dir, "$name.stopped").takeIf { it.isFile }?.readText()?.trim()
                if (stop != null) {
                    stopped++
                    reasons.merge(stop, 1, Int::plus)
                }
                lineCount += kotlin.size
                val seen = seenDiff(script, live, kotlin)
                if (seen != null) unlike++
                val parity = firstDiff(kotlin, rustLines)
                if (parity != null) {
                    mismatched++
                    out.append("MISMATCH $name at line ${parity.first + 1}:\n  kotlin: ${parity.second}\n  rust:   ${parity.third}\n")
                }
                report.append("$name\t${script.size}\t${stop ?: "-"}\t${seen ?: "same"}\t${parity?.let { "line ${it.first + 1}" } ?: "same"}\n")
            }
        }
        out.append("cases ${scripts.size}, ${lineCount} lines; scripts stopped short ${stopped}; Kotlin's replay unlike what the case saw $unlike; Rust unlike Kotlin $mismatched\n")
        reasons.entries.sortedByDescending { it.value }.forEach { (r, n) -> out.append("  stopped: $r ×$n\n") }
        out.append("Kotlin engine-dump ${kotlinMs} ms, Rust engine-dump ${rustMs} ms (one process, data read once)\n")
        return Result(scripts.size, stopped, unlike, mismatched)
    }

    // each data file mapped once, as UatEngines maps the app's
    private fun mapped(roots: List<File>): Blobs {
        val cache = HashMap<String, ByteBuffer>()
        return Blobs { name ->
            cache.getOrPut(name) {
                val file = roots.map { File(it, name) }.firstOrNull { it.isFile } ?: throw FileNotFoundException(name)
                RandomAccessFile(file, "r").use { it.channel.map(FileChannel.MapMode.READ_ONLY, 0, it.length()) }
            }.duplicate()
        }
    }

    /** The first line where [a] and [b] part: its index and both lines (`<end>` past one's end); null if the same. */
    fun firstDiff(a: List<String>, b: List<String>): Triple<Int, String, String>? {
        val n = maxOf(a.size, b.size)
        for (i in 0 until n) {
            val x = a.getOrElse(i) { END }
            val y = b.getOrElse(i) { END }
            if (x != y) return Triple(i, x, y)
        }
        return null
    }

    /**
     * Where the Kotlin dump's answers part from the [live] ones the case kept (`~kept` blocks), as `line n`; null if
     * none do. Both are split at the [script]'s lines, which each echoes in turn.
     */
    fun seenDiff(script: List<String>, live: List<String>, kotlin: List<String>): String? {
        val seen = blocks(script, live)
        val replayed = blocks(script, kotlin)
        for (i in script.indices) {
            val kept = seen.getOrNull(i) ?: break
            if (kept.firstOrNull() == KEPT) {
                val answer = replayed.getOrNull(i) ?: return "line ${i + 1} not replayed"
                if (kept.drop(1) != answer) return "line ${i + 1}"
            }
        }
        return null
    }

    // the answer lines after each script line's echo
    private fun blocks(script: List<String>, out: List<String>): List<List<String>> {
        val blocks = ArrayList<MutableList<String>>()
        var k = 0
        for (line in out) {
            if (k < script.size && line == script[k]) {
                blocks += ArrayList<String>()
                k++
            } else {
                blocks.lastOrNull()?.add(line)
            }
        }
        return blocks
    }

    private const val SCRIPT = ".script"
    private const val KEPT = "~kept"
    private const val END = "<end>"
    private const val RUST_MINUTES = 30L
    private const val LOG_TAIL = 2000
}
