/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.BufferedReader
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.InputStreamReader
import java.nio.ByteBuffer
import java.nio.charset.CharacterCodingException
import java.nio.charset.Charset
import java.nio.charset.CodingErrorAction
import java.util.zip.CRC32
import kotlin.random.Random

/**
 * The Rust engine's golden file for the JVM's charsets as word lists are read (lib/engine-rs/parity/user-imports/
 * charsets.tsv): UTF-8, GB18030, UTF-16LE and BE decoded leniently (`String(bytes, charset)`) and strictly, over
 * every one- and two-byte sequence, three- and four-byte ones of telling bytes, GB18030's every four-byte code and
 * random ones (each class a CRC, some lines whole); and a strict reader's lines up to a NUL or a malformed sequence
 * placed about its 64 KiB buffers ([CharsetDump.window]). `-Pparity.record=true` writes it anew.
 */
class CharsetParityTest {

    @Test
    fun theJvmDecodesAsTheGoldenFileSays() {
        val dir = File(System.getProperty("parity.dir") ?: "../engine-rs/parity", "user-imports")
        val actual = CharsetDump.run()
        if (System.getProperty("parity.record") == "true") {
            dir.mkdirs()
            File(dir, OUTPUT).writeText(actual)
        }
        val (e, a) = File(dir, OUTPUT).readText().lines() to actual.lines()
        val at = (0 until maxOf(e.size, a.size)).firstOrNull { e.getOrNull(it) != a.getOrNull(it) }
        assertEquals("$OUTPUT line ${at?.plus(1)}", e.getOrNull(at ?: 0), a.getOrNull(at ?: 0))
    }

    companion object {
        const val OUTPUT = "charsets.tsv"
    }
}

internal object CharsetDump {
    val CHARSETS = listOf(Charsets.UTF_8, Charset.forName("GB18030"), Charsets.UTF_16LE, Charsets.UTF_16BE)

    // bytes that tell decoders apart: ASCII, NUL, line breaks, continuations, leads of each length, GB18030's ranges
    val TELLING = intArrayOf(
        0x00, 0x0A, 0x0D, 0x2F, 0x30, 0x39, 0x3A, 0x40, 0x41, 0x7E, 0x7F, 0x80, 0x81, 0x84, 0x85, 0x8F, 0x90, 0x9F,
        0xA0, 0xBF, 0xC0, 0xC2, 0xD8, 0xDC, 0xDF, 0xE0, 0xE3, 0xE4, 0xED, 0xEF, 0xF0, 0xF4, 0xF5, 0xFE, 0xFF,
    )

    private fun hex(b: ByteArray) = b.joinToString("") { "%02x".format(it) }

    private fun units(s: String) = s.map { "%04x".format(it.code) }.joinToString(" ")

    fun strict(cs: Charset, b: ByteArray): String? = try {
        cs.newDecoder().onMalformedInput(CodingErrorAction.REPORT).onUnmappableCharacter(CodingErrorAction.REPORT)
            .decode(ByteBuffer.wrap(b)).toString()
    } catch (_: CharacterCodingException) {
        null
    }

    private class Sums {
        val lenient = CRC32()
        val strict = CRC32()
        var count = 0
        var refused = 0

        fun add(cs: Charset, b: ByteArray) {
            count++
            put(lenient, String(b, cs))
            val s = strict(cs, b)
            if (s == null) refused++
            put(strict, s ?: "￿￿")
        }

        private fun put(crc: CRC32, s: String) {
            crc.update(s.length and 0xFF)
            crc.update(s.length ushr 8)
            for (c in s) {
                crc.update(c.code and 0xFF)
                crc.update(c.code ushr 8)
            }
        }
    }

    fun run(): String = buildString {
        for (cs in CHARSETS) {
            fun sums(name: String, each: (Sums) -> Unit) {
                val s = Sums().also(each)
                append("S\t").append(cs.name()).append('\t').append(name).append('\t').append(s.count).append('\t').append(s.refused).append('\t')
                    .append(java.lang.Long.toHexString(s.lenient.value)).append('\t').append(java.lang.Long.toHexString(s.strict.value)).append('\n')
            }
            sums("one") { s -> for (a in 0..255) s.add(cs, byteArrayOf(a.toByte())) }
            sums("two") { s -> for (a in 0..255) for (b in 0..255) s.add(cs, byteArrayOf(a.toByte(), b.toByte())) }
            sums("three") { s -> for (a in 0..255) for (b in TELLING) for (c in TELLING) s.add(cs, byteArrayOf(a.toByte(), b.toByte(), c.toByte())) }
            sums("four") { s ->
                for (a in TELLING) for (b in TELLING) for (c in TELLING) for (d in TELLING) s.add(cs, byteArrayOf(a.toByte(), b.toByte(), c.toByte(), d.toByte()))
            }
            if (cs.name() == "GB18030") {
                sums("gb-four") { s ->
                    for (a in 0x81..0xFE) for (b in 0x30..0x39) for (c in 0x81..0xFE) for (d in 0x30..0x39) {
                        s.add(cs, byteArrayOf(a.toByte(), b.toByte(), c.toByte(), d.toByte(), 0x41))
                    }
                }
            }
            val random = Random(cs.name().hashCode())
            sums("random") { s -> repeat(20000) { s.add(cs, randomBytes(random)) } }
            repeat(150) {
                val b = randomBytes(random)
                append("D\t").append(cs.name()).append('\t').append(hex(b)).append('\t').append(units(String(b, cs))).append('\t')
                    .append(strict(cs, b)?.let(::units) ?: "!").append('\n')
            }
        }
        for (spec in windows()) append("W\t").append(spec).append('\t').append(window(spec)).append('\n')
    }

    // mostly telling bytes, some of any value, one to twelve
    private fun randomBytes(random: Random) = ByteArray(1 + random.nextInt(12)) {
        (if (random.nextInt(3) == 0) random.nextInt(256) else TELLING[random.nextInt(TELLING.size)]).toByte()
    }

    // each filler's one unit, a few bytes long: ASCII, a 2-, 3- and 4-byte UTF-8 character, a GB18030 pair and code
    private val FILLERS = mapOf(
        "UTF-8" to listOf("61", "c3a9", "e4b8ad", "f09f9880"),
        "GB18030" to listOf("61", "b0a1", "8130a830", "9030b032"),
        "UTF-16LE" to listOf("6100", "2d4e", "3dd800de"),
        "UTF-16BE" to listOf("0061", "4e2d", "d83dde00"),
    )
    private val BAD = mapOf(
        "UTF-8" to listOf("ff", "c341", "e441", "e4b841", "f041", "f09f9841", "eda080", "e4b8"),
        "GB18030" to listOf("80", "817f", "8100", "8130414141", "85308130", "e3339a30", "813a", "81"),
        "UTF-16LE" to listOf("00dc", "00d84100", "00d800d8", "41"),
        "UTF-16BE" to listOf("dc00", "d8000041", "d800d800", "41"),
    )

    /** `charset fillers nul bad badHex`: fillers a comma list cycled (`\n` every 40 chars), a NUL at char [nul], [badHex] after [bad] chars. */
    private fun windows(): List<String> {
        val out = ArrayList<String>()
        val random = Random(20261202)
        for (cs in CHARSETS.map { it.name() }) {
            val fillers = FILLERS.getValue(cs)
            for (bad in BAD.getValue(cs)) for (at in listOf(65534, 65535, 65536, 65537, 131071, 131072, 131073)) {
                val mix = List(1 + random.nextInt(3)) { fillers.random(random) }.joinToString(",")
                val nul = if (at > 100000) 70000 + random.nextInt(3) else 5
                out += "$cs\t$mix\t$nul\t$at\t$bad"
            }
            repeat(12) { out += "$cs\t${fillers.random(random)}\t${random.nextInt(200000)}\t${random.nextInt(200000)}\t${BAD.getValue(cs).random(random)}" }
            out += "$cs\t${fillers.first()}\t300000\t200000\t"
        }
        return out
    }

    fun windowBytes(spec: String): ByteArray {
        val f = spec.split('\t')
        val fillers = f[1].split(',').map(::unhex)
        val nul = f[2].toInt()
        val bad = f[3].toInt()
        val utf16 = f[0].startsWith("UTF-16")
        val big = f[0] == "UTF-16BE"
        val out = ByteArrayOutputStream()
        fun ascii(c: Int) = if (!utf16) byteArrayOf(c.toByte()) else if (big) byteArrayOf(0, c.toByte()) else byteArrayOf(c.toByte(), 0)
        var chars = 0
        var i = 0
        while (chars < bad) {
            val unit = when {
                chars == nul -> ascii(0)
                chars % 40 == 39 -> ascii('\n'.code)
                else -> fillers[i++ % fillers.size]
            }
            out.write(unit)
            chars += String(unit, Charset.forName(f[0])).length
        }
        out.write(unhex(f[4]))
        repeat(20) { out.write(ascii('b'.code)) }
        return out.toByteArray()
    }

    private fun unhex(s: String) = ByteArray(s.length / 2) { s.substring(2 * it, 2 * it + 2).toInt(16).toByte() }

    /** Lines read through a strict reader until one with a NUL (`binary@n`), the end (`clean@n`) or an error. */
    fun window(spec: String): String {
        val cs = Charset.forName(spec.substringBefore('\t'))
        val decoder = cs.newDecoder().onMalformedInput(CodingErrorAction.REPORT).onUnmappableCharacter(CodingErrorAction.REPORT)
        var n = 0
        return try {
            BufferedReader(InputStreamReader(ByteArrayInputStream(windowBytes(spec)), decoder), 64 shl 10).use { r ->
                while (true) {
                    val line = r.readLine() ?: return "clean@$n"
                    n++
                    if ('\u0000' in line) return "binary@$n"
                }
                @Suppress("UNREACHABLE_CODE")
                ""
            }
        } catch (_: CharacterCodingException) {
            "error@$n"
        }
    }
}
