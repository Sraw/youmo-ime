/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.input.theme.SkinZip
import org.fcitx.fcitx5.android.scene.skin.Pixels
import org.fcitx.fcitx5.android.scene.skin.SkinLimits
import org.fcitx.fcitx5.android.scene.skin.SkinError
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.time.LocalDateTime
import java.util.zip.CRC32
import java.util.zip.DataFormatException
import java.util.zip.Deflater
import java.util.zip.Inflater
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream
import javax.imageio.ImageIO
import kotlin.random.Random

/** Skins' ZIPs of every make, spoiled: a directory gone or lying, a name of no flag, a skin zipped itself. */
object ZipSameness : SceneSamenessTest.Part {
    override val kind = "zip"
    override val program = "files_sameness"

    private val NAMES = listOf(
        "theme.yaml", "skin.ini", "a.png", "图/键.png", "res/默认.ini", "manifest.json", "extension.json", "a.flex", "b.flex", "c.flex",
        "__MACOSX/._a.png", "._x", "stylesheets/a.json", "in.ssf", "in.bdi", "in.zip", "in.cskin", "../up.png", "/top.png", "a\\b.png", "x/", "", "phoneTheme.xml",
        "dark/config.yaml", "light/config.yaml", "config.yaml", "default.trime.yaml",
    )
    private val OUTER = listOf("skin.ssf", "a.zip", "皮肤.bds", "t.flex", "trime.yaml", "dir/x.hskin", "no-end")

    override fun cases(count: Int, folder: SamenessFolder) = (0 until count).asSequence().map { i ->
        val r = Random(i)
        val name = OUTER.random(r)
        val bytes = when (r.nextInt(20)) {
            0 -> r.nextBytes(r.nextInt(200))
            1 -> "Skin".toByteArray() + r.nextBytes(40)
            else -> spoiled(zip(r, depth = r.nextInt(3)), r)
        }
        SceneSamenessTest.Case(listOf(name, folder.blob(bytes)), answer(bytes, name))
    }

    // a theme's text alone is no ZIP to mend, and one refused for the skin zipped in it is that one's answer, mended too
    private fun answer(bytes: ByteArray, name: String): List<String> {
        val whole = if (name.endsWith(".yaml")) bytes else mended(bytes)
        val said = read(whole, name)
        if (said[0] == "ok") return said
        val inner = runCatching { SkinZip.read(whole) }.getOrDefault(emptyMap()).filterKeys { it.substringAfterLast('.') in INNER }
        val each = inner.toSortedMap().values.map { answer(it, "in.zip") }
        return each.firstOrNull { it[0] == "ok" } ?: each.firstOrNull() ?: said
    }

    private fun read(bytes: ByteArray, name: String) = try {
        val files = SkinZip.readSkin(ByteArrayInputStream(bytes), name)
        listOf("ok", files.entries.joinToString("\n") { "${it.key} ${SamenessFolder.hash(it.value)}" })
    } catch (e: SkinError) {
        listOf("error", e.reason.name, e.detail)
    }

    /**
     * [b] with three fields put right that some skins spoil against unpacking and Rust alone sees through, so that it is
     * held to Kotlin's answer of the honest file: an entry marked as encrypted that is plain by its sum (one that is not
     * keeps the mark, and both refuse it), more entries than there may be, a size no field tells.
     */
    private fun mended(b: ByteArray): ByteArray {
        val out = b.copyOf()
        val streams = (0..b.size - LOCAL_SIZE).filter { u32(b, it) == LOCAL }.mapNotNull { stream(b, it) }
        // the headers of a ZIP packed in it without being made smaller are none of its own
        fun own(at: Int) = streams.none { at > it.at && at < it.end }
        for (s in streams.filter { own(it.at) }) {
            val descriptor = u32(b, s.end) == DESCRIPTOR
            if (descriptor && u32(b, s.at + 18) == 0L) out[s.at + 6] = (out[s.at + 6].toInt() or 8).toByte()
            if (u32(b, s.at + 14) == s.sum || descriptor && u32(b, s.end + 4) == s.sum) out.unmark(s.at + 6)
        }
        for (p in (0..b.size - END_SIZE).filter(::own)) {
            val sum = u32(b, p + 16)
            if (u32(b, p) == CENTRAL && streams.any { it.sum == sum && it.name.contentEquals(name(b, p + 28, p + 46)) }) out.unmark(p + 8)
            if (u32(b, p) == END && u16(b, p + 10) > SkinLimits.MAX_ENTRIES) b.copyInto(out, p + 10, p + 8, p + 10)
        }
        return out
    }

    private fun ByteArray.unmark(flags: Int) {
        this[flags] = (this[flags].toInt() and 1.inv()).toByte()
    }

    private class Stream(val at: Int, val name: ByteArray, val end: Int, val sum: Long)

    // the deflated one of the local header [at], as all of these ZIPs' are; null where it does not end
    private fun stream(b: ByteArray, at: Int): Stream? {
        val data = at + LOCAL_SIZE + u16(b, at + 26) + u16(b, at + 28)
        if (data >= b.size) return null
        val inflater = Inflater(true)
        return try {
            inflater.setInput(b, data, b.size - data)
            val sum = CRC32()
            val buffer = ByteArray(1 shl 16)
            while (!inflater.finished()) {
                val n = inflater.inflate(buffer)
                if (n == 0 && !inflater.finished()) return null
                sum.update(buffer, 0, n)
            }
            Stream(at, name(b, at + 26, at + LOCAL_SIZE), data + inflater.bytesRead.toInt(), sum.value)
        } catch (_: DataFormatException) {
            null
        } finally {
            inflater.end()
        }
    }

    private fun name(b: ByteArray, length: Int, at: Int) = b.copyOfRange(minOf(at, b.size), minOf(at + u16(b, length), b.size))

    private fun u16(b: ByteArray, at: Int): Int = if (at + 2 > b.size) 0 else (b[at].toInt() and 0xFF) or (b[at + 1].toInt() and 0xFF shl 8)

    private fun u32(b: ByteArray, at: Int): Long = if (at + 4 > b.size) -1 else (0..3).sumOf { b[at + it].toLong() and 0xFFL shl 8 * it }

    // the bytes the same at each run
    private val NOON = LocalDateTime.of(2026, 1, 1, 12, 0)
    private val INNER = setOf("flex", "bds", "bdi", "bda", "ssf", "it")
    private const val LOCAL = 0x04034b50L
    private const val CENTRAL = 0x02014b50L
    private const val END = 0x06054b50L
    private const val DESCRIPTOR = 0x08074b50L
    private const val LOCAL_SIZE = 30
    private const val END_SIZE = 22

    private fun zip(r: Random, depth: Int): ByteArray {
        val out = ByteArrayOutputStream()
        val old = r.nextInt(3) == 0
        ZipOutputStream(out, if (old) SkinZip.GB18030 else Charsets.UTF_8).use { zip ->
            zip.setLevel(if (r.nextBoolean()) Deflater.NO_COMPRESSION else Deflater.BEST_SPEED)
            for (name in NAMES.shuffled(r).take(r.nextInt(1, 7))) {
                val inner = name.substringAfterLast('.') in listOf("ssf", "bdi", "zip", "cskin", "flex")
                val bytes = if (inner && depth > 0) zip(r, depth - 1) else ByteArray(r.nextInt(3000)) { if (it % 7 == 0) r.nextInt().toByte() else 7 }
                zip.putNextEntry(ZipEntry(name).apply { timeLocal = NOON })
                zip.write(bytes)
                zip.closeEntry()
            }
        }
        return out.toByteArray()
    }

    private fun spoiled(b: ByteArray, r: Random): ByteArray {
        val heads = (0..b.size - 4).filter { b[it].toInt() == 'P'.code && b[it + 1].toInt() == 'K'.code }
        return when (r.nextInt(9)) {
            0 -> b.copyOf(r.nextInt(b.size))
            // from its directory on: read by its files' own headers
            1 -> b.copyOf(heads.first { b[it + 2].toInt() == 1 })
            // a field of a header: its method, flags, lengths, place
            2, 3, 4 -> b.copyOf().also { c -> repeat(r.nextInt(1, 4)) { c[minOf(heads.random(r) + r.nextInt(46), c.size - 1)] = r.nextInt().toByte() } }
            5 -> b.copyOf().also { c -> c[r.nextInt(c.size)] = r.nextInt().toByte() }
            6 -> r.nextBytes(r.nextInt(1, 50)) + b
            7 -> b + r.nextBytes(r.nextInt(1, 50))
            else -> b
        }
    }
}

/**
 * Every character of two bytes, a sweep of those of four, and texts of both. Broken ones are Android's way, which is not
 * the JDK's: charset.rs holds them.
 */
object Gb18030Sameness : SceneSamenessTest.Part {
    override val kind = "gb18030"
    override val program = "files_sameness"

    private const val TEXTS = 200
    private val LEAD = 0x81..0xFE
    private val DIGIT = 0x30..0x39
    private val TRAIL = (0x40..0xFE) - 0x7F

    override fun cases(count: Int, folder: SamenessFolder) = sequence {
        for (lead in LEAD) yield(case(TRAIL.map { bytes(lead, it) }))
        for (i in 0 until count) {
            val r = Random(i)
            fun four() = bytes(LEAD.random(r), DIGIT.random(r), LEAD.random(r), DIGIT.random(r))
            yield(case(List(TEXTS) { four() }))
            yield(case(List(TEXTS) { List(r.nextInt(1, 9)) { if (r.nextInt(5) == 0) four() else bytes(LEAD.random(r), TRAIL.random(r)) + bytes(r.nextInt(0x80)) }.reduce(ByteArray::plus) }))
        }
    }

    private fun bytes(vararg b: Int) = ByteArray(b.size) { b[it].toByte() }

    private fun case(texts: List<ByteArray>) =
        SceneSamenessTest.Case(texts.map { b -> b.joinToString("") { "%02x".format(it) } }, texts.map { String(it, SkinZip.GB18030) })
}

/** Rust's PNG read again is the picture it was given, as Android's of its Bitmap is. */
object PngSameness : SceneSamenessTest.Part {
    override val kind = "png"
    override val program = "files_sameness"

    fun picture(seed: Int): Pixels {
        val r = Random(seed)
        val p = Pixels(r.nextInt(1, 70), r.nextInt(1, 70))
        val flat = r.nextBoolean()
        for (i in p.argb.indices) p.argb[i] = if (flat && i > 0 && r.nextInt(5) > 0) p.argb[i - 1] else r.nextInt() or (if (r.nextBoolean()) 0xFF shl 24 else 0)
        return p
    }

    fun case(p: Pixels, folder: SamenessFolder): SceneSamenessTest.Case {
        val bytes = ByteArray(p.argb.size * Int.SIZE_BYTES) { (p.argb[it / Int.SIZE_BYTES] shr it % Int.SIZE_BYTES * Byte.SIZE_BITS).toByte() }
        return SceneSamenessTest.Case(listOf(p.width.toString(), folder.blob(bytes)), emptyList())
    }

    fun read(hex: String): Pixels {
        val b = ByteArray(hex.length / 2) { hex.substring(2 * it, 2 * it + 2).toInt(16).toByte() }
        val image = ImageIO.read(ByteArrayInputStream(b))
        return Pixels(image.width, image.height).also { image.getRGB(0, 0, it.width, it.height, it.argb, 0, it.width) }
    }

    override fun cases(count: Int, folder: SamenessFolder) = error("held by its pixels")
}
