/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.engine.rs.ffi.use
import org.fcitx.fcitx5.android.pack.ImportResult
import org.fcitx.fcitx5.android.pack.PackKind
import org.fcitx.fcitx5.android.pack.PackRequirement
import org.fcitx.fcitx5.android.pack.PackShelf
import org.fcitx.fcitx5.android.pack.PackStatus
import org.fcitx.fcitx5.android.pack.Refusal
import org.fcitx.fcitx5.android.pack.Shelf
import org.fcitx.fcitx5.android.pack.TestPacks
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.ByteArrayOutputStream
import java.io.File
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.zip.CRC32
import java.util.zip.Deflater
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream

/** The same packs through ime-core's PackShelf (the oracle) and the Rust one: the same verdicts, files and states. */
class RustPackShelfParityTest {
    @get:Rule
    val tmp = TemporaryFolder()

    private val packs = TestPacks()
    private val stranger = TestPacks()
    private val requirements = mapOf(
        PackKind.TEXT to PackRequirement.of(PackKind.TEXT, 1, 2),
        PackKind.VOICE to PackRequirement.of(PackKind.VOICE, 1, 1),
    )
    private val clock = { 5_000L }

    private fun shelves(): List<Shelf> {
        val keys = listOf(packs.publicKey)
        return listOf(
            PackShelf(tmp.newFolder(), keys, requirements, margin = 0, clock = clock),
            RustPackShelf(tmp.newFolder(), keys, requirements, margin = 0, clock = clock),
        )
    }

    private fun said(r: ImportResult): String = when (r) {
        is ImportResult.Imported -> "imported v${r.manifest.version} ${r.manifest.contentSha256} over ${r.replaced?.version}"
        is ImportResult.AlreadyThere -> "already v${r.manifest.version}"
        is ImportResult.KeptNewer -> "kept"
        is ImportResult.Refused -> when (val w = r.why) {
            // the messages are each language's own; the class is the verdict
            is Refusal.NotAPack -> "not a pack"
            is Refusal.Unreadable -> "unreadable"
            is Refusal.BadSignature -> "bad signature ${w.key}"
            // a file the manifest does not list is not named by Rust (the name is the sender's)
            is Refusal.BadFile -> "bad file ${w.path.takeIf { it in listed } ?: "(unlisted)"}"
            is Refusal.Incompatible -> "incompatible v${w.manifest.version} format ${w.manifest.format}"
            is Refusal.NoSpace -> "no space"
            is Refusal.Unsupported -> "unsupported ${w.reason}"
        }
    }

    private fun state(s: Shelf, kind: PackKind): String {
        val status = s.status(kind)
        val files = s.dir(kind)?.walkTopDown()?.filter(File::isFile)
            ?.map { "${it.relativeTo(s.dir(kind)!!)}=${TestPacks.sha256(it.readBytes())}" }?.sorted()?.toList()
        return "${status.javaClass.simpleName} ${(status as? PackStatus.Ready)?.manifest?.version} ${s.due(kind)} $files"
    }

    private fun same(vararg imports: ByteArray): List<String> {
        val results = shelves().map { s ->
            s.load()
            val said = imports.map { said(s.import(it.inputStream())) }
            said + PackKind.entries.map { state(s, it) }
        }
        assertEquals(results[0], results[1])
        return results[0]
    }

    private val text = TestPacks.TEXT_FILES
    private val listed = TestPacks.TEXT_FILES.keys + TestPacks.VOICE_FILES.keys
    private fun good(version: Int = 2) = packs.pack(PackKind.TEXT, text, version)

    @Test
    fun goodPacksReplacedAndImportedAgain() {
        same(good(), good(), good(3), packs.pack(PackKind.VOICE, TestPacks.VOICE_FILES), good(2))
    }

    @Test
    fun badPacksRefusedAlike() {
        val pack = good()
        val first = text.values.first()
        val at = pack.indexOfSlice(first)
        val changed = pack.copyOf().also { it[at] = (it[at] + 1).toByte() }
        same(
            stranger.pack(PackKind.TEXT, text, 2),
            pack.copyOf(at + 1),
            pack.copyOf(pack.size / 2),
            changed,
            packs.pack(PackKind.TEXT, text, 2, format = 2),
            packs.pack(PackKind.TEXT, text, 1),
            packs.pack(PackKind.TEXT, text, 2, entries = text.entries.drop(1).associate { it.key to it.value }),
            packs.pack(PackKind.TEXT, text, 2, entries = text + ("engine/stroke.data" to byteArrayOf(1))),
            packs.pack(PackKind.TEXT, text, 2, manifest = packs.manifest(PackKind.TEXT, text, 2, sha = mapOf(text.keys.first() to "0".repeat(64)))),
            packs.pack(PackKind.TEXT, text, 2, manifest = "{}".toByteArray()),
            "not a zip".toByteArray(),
            ByteArray(0),
            packs.pack(PackKind.TEXT, text, 2, entries = mapOf("engine/ÿ" to byteArrayOf(1)), charset = Charsets.ISO_8859_1),
        )
    }

    @Test
    fun damageFoundAlike() {
        val results = shelves().map { s ->
            s.import(good().inputStream())
            val file = File(s.dir(PackKind.TEXT)!!, text.keys.first())
            file.writeBytes(file.readBytes().also { it[0] = (it[0] + 1).toByte() })
            listOf(s.verify(PackKind.TEXT).toString(), state(s, PackKind.TEXT), said(s.import(good().inputStream())))
        }
        assertEquals(results[0], results[1])
    }

    // the pack's entries (manifest, signature, files) zipped again: by ZipOutputStream (DEFLATED with data
    // descriptors), or by hand with the sizes in each local header, as `zip` writes a file
    private fun entries(version: Int = 2): List<Pair<String, ByteArray>> {
        val manifest = packs.manifest(PackKind.TEXT, text, version)
        return listOf("manifest.json" to manifest, "manifest.sig" to packs.sign(manifest)) + text.toList()
    }

    private fun rezipped(entries: List<Pair<String, ByteArray>>, level: Int = Deflater.DEFAULT_COMPRESSION): ByteArray {
        val out = ByteArrayOutputStream()
        ZipOutputStream(out).use { zip ->
            zip.setLevel(level)
            entries.forEach { (name, bytes) ->
                zip.putNextEntry(ZipEntry(name))
                zip.write(bytes)
                zip.closeEntry()
            }
        }
        return out.toByteArray()
    }

    private fun sizedInHeader(entries: List<Pair<String, ByteArray>>, crcOf: (String, Long) -> Long = { _, c -> c }): ByteArray {
        val out = ByteArrayOutputStream()
        for ((name, bytes) in entries) {
            val deflater = Deflater(Deflater.DEFAULT_COMPRESSION, true).apply { setInput(bytes); finish() }
            val body = ByteArrayOutputStream().also { o -> val b = ByteArray(8192); while (!deflater.finished()) o.write(b, 0, deflater.deflate(b)) }.toByteArray()
            val crc = CRC32().apply { update(bytes) }.value
            val n = name.toByteArray()
            out.write(ByteBuffer.allocate(30).order(ByteOrder.LITTLE_ENDIAN).putInt(0x04034b50).putShort(20).putShort(0).putShort(8)
                .putShort(0).putShort(0x21).putInt(crcOf(name, crc).toInt()).putInt(body.size).putInt(bytes.size)
                .putShort(n.size.toShort()).putShort(0).array())
            out.write(n)
            out.write(body)
        }
        out.write(ByteBuffer.allocate(22).order(ByteOrder.LITTLE_ENDIAN).putInt(0x06054b50).array())
        return out.toByteArray()
    }

    @Test
    fun rezippedPacksAlike() {
        val deflated = rezipped(entries())
        val first = text.keys.first()
        val said = same(
            deflated,
            rezipped(entries(), Deflater.NO_COMPRESSION),
            sizedInHeader(entries()),
            rezipped(entries(3)),
            deflated.copyOf(deflated.size / 2),
            deflated.copyOf(deflated.size - 30),
            deflated.copyOf().also { it[it.size / 2] = (it[it.size / 2] + 1).toByte() },
            sizedInHeader(entries()) { name, crc -> if (name == first) crc xor 1 else crc },
            rezipped(entries().map { (n, b) -> n to if (n == first) b + 1 else b }),
        )
        // compressed, with or without descriptors: taken, as Kotlin's import has always taken them
        assertEquals(listOf("imported", "already", "already", "imported"), said.take(4).map { it.substringBefore(' ') })
    }

    // by hand, each entry's bytes as they are (STORED unless [method] says otherwise) and its header's fields as given
    private fun byHand(
        entries: List<Pair<String, ByteArray>>,
        method: (String) -> Int = { 0 },
        csize: (String, Int) -> Int = { _, n -> n },
        crcOf: (String, Long) -> Long = { _, c -> c },
    ): ByteArray {
        val out = ByteArrayOutputStream()
        for ((name, bytes) in entries) {
            val crc = CRC32().apply { update(bytes) }.value
            val n = name.toByteArray()
            out.write(ByteBuffer.allocate(30).order(ByteOrder.LITTLE_ENDIAN).putInt(0x04034b50).putShort(20).putShort(0)
                .putShort(method(name).toShort()).putShort(0).putShort(0x21).putInt(crcOf(name, crc).toInt())
                .putInt(csize(name, bytes.size)).putInt(bytes.size).putShort(n.size.toShort()).putShort(0).array())
            out.write(n)
            out.write(bytes)
        }
        out.write(ByteBuffer.allocate(22).order(ByteOrder.LITTLE_ENDIAN).putInt(0x06054b50).array())
        return out.toByteArray()
    }

    @Test
    fun zipQuirksAlike() {
        val first = text.keys.first()
        val emptied = text.mapValues { (n, b) -> if (n == first) ByteArray(0) else b }
        val manifest = packs.manifest(PackKind.TEXT, emptied, 2)
        val withEmpty = listOf("manifest.json" to manifest, "manifest.sig" to packs.sign(manifest)) + emptied.toList()
        val said = same(
            // a STORED entry's compressed size is never looked at
            byHand(entries(), csize = { n, size -> if (n == first) 7 else size }),
            // nor an empty entry's CRC
            byHand(withEmpty, crcOf = { n, c -> if (n == first) 0xDEADBEEF else c }),
        )
        assertEquals(listOf("imported", "imported"), said.take(2).map { it.substringBefore(' ') })
        // a method neither reads: the entry's file is bad, listed or not
        same(
            byHand(entries(), method = { if (it == first) 12 else 0 }),
            byHand(entries() + ("engine/stroke.data" to byteArrayOf(1)), method = { if (it == "engine/stroke.data") 12 else 0 }),
        ).take(2).forEach { assertTrue(it, it.startsWith("bad file")) }
    }

    // a shelf's root as one implementation left it, read by both: an upgrade from 0.7.1 (Kotlin wrote it) and a
    // downgrade back to it (Rust wrote it)
    private fun leftBy(writer: (File) -> Shelf): File {
        val root = tmp.newFolder()
        val s = writer(root).apply { load() }
        s.import(good(2).inputStream())
        s.import(good(3).inputStream())
        s.verify(PackKind.TEXT)
        s.import(packs.pack(PackKind.VOICE, TestPacks.VOICE_FILES).inputStream())
        val voice = s.dir(PackKind.VOICE)!!.walkTopDown().first(File::isFile)
        voice.writeBytes(voice.readBytes() + 1)
        s.verify(PackKind.VOICE)
        File(root, "text/.staging-1").mkdirs()
        File(root, "text/.staging-1/x").writeText("left")
        return root
    }

    private fun readAlike(root: File) {
        val keys = listOf(packs.publicKey)
        val results = listOf<(File) -> Shelf>(
            { PackShelf(it, keys, requirements, margin = 0, clock = clock) },
            { RustPackShelf(it, keys, requirements, margin = 0, clock = clock) },
        ).map { make ->
            val copy = tmp.newFolder().also { root.copyRecursively(it, overwrite = true) }
            val s = make(copy).apply { load(tidy = false) }
            val read = PackKind.entries.map { "${state(s, it)} ${s.dir(it)?.relativeTo(copy)} ${s.verifiedAt(it)}" }
            s.sweep()
            s.tidy()
            read + copy.walkTopDown().filter(File::isFile).map { "${it.relativeTo(copy)}=${TestPacks.sha256(it.readBytes())}" }.sorted()
        }
        assertEquals(results[0], results[1])
    }

    @Test
    fun dataLeftByEitherReadsAlike() {
        readAlike(leftBy { PackShelf(it, listOf(packs.publicKey), requirements, margin = 0, clock = clock) })
        readAlike(leftBy { RustPackShelf(it, listOf(packs.publicKey), requirements, margin = 0, clock = clock) })
    }

    private fun ByteArray.indexOfSlice(part: ByteArray): Int =
        (0..size - part.size).first { i -> part.indices.all { this[i + it] == part[it] } }
}
