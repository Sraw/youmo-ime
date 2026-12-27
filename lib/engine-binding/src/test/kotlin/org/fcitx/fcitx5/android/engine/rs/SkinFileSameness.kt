/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.input.theme.SkinZip
import org.fcitx.fcitx5.android.scene.skin.Pixels
import org.fcitx.fcitx5.android.scene.skin.SkinError
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.util.zip.Deflater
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
        val answer = try {
            val files = SkinZip.readSkin(ByteArrayInputStream(bytes), name)
            listOf("ok", files.entries.joinToString("\n") { "${it.key} ${SamenessFolder.hash(it.value)}" })
        } catch (e: SkinError) {
            listOf("error", e.reason.name, e.detail)
        }
        SceneSamenessTest.Case(listOf(name, folder.blob(bytes)), answer)
    }

    private fun zip(r: Random, depth: Int): ByteArray {
        val out = ByteArrayOutputStream()
        val old = r.nextInt(3) == 0
        ZipOutputStream(out, if (old) SkinZip.GB18030 else Charsets.UTF_8).use { zip ->
            zip.setLevel(if (r.nextBoolean()) Deflater.NO_COMPRESSION else Deflater.BEST_SPEED)
            for (name in NAMES.shuffled(r).take(r.nextInt(1, 7))) {
                val inner = name.substringAfterLast('.') in listOf("ssf", "bdi", "zip", "cskin", "flex")
                val bytes = if (inner && depth > 0) zip(r, depth - 1) else ByteArray(r.nextInt(3000)) { if (it % 7 == 0) r.nextInt().toByte() else 7 }
                zip.putNextEntry(ZipEntry(name))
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
