/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.engine.rs.ffi.RsSkinRefusal
import org.fcitx.fcitx5.android.input.theme.SkinZip
import org.fcitx.fcitx5.android.scene.skin.Pixels
import org.fcitx.fcitx5.android.scene.skin.PixelsImage
import org.fcitx.fcitx5.android.scene.skin.SkinConverter
import org.fcitx.fcitx5.android.scene.skin.SkinError
import org.fcitx.fcitx5.android.scene.skin.SkinLayoutWriter
import org.fcitx.fcitx5.android.scene.skin.SkinOutput
import org.fcitx.fcitx5.android.scene.skin.SkinPlatform
import java.io.ByteArrayOutputStream
import java.io.File
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.nio.file.Files.createTempDirectory
import java.util.zip.Deflater
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream
import javax.crypto.Cipher
import javax.crypto.spec.IvParameterSpec
import javax.crypto.spec.SecretKeySpec
import kotlin.random.Random

/** [RustSkins] beside Kotlin's reader and converter: a skin's file in, a theme's files out. */
internal object SkinDoorSameness {
    /** How many ended so, by both or by Kotlin alone. */
    val told = sortedMapOf<String, Int>()

    /** The [i]th file made up, and its name. */
    fun made(i: Int): Pair<ByteArray, String> {
        val r = Random(i)
        val sealed = r.nextInt(4) == 0
        val (name, files) = if (sealed) "a.ssf" to SkinCorpusFiles.sogou(r) else SkinCorpusFiles.any(r)
        if (r.nextInt(3) == 0) SkinSpoiler.spoil(files, r)
        val payload = if (sealed) SogouSeal.payload(files.toList()) else null
        val whole = payload?.let { SogouSeal.seal(it, it.size.toLong()) } ?: zip(files)
        if (r.nextInt(8) == 0) SkinSpoiler.flip(whole, r)
        return whole to name
    }

    // stored: the corpus's pictures of one colour deflate past what a skin's may
    private fun zip(files: Files): ByteArray = ByteArrayOutputStream().also { out ->
        ZipOutputStream(out).use { zip ->
            zip.setLevel(Deflater.NO_COMPRESSION)
            for ((name, b) in files) {
                zip.putNextEntry(ZipEntry(name))
                zip.write(b)
            }
        }
    }.toByteArray()

    fun differs(file: ByteArray, name: String): Boolean {
        val folder = createTempDirectory("skin-door").toFile()
        try {
            val rust = try {
                val skin = RustSkins.convert(file.inputStream(), name, folder, RustSkins.Most(MILLIS), Codec) { false }
                Made(skin.names, skin.notes.map { it.note.name to it.args }, skin.themeXmlWithLayouts)
            } catch (e: SkinRefused) {
                why(e.why)
            }
            val kotlin = kotlin(file, name)
            if (kotlin !is Converted) {
                // what Rust reads and Kotlin does not: a file spoiled against unpacking
                val alone = rust is Made && kotlin in listOf("notzip", "encrypted", "toomanyfiles", "unpackedtoobig")
                told.merge(if (alone) "$kotlin, Kotlin alone" else "$kotlin", 1, Int::plus)
                return kotlin != rust && !alone
            }
            told.merge("converted", 1, Int::plus)
            return kotlin.made != rust || !kotlin.same(folder)
        } finally {
            folder.deleteRecursively()
        }
    }

    private data class Made(val names: List<String>, val notes: List<Pair<String, List<String>>>, val withLayouts: String?)

    private class Converted(val made: Made, private val files: Map<String, Any>) {
        fun same(folder: File) = files.all { (name, of) ->
            val b = File(folder, name).readBytes()
            if (of is SkinOutput.Image) same(of, decoded(b)!!) else b.contentEquals(of as ByteArray)
        }

        // halved as often as its own PNG needs, which is not as large as another's
        private fun same(of: SkinOutput.Image, read: Pixels): Boolean {
            var p = of.pixels
            while (of.shrink && p.width > read.width) p = p.resized(maxOf(1, p.width / 2), maxOf(1, p.height / 2))
            return p.width == read.width && p.height == read.height && p.argb.contentEquals(read.argb)
        }
    }

    private fun kotlin(file: ByteArray, name: String): Any = try {
        SkinConverter.unsupported(name, emptySet())?.let { throw SkinError(SkinError.Reason.UNSUPPORTED, it) }
        val c = SkinConverter.convert(SkinZip.readSkin(file.inputStream(), name), Platform, name)
        val layouts = c.layouts.filterKeys { it in SkinLayoutWriter.IDS }.mapKeys { "layouts/${it.key}.xml" }
        val files = LinkedHashMap<String, Any>()
        files["theme.xml"] = c.themeXml.encodeToByteArray()
        c.files.forEach { files[it.name] = if (it is SkinOutput.Bytes) it.bytes else it }
        layouts.forEach { (n, text) -> files[n] = text.encodeToByteArray() }
        Converted(Made(files.keys.toList(), c.notes.map { (k, v) -> k.name to v }, c.themeXmlWithLayouts.takeIf { layouts.isNotEmpty() }), files)
    } catch (e: SkinError) {
        val detail = if (e.reason == SkinError.Reason.UNSAFE_NAME || e.reason == SkinError.Reason.UNSUPPORTED) " ${e.detail}" else ""
        e.reason.name.replace("_", "").lowercase() + detail
    }

    private fun why(why: RsSkinRefusal): String = why::class.simpleName!!.lowercase() + when (why) {
        is RsSkinRefusal.UnsafeName -> " ${why.file}"
        is RsSkinRefusal.Unsupported -> " ${why.format.name.lowercase()}"
        else -> ""
    }

    private fun fontReads(b: ByteArray) = b.sum() and 3 != 0

    private object Platform : SkinPlatform {
        override fun image(bytes: ByteArray) = decoded(bytes)?.let(::PixelsImage)
        override fun legacyText(bytes: ByteArray) = String(bytes, SkinZip.GB18030)
        override fun sogouPlain(container: ByteArray, maxBytes: Int) = SogouSeal.open(container, maxBytes)
        override fun layoutSources() = HandingOver.sources
        override fun fontReads(bytes: ByteArray) = SkinDoorSameness.fontReads(bytes)
    }

    private object Codec : SkinCodec {
        override fun picture(file: File, mostPixels: Long): SkinPicture? {
            val p = decoded(file.readBytes()) ?: return null
            return object : SkinPicture {
                override val width = p.width
                override val height = p.height
                override fun rows(y: Int, count: Int): ByteArray {
                    val out = ByteBuffer.allocate(count * p.width * Int.SIZE_BYTES).order(ByteOrder.LITTLE_ENDIAN)
                    out.asIntBuffer().put(p.argb, y * p.width, count * p.width)
                    return out.array()
                }
                override fun close() = Unit
            }
        }

        override fun fontReads(file: File) = fontReads(file.readBytes())

        override fun unseal(sealed: File, into: File, key: ByteArray, iv: ByteArray): Boolean = runCatching {
            val cipher = Cipher.getInstance("AES/CBC/PKCS5Padding")
            cipher.init(Cipher.DECRYPT_MODE, SecretKeySpec(key, "AES"), IvParameterSpec(iv))
            into.writeBytes(cipher.doFinal(sealed.readBytes()))
        }.isSuccess
    }

    private const val MILLIS = 60_000L
}
