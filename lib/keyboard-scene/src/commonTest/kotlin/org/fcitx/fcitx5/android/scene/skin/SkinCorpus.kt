/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene.skin

import org.fcitx.fcitx5.android.scene.TEST_DATA
import org.fcitx.fcitx5.android.scene.appendText
import org.fcitx.fcitx5.android.scene.layout.LayoutCheck
import org.fcitx.fcitx5.android.scene.readText
import org.fcitx.fcitx5.android.scene.recording
import org.fcitx.fcitx5.android.scene.writeText
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * The tests' conversions through [SkinConverter.convert] on the fake platforms, written (-Psnapshots.record=true) to
 * data/skin-corpus as input (the files' bytes in blobs/) and result: the Rust port (lib/engine-rs/scene, tests/skin_corpus.rs) converts each again
 * and must write the same result, byte for byte. Delete the folder before recording anew: a case no test makes stays.
 * The parts the tests call themselves ([yaml], [json], [compose], [layout]) go to parts/<kind>.txt, a line a call.
 * Not recording, each call must find itself recorded as it comes out now: a Kotlin change not recorded anew fails here,
 * not silently in the Rust test.
 */
object SkinCorpus {
    fun convert(files: Map<String, ByteArray>, platform: SkinPlatform, fileName: String): SkinConversion {
        val kind = kind(platform) ?: return SkinConverter.convert(files, platform, fileName)
        val result = try {
            SkinConverter.convert(files, platform, fileName)
        } catch (e: SkinError) {
            record(kind, files, fileName, "error\t${e.reason}\t${detail(e)}\n")
            throw e
        }
        record(kind, files, fileName, result(result))
        return result
    }

    /** [files] in the corpus too, for a test that reads them by their reader alone: what is made of them, or why nothing. */
    fun hold(files: Map<String, ByteArray>) {
        try {
            convert(files, SkinFixtures.Platform(), "file")
        } catch (_: SkinError) {
            // recorded as any other
        }
    }

    // only the fixtures' platforms, which the Rust test makes too
    private fun kind(p: SkinPlatform): String? = when (p::class) {
        SkinFixtures.Platform::class -> "plain\t${(p as SkinFixtures.Platform).maxPixels}"
        SogouFixtures.Sealed::class -> "sealed\t${(p as SogouFixtures.Sealed).inner.maxPixels}"
        else -> null
    }

    // a runtime exception caught (Rust: a panic) says only that: its message is the platform's own
    private fun detail(e: SkinError) = when {
        e.reason != SkinError.Reason.BROKEN -> e.detail
        e.cause != null -> "caught"
        else -> e.detail
    }

    private fun record(kind: String, files: Map<String, ByteArray>, fileName: String, result: String) {
        val input = buildString {
            append("platform\t$kind\nfile\t$fileName\n")
            files.forEach { (n, b) -> append("in\t$n\t${blob(b)}\n") }
        }
        val path = "$TEST_DATA/skin-corpus/${fnv(input.encodeToByteArray()).toULong().toString(16).padStart(16, '0')}.txt"
        if (recording()) return writeText(path, "$input===\n$result")
        val committed = readText(path)
        assertTrue(committed != null, "no $path: run the JVM tests with -Psnapshots.record=true")
        assertEquals(committed, "$input===\n$result", "$path differs: review, then record anew")
    }

    fun yaml(text: String): Any? = SkinYaml.parse(text).also { part("yaml", listOf(text), listOf(tree(it))) }

    fun json(text: String): Any? = SkinJson.parse(text).also { part("json", listOf(text), listOf(tree(it))) }

    /** [RimeCompose] of [main] (its id `main`) with [others] by id, each read by [yaml]. */
    fun compose(main: String, others: Map<String, String>): RimeCompose.Composed {
        val input = listOf(main) + others.flatMap { (k, v) -> listOf(k, v) }
        val c = try {
            RimeCompose { id -> others[id]?.let(SkinYaml::parse) }.compose(SkinYaml.parse(main), "main")
        } catch (e: SkinError) {
            part("compose", input, listOf("error", "${e.reason}", esc(detail(e))))
            throw e
        }
        part("compose", input, listOf(tree(c.root), tree(c.skipped)))
        return c
    }

    fun layout(board: SkinBoard, sources: LayoutCheck.Sources): SkinLayoutWriter.Written? {
        val w = SkinLayoutWriter.write(board, sources)
        // the Rust test has the app's layouts only
        if (sources !== SkinFixtures.appLayouts) return w
        val input = listOf(board.id, bits(board.width)) + board.rows.flatMap { r ->
            listOf("row") + r.flatMap { k ->
                val a = when (val x = k.action) {
                    is SkinAction.Letter -> "L${x.char.code}"
                    is SkinAction.Role -> "R${x.name}"
                    SkinAction.None -> "N"
                }
                listOf(bits(k.x), bits(k.y), bits(k.w), bits(k.h), a)
            }
        }
        val out = if (w == null) listOf("~") else listOf(esc(w.text), esc(w.minApp), "${w.dropped}", tree(w.lacks.map { it.args }))
        part("layout", input, out)
        return w
    }

    private fun bits(d: Double) = d.toRawBits().toULong().toString(16)

    // null ~, a string quoted, a list [a,b], a map {"k":v}: what tests/skin_parts.rs writes of its trees too
    private fun tree(v: Any?): String = when (v) {
        null -> "~"
        is String -> "\"${esc(v)}\""
        is Boolean -> "$v"
        is List<*> -> v.joinToString(",", "[", "]") { tree(it) }
        is Map<*, *> -> v.entries.joinToString(",", "{", "}") { (k, x) -> "${tree(k)}:${tree(x)}" }
        else -> error("$v")
    }

    private fun esc(s: String) = buildString {
        for (c in s) {
            when (c) {
                '\\' -> append("\\\\")
                '"' -> append("\\\"")
                '\t' -> append("\\t")
                '\n' -> append("\\n")
                '\r' -> append("\\r")
                else -> append(c)
            }
        }
    }

    private const val MAX_PART_INPUT = 64 * 1024
    private val started = mutableSetOf<String>()
    private val committedParts = mutableMapOf<String, Map<String, String>>()

    // a line: how many fields are input, then the input's fields (escaped here) and the result's (escaped by the caller)
    private fun part(kind: String, input: List<String>, out: List<String>) {
        // the tests of a limit's time (a line of 300000 anchors): no parity to see there, megabytes to keep
        if (input.sumOf { it.length } > MAX_PART_INPUT) return
        val key = (listOf("${input.size}") + input.map(::esc)).joinToString("\t")
        val line = "$key\t${out.joinToString("\t")}"
        val path = "$TEST_DATA/skin-corpus/parts/$kind.txt"
        if (recording()) {
            if (started.add(kind)) writeText(path, "")
            return appendText(path, "$line\n")
        }
        val committed = committedParts.getOrPut(kind) {
            readText(path).orEmpty().lines().filter { it.isNotEmpty() }.associateBy { it.split('\t').let { f -> f.take(f[0].toInt() + 1).joinToString("\t") } }
        }
        assertTrue(key in committed, "a $kind call not in $path: run the JVM tests with -Psnapshots.record=true")
        assertEquals(committed[key], line, "a $kind call differs from $path: review, then record anew")
    }

    /** What the Rust test writes for its conversion too. */
    fun result(c: SkinConversion): String = buildString {
        append("name\t${c.name}\n")
        c.notes.forEach { (k, v) -> append("note\t$k${v.joinToString("") { "\t$it" }}\n") }
        c.files.forEach { f ->
            when (f) {
                is SkinOutput.Image -> append(
                    "image\t${f.name}\t${f.pixels.width}\t${f.pixels.height}\t${f.maxBytes}\t${f.shrink}\t${hash(f.pixels.argb)}\n",
                )
                is SkinOutput.Bytes -> append("bytes\t${f.name}\t${f.bytes.size}\t${hash(f.bytes)}\n")
            }
        }
        c.layouts.forEach { (id, t) -> text("layout\t$id", t) }
        text("xml", c.themeXml)
        if (c.themeXmlWithLayouts != c.themeXml) text("xmlWithLayouts", c.themeXmlWithLayouts)
    }

    private fun StringBuilder.text(head: String, t: String) {
        append("$head\t${t.encodeToByteArray().size}\n$t\n")
    }

    // a file's bytes, kept once however many cases have it
    private fun blob(b: ByteArray): String = hash(b).also { if (recording()) writeText("$TEST_DATA/skin-corpus/blobs/$it", packed(b)) }

    private fun hex(b: Byte) = (b.toInt() and 0xFF).toString(16).padStart(2, '0')

    // hex, a 4-byte word repeated written once as `(<times>x<word>)`: the fixtures' pictures are flat colours
    private fun packed(b: ByteArray): String = buildString {
        var i = 0
        while (i < b.size) {
            var r = 1
            while (i + 4 * (r + 1) <= b.size && (0 until 4).all { b[i + 4 * r + it] == b[i + it] }) r++
            if (r > 1) {
                append("(${r}x")
                for (k in 0 until 4) append(hex(b[i + k]))
                append(')')
                i += 4 * r
            } else {
                append(hex(b[i]))
                i++
            }
        }
    }

    private fun hash(b: ByteArray) = fnv(b).toULong().toString(16).padStart(16, '0')

    private fun hash(a: IntArray) = hash(ByteArray(4 * a.size) { (a[it / 4] shr (24 - 8 * (it % 4))).toByte() })

    private fun fnv(b: ByteArray): Long = b.fold(-0x340d631b7bdddcdbL) { h, x -> (h xor (x.toLong() and 0xFF)) * 0x100000001b3L }
}
