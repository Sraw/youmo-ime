/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.input.theme.SkinZip
import org.fcitx.fcitx5.android.scene.layout.LayoutCheck
import org.fcitx.fcitx5.android.scene.skin.Pixels
import org.fcitx.fcitx5.android.scene.skin.PixelsImage
import org.fcitx.fcitx5.android.scene.skin.SkinConversion
import org.fcitx.fcitx5.android.scene.skin.SkinConverter
import org.fcitx.fcitx5.android.scene.skin.SkinError
import org.fcitx.fcitx5.android.scene.skin.SkinImage
import org.fcitx.fcitx5.android.scene.skin.SkinLimits
import org.fcitx.fcitx5.android.scene.skin.SkinOutput
import org.fcitx.fcitx5.android.scene.skin.SkinPlatform
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.File
import java.nio.ByteBuffer
import java.util.zip.Deflater
import java.util.zip.DeflaterOutputStream
import java.util.zip.InflaterInputStream
import javax.crypto.Cipher
import javax.crypto.spec.IvParameterSpec
import javax.crypto.spec.SecretKeySpec
import javax.imageio.ImageIO
import kotlin.random.Random

private typealias Files = LinkedHashMap<String, ByteArray>

/** The key the app opens Sogou's containers with is the Rust one's: the platforms decrypt, each with its side's. */
object SogouKeys : SceneSamenessTest.Part {
    override val kind = "sogou-key"

    override fun cases(count: Int, folder: SamenessFolder) =
        sequenceOf(SceneSamenessTest.Case(emptyList(), listOf(SkinPlatform.SOGOU_KEY, SkinPlatform.SOGOU_IV)))
}

/** keyboard-scene's skin corpus (its tests' skins, held whole by the golden files), spoiled. */
object SkinSameness : SceneSamenessTest.Part {
    override val kind = "skin"

    override fun cases(count: Int, folder: SamenessFolder) = (0 until count).asSequence().map { i ->
        val r = Random(i)
        val (name, files) = SkinCorpusFiles.any(r)
        SkinSpoiler.spoil(files, r)
        skinCase(files, if (r.nextInt(6) == 0) SkinSpoiler.NAMES.random(r) else name, folder)
    }
}

/** Sogou's encrypted skins, sealed here as Sogou does: their files whole or spoiled, and the containers too. */
object SogouSameness : SceneSamenessTest.Part {
    override val kind = "skin"

    override fun cases(count: Int, folder: SamenessFolder) = (0 until count).asSequence().map { i ->
        val r = Random(i)
        val files = SkinCorpusFiles.sogou(r)
        if (r.nextInt(3) == 0) SkinSpoiler.spoil(files, r)
        val odd = if (r.nextInt(3) == 0) files.keys.random(r) else null
        val payload = SogouSeal.payload(files.map { (n, b) -> (if (n == odd) SkinSpoiler.containerName(n, r) else n) to b })
        if (r.nextInt(3) == 0) SkinSpoiler.flipHead(payload, HEAD_WORDS * Int.SIZE_BYTES, r)
        val stated = if (r.nextInt(12) == 0) SkinSpoiler.LENGTHS.random(r) else payload.size.toLong()
        val sealed = SogouSeal.seal(payload, stated)
        if (r.nextInt(8) == 0) SkinSpoiler.flip(sealed, r)
        val cut = if (r.nextInt(12) == 0) sealed.copyOf(r.nextInt(sealed.size)) else sealed
        val held = Files()
        held["made.ssf"] = cut
        if (r.nextInt(8) == 0) held["readme.txt"] = "x".encodeToByteArray()
        skinCase(held, "made.ssf", folder)
    }

    // the payload's index and the first of what it leads to
    private const val HEAD_WORDS = 64
}

/** The files of [dir], a skin each, unpacked as the app does, then some of them spoiled. */
class RealSkinSameness(private val dir: File) : SceneSamenessTest.Part {
    override val kind = "skin"
    override val private = true

    override fun cases(count: Int, folder: SamenessFolder) = sequence {
        for (file in dir.walk().filter { it.isFile }.sortedBy { it.path }) {
            val files = try {
                SkinZip.readSkin(file.inputStream(), file.name)
            } catch (_: SkinError) {
                // the ZIP reader's refusal: Rust's own is themes/tests/zip.rs's to hold
                continue
            }
            yield(skinCase(Files(files), file.name, folder))
            repeat(count / SPOILED_FROM) { i ->
                val r = Random(i)
                yield(skinCase(Files(files).also { SkinSpoiler.spoil(it, r) }, file.name, folder))
            }
        }
    }

    private companion object {
        const val SPOILED_FROM = 100
    }
}

private fun skinCase(files: Files, name: String, folder: SamenessFolder): SceneSamenessTest.Case {
    val fields = listOf(name) + files.flatMap { (n, b) -> listOf(n, folder.blob(b)) }
    val answer = try {
        said(SkinConverter.convert(files, HandingOver(folder), name))
    } catch (e: SkinError) {
        // a runtime exception caught (Rust: a panic) says only that: its message is the platform's own
        val caught = e.reason == SkinError.Reason.BROKEN && e.cause != null
        "error\t${e.reason}\t${if (caught) "caught" else e.detail}\n"
    }
    return SceneSamenessTest.Case(fields, listOf(answer))
}

// SkinCorpus.result, which tests/common/skins.rs writes too
private fun said(c: SkinConversion): String = buildString {
    fun text(head: String, t: String) = append("$head\t${t.encodeToByteArray().size}\n$t\n")
    append("name\t${c.name}\n")
    c.notes.forEach { (k, v) -> append("note\t$k${v.joinToString("") { "\t$it" }}\n") }
    c.files.forEach { f ->
        when (f) {
            is SkinOutput.Image -> append(
                "image\t${f.name}\t${f.pixels.width}\t${f.pixels.height}\t${f.maxBytes}\t${f.shrink}\t${SamenessFolder.hash(argb(f.pixels, 0))}\n",
            )
            is SkinOutput.Bytes -> append("bytes\t${f.name}\t${f.bytes.size}\t${SamenessFolder.hash(f.bytes)}\n")
        }
    }
    c.layouts.forEach { (id, t) -> text("layout\t$id", t) }
    text("xml", c.themeXml)
    if (c.themeXmlWithLayouts != c.themeXml) text("xmlWithLayouts", c.themeXmlWithLayouts)
}

private fun argb(p: Pixels, head: Int): ByteArray {
    val out = ByteBuffer.allocate(head + Int.SIZE_BYTES * p.argb.size)
    if (head > 0) out.putInt(p.width).putInt(p.height)
    out.asIntBuffer().put(p.argb)
    return out.array()
}

/** The JVM's codecs, each answer kept in [folder] for the program to be given the same: it decodes nothing itself. */
private class HandingOver(private val folder: SamenessFolder) : SkinPlatform {
    override fun image(bytes: ByteArray): SkinImage? {
        val p = try {
            picture(bytes)
        } catch (e: IllegalStateException) {
            folder.handed("image", bytes, '2')
            throw e
        }
        if (p == null) folder.handed("image", bytes, '0') else folder.handed("image", bytes, '1', argb(p, 2 * Int.SIZE_BYTES))
        return p?.let(::PixelsImage)
    }

    private fun picture(b: ByteArray): Pixels? {
        check(!b.startsWith("BAD")) { "a decoder failed" }
        if (b.startsWith("IMG")) return SkinCorpusFiles.picture(b)
        // ImageIO's readers throw at will on a spoiled file
        val image = runCatching { ImageIO.read(ByteArrayInputStream(b)) }.getOrNull() ?: return null
        val (w, h) = image.width to image.height
        if (w.toLong() * h > SkinLimits.MAX_IMAGE_PIXELS) return null
        return Pixels(w, h, image.getRGB(0, 0, w, h, null, 0, w))
    }

    override fun legacyText(bytes: ByteArray) =
        String(bytes, SkinZip.GB18030).also { folder.handed("text", bytes, '1', it.encodeToByteArray()) }

    override fun sogouPlain(container: ByteArray, maxBytes: Int): ByteArray? {
        val what = "plain$maxBytes"
        val plain = try {
            SogouSeal.open(container, maxBytes)
        } catch (e: SkinError) {
            folder.handed(what, container, '3')
            throw e
        }
        if (plain == null) folder.handed(what, container, '0') else folder.handed(what, container, '1', plain)
        return plain
    }

    override fun layoutSources() = sources

    // one in four is not the system's, always the same ones
    override fun fontReads(bytes: ByteArray) =
        (bytes.sum() and 3 != 0).also { folder.handed("font", bytes, if (it) '1' else '0') }

    private companion object {
        val sources by lazy {
            val texts = File(System.getProperty("scene.src")!!, "commonMain/layouts").listFiles { f -> f.extension == "xml" }!!
                .sortedBy { it.name }.associate { it.nameWithoutExtension to it.readText() }
            LayoutCheck.Sources(texts - FRAGMENT, texts.filterKeys { it == FRAGMENT })
        }
        const val FRAGMENT = "grouped-bottom"
    }
}

private fun ByteArray.startsWith(s: String) = size >= s.length && s.indices.all { this[it].toInt() == s[it].code }

/** The skins of keyboard-scene's corpus (commonTest's SkinCorpus writes it), as files by name. */
private object SkinCorpusFiles {
    private val dir = File(System.getProperty("scene.src")!!, "commonTest/data/skin-corpus")
    private val inputs = dir.listFiles { f -> f.extension == "txt" }!!.sortedBy { it.name }.map { it.readText().substringBefore("\n===\n").lines() }
    private val sogou = inputs.filter { c -> c.any { it.startsWith("in\t") && "phoneSkin.ini\t" in it } }

    fun any(r: Random): Pair<String, Files> = inputs.random(r).let { c -> c[1].substringAfter('\t') to files(c) }

    fun sogou(r: Random): Files = files(sogou.random(r))

    private fun files(case: List<String>) = Files().apply {
        for (line in case.drop(2)) {
            val (_, name, blob) = line.split('\t')
            val bytes = unpacked(File(dir, "blobs/$blob").readText().trimEnd())
            this[name] = if (bytes.startsWith("Skin")) resealed(bytes) else bytes
        }
    }

    // SogouFixtures.seal's container by Sogou's own cipher
    private fun resealed(b: ByteArray): ByteArray {
        if (b.size < SogouSeal.HEAD + Int.SIZE_BYTES) return b
        val plain = ByteArray(b.size - SogouSeal.HEAD) { (b[SogouSeal.HEAD + it].toInt() xor MASK).toByte() }
        return SogouSeal.seal(plain.copyOfRange(Int.SIZE_BYTES, plain.size), SogouSeal.u32(plain))
    }

    // hex, a word repeated once as `(<times>x<word>)`
    private fun unpacked(s: String): ByteArray {
        val out = ByteArrayOutputStream()
        fun byte(at: Int) = Character.digit(s[at], 16) shl 4 or Character.digit(s[at + 1], 16)
        var i = 0
        while (i < s.length) {
            if (s[i] == '(') {
                val x = s.indexOf('x', i)
                val word = ByteArray(Int.SIZE_BYTES) { byte(x + 1 + 2 * it).toByte() }
                repeat(s.substring(i + 1, x).toInt()) { out.write(word) }
                i = x + 2 + 2 * Int.SIZE_BYTES
            } else {
                out.write(byte(i))
                i += 2
            }
        }
        return out.toByteArray()
    }

    /** SkinFixtures.img's format: `IMG`, the width and height, the ARGB ints. */
    fun picture(b: ByteArray): Pixels? {
        val at = ByteBuffer.wrap(b)
        if (b.size < PICTURE_HEAD) return null
        val (w, h) = at.getInt(3) to at.getInt(7)
        if (w <= 0 || h <= 0) return null
        val size = w.toLong() * h
        if (size > SkinLimits.MAX_IMAGE_PIXELS || b.size < PICTURE_HEAD + Int.SIZE_BYTES * size) return null
        return Pixels(w, h, IntArray(size.toInt()).also { at.position(PICTURE_HEAD).let { _ -> at.asIntBuffer().get(it) } })
    }

    fun picture(w: Int, h: Int, argb: Int): ByteArray {
        val out = ByteBuffer.allocate(PICTURE_HEAD + Int.SIZE_BYTES * w * h).put("IMG".encodeToByteArray()).putInt(w).putInt(h)
        repeat(w * h) { out.putInt(argb) }
        return out.array()
    }

    private const val PICTURE_HEAD = 11
    private const val MASK = 0x5A
}

/** Sogou's encrypted container, as AndroidSkinCodec opens it: `Skin`, a version, then AES over a length and zlib data. */
private object SogouSeal {
    const val HEAD = 8

    fun u32(b: ByteArray) = (0 until Int.SIZE_BYTES).fold(0L) { v, k -> v or ((b[k].toLong() and 0xFF) shl (8 * k)) }

    private fun u32(v: Long) = ByteArray(Int.SIZE_BYTES) { (v shr (8 * it)).toByte() }

    private fun cipher(mode: Int) = Cipher.getInstance("AES/CBC/PKCS5Padding").apply {
        init(mode, SecretKeySpec(hex(SkinPlatform.SOGOU_KEY), "AES"), IvParameterSpec(hex(SkinPlatform.SOGOU_IV)))
    }

    private fun hex(s: String) = s.chunked(2).map { it.toInt(16).toByte() }.toByteArray()

    /** A word not read, the index's bytes, the index (each entry's offset); an entry a name's bytes, it, its data's and it. */
    fun payload(entries: List<Pair<String, ByteArray>>): ByteArray {
        val bodies = entries.map { (n, b) -> n.toByteArray(Charsets.UTF_16LE).let { u32(it.size.toLong()) + it + u32(b.size.toLong()) + b } }
        val from = HEAD + Int.SIZE_BYTES * bodies.size
        val out = ByteArrayOutputStream()
        out.write(ByteArray(Int.SIZE_BYTES) + u32(Int.SIZE_BYTES.toLong() * bodies.size))
        bodies.runningFold(from.toLong()) { at, b -> at + b.size }.dropLast(1).forEach { out.write(u32(it)) }
        bodies.forEach(out::write)
        return out.toByteArray()
    }

    fun seal(payload: ByteArray, stated: Long): ByteArray {
        // stored: the corpus's pictures of one colour deflate past what a container may
        val packed = ByteArrayOutputStream().also { out ->
            DeflaterOutputStream(out, Deflater(Deflater.NO_COMPRESSION)).use { it.write(payload) }
        }.toByteArray()
        return "Skin".encodeToByteArray() + u32(3) + cipher(Cipher.ENCRYPT_MODE).doFinal(u32(stated) + packed)
    }

    @Suppress("ReturnCount")
    fun open(container: ByteArray, maxBytes: Int): ByteArray? {
        val sealed = container.size - HEAD
        if (sealed <= 0) return null
        val plain = runCatching { cipher(Cipher.DECRYPT_MODE).doFinal(container, HEAD, sealed) }.getOrNull() ?: return null
        if (plain.size < 2 * Int.SIZE_BYTES) return null
        val raw = u32(plain)
        if (raw > SkinLimits.RATIO_FROM && raw > SkinLimits.MAX_RATIO.toLong() * sealed) return null
        if (raw > maxBytes) throw SkinError(SkinError.Reason.UNPACKED_TOO_BIG)
        val out = runCatching { InflaterInputStream(plain.inputStream(Int.SIZE_BYTES, plain.size - Int.SIZE_BYTES)).readBytes() }.getOrNull()
        return out?.takeIf { it.size.toLong() == raw }
    }
}

/** A skin's files as a broken or crafted one has them. */
private object SkinSpoiler {
    val NAMES = listOf("", "a", "a.zip", "皮肤.ssf", "x.bds", "x.bda", "x.it", "x.flex", "x.trime.yaml", ".yaml", "a\u0007b\u200b.bds", "\uD83D\uDE00.zip")
    val LENGTHS = listOf(0L, 1, 7, 8, Int.MAX_VALUE.toLong(), 0xFFFFFFFFL, SkinLimits.MAX_TOTAL_BYTES + 1)
    private val NUMBERS = listOf(
        "0", "-1", "1", "2", "3", "0.5", "-0.0", "1e9", "1e999", "2147483647", "2147483648", "-2147483649", "99999999999999999999",
        "NaN", "", "１２", "100", "4096", "4097", "0x10", "1f", "+5", "1.", ".5", "#ff", "0xff000000", "100000",
    )
    private val PIECES = listOf("[", "]", "{", "}", "\"", ":", ",", "=", "\n", "\t", "\u0000", "*a", "&a ", "<<: ", "../", "/", "\\", "#", "- ", "__include: ", "字", "\uD83D\uDE00", ";", "|", "%")
    private const val PICTURE_SIDE = 300

    fun spoil(files: Files, r: Random) = repeat(r.nextInt(1, 4)) {
        val texts = files.keys.filter { isText(files.getValue(it)) }
        when {
            files.isEmpty() -> Unit
            texts.isNotEmpty() && r.nextInt(3) > 0 -> texts.random(r).let { files[it] = text(files.getValue(it), r) }
            r.nextBoolean() -> files.keys.random(r).let { files[it] = bytes(files.getValue(it), files, r) }
            else -> names(files, r)
        }
    }

    private fun isText(b: ByteArray) = b.isNotEmpty() && !b.startsWith("IMG") && b.take(200).none { it in 0..8 || it.toInt() in 0x0E..0x1F }

    private fun text(b: ByteArray, r: Random): ByteArray {
        val t = b.decodeToString()
        val lines = t.split("\n")
        val made = when (r.nextInt(9)) {
            0 -> t.take(r.nextInt(t.length + 1))
            1 -> r.nextInt(t.length + 1).let { at -> t.take(at) + PIECES.random(r) + t.drop(at) }
            2 -> r.nextInt(t.length + 1).let { at -> t.removeRange(at, minOf(t.length, at + r.nextInt(1, 40))) }
            3 -> lines.toMutableList().apply { removeAt(r.nextInt(size)) }.joinToString("\n")
            4 -> lines.toMutableList().apply { add(r.nextInt(size), random(r)) }.joinToString("\n")
            5 -> return encoded(t, r)
            else -> Regex("""\d+(\.\d+)?""").findAll(t).toList().randomOrNull(r)?.let { t.replaceRange(it.range, NUMBERS.random(r)) } ?: t
        }
        return made.encodeToByteArray()
    }

    private fun encoded(t: String, r: Random): ByteArray = when (r.nextInt(5)) {
        0 -> "\uFEFF$t".toByteArray(Charsets.UTF_16LE)
        1 -> "\uFEFF$t".toByteArray(Charsets.UTF_16BE)
        2 -> "\uFEFF$t".encodeToByteArray()
        // told from UTF-8 only by a letter that is none there
        3 -> "$t\n;中文".toByteArray(SkinZip.GB18030)
        else -> t.replace("\n", "\r\n").encodeToByteArray()
    }

    private fun bytes(b: ByteArray, files: Files, r: Random): ByteArray = when (r.nextInt(7)) {
        0 -> ByteArray(0)
        1 -> b.copyOf(r.nextInt(b.size + 1))
        2 -> "BAD".encodeToByteArray()
        3 -> files.values.random(r)
        4 -> SkinCorpusFiles.picture(1 + r.nextInt(PICTURE_SIDE), 1 + r.nextInt(PICTURE_SIDE), r.nextInt())
        5 -> SkinCorpusFiles.picture(1, 1, 0)
        else -> b.copyOf().also { if (b.isNotEmpty()) flip(it, r) }
    }

    private fun names(files: Files, r: Random) {
        val name = files.keys.random(r)
        val bytes = files.remove(name)!!
        val to = when (r.nextInt(7)) {
            0 -> return
            1 -> name.uppercase()
            2 -> "folder/$name"
            3 -> name.substringAfterLast('/')
            4 -> files.keys.randomOrNull(r) ?: name
            5 -> "__MACOSX/$name"
            else -> name.replaceFirst("light", "dark").replaceFirst("port", "land")
        }
        files[to] = bytes
        // every name under a folder more, as a repository's ZIP has them
        if (r.nextInt(8) == 0) files.toList().also { files.clear() }.forEach { (n, b) -> files["repo-main/$n"] = b }
    }

    fun flip(b: ByteArray, r: Random) = flipHead(b, b.size, r)

    fun flipHead(b: ByteArray, first: Int, r: Random) = repeat(r.nextInt(1, 4)) {
        b[r.nextInt(minOf(first, b.size))] = if (r.nextBoolean()) r.nextInt().toByte() else 0
    }

    /** [n] as an odd container may write it. */
    fun containerName(n: String, r: Random): String = when (r.nextInt(10)) {
        0 -> n.replace('/', '\\')
        1 -> "/$n"
        2 -> "./$n"
        3 -> "../$n"
        4 -> "$n/"
        5 -> "$n\u0007"
        6 -> "\uD83D\uDE00/$n"
        7 -> n + "x".repeat(260)
        8 -> ""
        // half a letter
        else -> n.dropLast(4) + "\uD83D.png"
    }
}
