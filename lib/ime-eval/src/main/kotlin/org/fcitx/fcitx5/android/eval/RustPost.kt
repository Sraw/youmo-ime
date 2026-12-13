/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import java.io.File
import java.util.concurrent.TimeUnit

/**
 * `voice-post --engine rust`: the clips typed by youmo-voice, through the Rust engine's command line (`youmo-engine
 * voice-post`, whose doc says the lines), the scores still [VoicePostRun]'s so the two engines' rows compare as they are.
 * contract: lib/engine-rs/cli/src/voice_post.rs reads and writes these lines.
 */
internal object RustPost {

    private const val MINUTES = 10L

    private fun escape(s: String) = s.replace("\\", "\\\\").replace("\t", "\\t").replace("\n", "\\n").replace("\r", "\\r")

    private fun unescape(s: String): String {
        val out = StringBuilder()
        var i = 0
        while (i < s.length) {
            val c = s[i++]
            if (c != '\\' || i == s.length) {
                out.append(c)
                continue
            }
            out.append(when (val e = s[i++]) { 't' -> '\t'; 'n' -> '\n'; 'r' -> '\r'; else -> e })
        }
        return out.toString()
    }

    private fun List<String>.joined() = joinToString("\u001f")

    fun typed(rust: File, talks: List<VoicePostRun.Talk>, polish: VoicePostRun.Polish?, writing: VoicePostRun.Writing): List<VoicePostRun.Typed> {
        val input = File.createTempFile("voice-post", ".tsv")
        val log = File.createTempFile("voice-post", ".log")
        try {
            input.bufferedWriter().use { w ->
                val tags = polish?.tags
                w.append(listOf(
                    "${polish?.guard ?: true}", "${polish?.addMarks ?: true}", "${writing.units}",
                    tags?.ops.orEmpty().joined(), tags?.afters.orEmpty().joined(), tags?.nums.orEmpty().joined(), writing.rules,
                ).joinToString("\t", transform = ::escape)).append('\n')
                for (k in talks) {
                    val fields = mutableListOf(k.stretches.map { it.raw }.joined(), k.putIn.joined())
                    k.clip.tagged?.let { t ->
                        fields += String(t.text, 0, t.text.size)
                        fields += t.labels.op.joinToString(",")
                        fields += t.labels.after.joinToString(",")
                        fields += t.labels.num.joinToString(",")
                        fields += k.swaps.joinToString(",") { "${VoicePostRun.swapPut(it)}:${VoicePostRun.swapHeard(it)}" }
                    }
                    w.append(fields.joinToString("\t", transform = ::escape)).append('\n')
                }
            }
            val out = File.createTempFile("voice-post", ".out")
            try {
                val process = ProcessBuilder(rust.path, "voice-post", input.path).redirectOutput(out).redirectError(log).start()
                if (!process.waitFor(MINUTES, TimeUnit.MINUTES)) {
                    process.destroyForcibly().waitFor()
                    throw VoicePostRun.BadInput("youmo-engine voice-post still running after $MINUTES minutes")
                }
                if (process.exitValue() != 0) throw VoicePostRun.BadInput("youmo-engine voice-post failed: ${log.readText().trim()}")
                val lines = out.readLines()
                check(lines.size == talks.size) { "youmo-engine voice-post typed ${lines.size} clips of ${talks.size}" }
                return lines.map { line ->
                    val (text, rewrites, unfound) = line.split('\t')
                    VoicePostRun.Typed(unescape(text), rewrites.toInt(), unfound.toInt())
                }
            } finally {
                out.delete()
            }
        } finally {
            input.delete()
            log.delete()
        }
    }
}
