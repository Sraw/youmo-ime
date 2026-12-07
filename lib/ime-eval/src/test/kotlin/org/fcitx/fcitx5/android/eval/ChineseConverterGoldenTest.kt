/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.host.ChineseConverter
import org.fcitx.fcitx5.android.host.OpenCCData
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.ByteArrayOutputStream
import java.io.DataInputStream
import java.io.File
import java.nio.ByteBuffer
import java.security.MessageDigest
import java.util.zip.GZIPInputStream
import kotlin.random.Random

/** contract: the Kotlin s2tw against OpenCC itself (golden.tsv.gz, `opencc -c s2tw.json` over every dictionary key and data/ sentence). */
class ChineseConverterGoldenTest {

    private val written = OpenCCData.write(ChineseConverter.S2TW.map { OpenCCData.parse(File("../ime-dict-tool/opencc/$it.txt").readText()) })

    private val converter = ChineseConverter.s2tw(OpenCCData.read(ByteBuffer.wrap(written)))

    // the Rust reader's test holds its writer to the same digest, so it reads the bytes the app ships
    @Test
    fun theWrittenFileIsTheOneTheRustTestReads() {
        val digest = MessageDigest.getInstance("SHA-256").digest(written).joinToString("") { "%02x".format(it) }
        assertEquals(javaClass.getResource("/opencc/s2tw-data.sha256")!!.readText().trim(), digest)
    }

    private fun goldenLines() = GZIPInputStream(javaClass.getResourceAsStream("/opencc/golden.tsv.gz")!!).readBytes().split('\n'.code.toByte())

    // 繁體's page: its forms asked at once (ChineseConverter.forms), then each text converted reading those answers
    @Test
    fun aPagesFormsAskedAtOnceConvertAsEachAskedAlone() {
        val lines = goldenLines()
        val inputs = lines.subList(1, lines.size - 1).map { decode(it.split('\t'.code.toByte())[0]) }
        val random = Random(11)
        var batches = 0
        var alone = 0
        var reused = 0
        for (page in inputs.chunked(10)) {
            // a tenth of the forms held, and every form of a page now and then
            val all = random.nextInt(20) == 0
            val held = HashMap<String, Boolean>()
            val withheld = { f: String -> held.getOrPut(f) { all || random.nextInt(10) == 0 } }
            val expected = page.map { converter.convert(it, withheld) }
            val made = converter.page(page) { forms ->
                batches++
                BooleanArray(forms.size) { withheld(forms[it]) }
            }
            val asked = made.forms
            val got = page.map { t ->
                converter.convert(t) { f ->
                    asked[f] ?: withheld(f).also { alone++ }
                }
            }
            assertEquals(page.toString(), expected, got)
            // the texts made as the forms were found: as converted, and every one none of whose forms is held
            page.forEachIndexed { i, t -> made.converted[t]?.let { assertEquals(t, expected[i], it) } }
            val clean = page.filter { t ->
                var none = true
                converter.convert(t) { f ->
                    none = none && held[f] != true
                    false
                }
                none
            }
            assertEquals(page.toString(), clean.toSet(), made.converted.keys)
            reused += made.converted.size
        }
        assertTrue("$batches pages asked", batches > 1_000)
        assertTrue("$reused texts converted once", reused > inputs.size / 2)
        // only a held form changing the next step's input is asked past the page's
        assertTrue("$alone asked alone", alone < batches / 10)
    }

    @Test
    fun everyGoldenCaseMatches() {
        val lines = goldenLines()
        val header = String(lines[0], Charsets.UTF_8).split('\t')
        val column = header.indexOf("s2tw")
        // the file ends with a newline: nothing after the last one
        val cases = lines.subList(1, lines.size - 1)
        val wrong = cases.mapNotNull { line ->
            val fields = line.split('\t'.code.toByte())
            val input = decode(fields[0])
            // an empty column: OpenCC's output is the input
            val expected = fields[column].takeIf { it.isNotEmpty() }?.let(::decode) ?: input
            converter.convert(input).takeIf { it != expected }?.let { "$input → $it, OpenCC $expected" }
        }
        assertEquals(82_800, cases.size)
        assertEquals("cases that differ (the first 20): ${wrong.take(20)}", 0, wrong.size)
    }

    private fun ByteArray.split(by: Byte): List<ByteArray> {
        val out = ArrayList<ByteArray>()
        var start = 0
        for (i in indices) if (this[i] == by) {
            out += copyOfRange(start, i)
            start = i + 1
        }
        out += copyOfRange(start, size)
        return out
    }

    /** UTF-8 with a lone surrogate read as CESU-8 (as JNI hands it over); anything [DataInputStream.readUTF] cannot take throws. */
    private fun decode(bytes: ByteArray): String {
        val s = String(bytes, Charsets.UTF_8)
        if ('�' !in s) return s
        val framed = ByteArrayOutputStream().apply {
            write(bytes.size shr 8)
            write(bytes.size and 0xff)
            write(bytes)
        }.toByteArray()
        return DataInputStream(framed.inputStream()).readUTF()
    }
}
