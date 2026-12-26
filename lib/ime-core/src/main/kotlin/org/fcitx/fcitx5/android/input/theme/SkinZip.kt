/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.theme

import org.fcitx.fcitx5.android.scene.skin.SkinConverter
import org.fcitx.fcitx5.android.scene.skin.SkinError
import org.fcitx.fcitx5.android.scene.skin.SkinError.Reason
import org.fcitx.fcitx5.android.scene.skin.SkinLimits
import org.fcitx.fcitx5.android.scene.skin.SogouContainer
import java.io.ByteArrayOutputStream
import java.io.InputStream
import java.nio.ByteBuffer
import java.nio.charset.CharacterCodingException
import java.nio.charset.Charset
import java.nio.charset.CodingErrorAction
import java.util.zip.DataFormatException
import java.util.zip.Inflater

/**
 * A skin's ZIP unpacked in memory: names are only keys, and one leading out of a folder (`..`, `/x`, `C:`) is refused,
 * not cleaned. Read by its central directory, else entry by entry (skin tools write odd ZIPs). Held to [SkinLimits],
 * counted as it inflates, not by what the ZIP says. Encrypted entries and methods but stored/deflated are refused.
 */
object SkinZip {
    /**
     * A lone YAML theme (Trime's) or Sogou container as itself; a ZIP holding one skin file ([INNER]: one zipped
     * itself) and nothing a reader takes of its own as that one's; of several `.flex`, the first with a theme. [budget]: outer and inner together.
     */
    fun readSkin(input: InputStream, fileName: String, budget: Long = SkinLimits.MAX_TOTAL_BYTES): Map<String, ByteArray> {
        val b = bytes(input)
        val name = fileName.substringAfterLast('/')
        if (ThemeFileName.isYaml(name)) {
            if (b.size > SkinLimits.MAX_TEXT_BYTES) fail(Reason.TOO_BIG)
            return mapOf(name to b)
        }
        // Sogou's encrypted container: opened by the converter, which has the platform's cipher
        if (SogouContainer.isContainer(b)) return mapOf(name to b)
        val entries = read(b, budget)
        // macOS Finder's `__MACOSX/` and `._name` are no files of the skin's (the same rule as SkinConverter's)
        val files = entries.keys.filterNot { it.startsWith("__MACOSX/") || it.substringAfterLast('/').startsWith("._") }
        val inner = files.filter { it.substringAfterLast('.', "").lowercase() in INNER }
        // the ZIP a skin or an extension itself, or none in it; a Sogou container in it is opened by the converter, as one alone is
        if (inner.isEmpty() || "extension.json" in files || SkinConverter.folder(files.toSet()) != null) return entries
        // the inner one unpacked within what the outer's files left of the one budget: both are held at once
        val left = budget - entries.values.sumOf { it.size.toLong() }
        val one = inner.singleOrNull()
        if (one != null) return if (SogouContainer.isContainer(entries.getValue(one))) entries else read(entries.getValue(one), left)
        // several: a FlorisBoard repository's theme beside its keyboard layouts
        if (inner.size > MAX_INNER || inner.any { !it.endsWith(".flex", ignoreCase = true) }) return entries
        return theme(inner.sorted().map(entries::getValue), left) ?: entries
    }

    // the first with a theme: a broken one is passed over for the next, and told where none opens
    private fun theme(flexes: List<ByteArray>, budget: Long): Map<String, ByteArray>? {
        var opened = false
        var first: SkinError? = null
        for (b in flexes) {
            try {
                val inside = read(b, budget)
                if (SkinConverter.folder(inside.keys) != null) return inside
                opened = true
            } catch (e: SkinError) {
                first = first ?: e
            }
        }
        if (!opened) first?.let { throw it }
        return null
    }

    // a skin's own file that is a ZIP; not a 仓, 手心 or APK one, whose name says it is not supported
    private val INNER = setOf("flex", "bds", "bdi", "bda", "ssf", "it")

    private const val MAX_INNER = 8

    private fun bytes(input: InputStream): ByteArray {
        val out = ByteArrayOutputStream()
        val buf = ByteArray(BUFFER)
        while (true) {
            val n = input.read(buf)
            if (n < 0) break
            out.write(buf, 0, n)
            if (out.size() > SkinLimits.MAX_ARCHIVE_BYTES) fail(Reason.TOO_BIG)
        }
        return out.toByteArray()
    }

    /** `/`-separated, no directories, the first of a name twice; at least one. */
    fun read(b: ByteArray, budget: Long = SkinLimits.MAX_TOTAL_BYTES): Map<String, ByteArray> {
        if (b.size > SkinLimits.MAX_ARCHIVE_BYTES) fail(Reason.TOO_BIG)
        if (b.size >= 4 && String(b, 0, 4, Charsets.ISO_8859_1) == "Skin") fail(Reason.SOGOU_ENCRYPTED)
        // the directory found from the end, whatever comes first (a self-extractor's code); a scan from the start only if it begins as a ZIP
        val entries = central(b) ?: run {
            if (u32(b, 0) != LOCAL) fail(Reason.NOT_ZIP)
            local(b, budget)
        }
        val out = LinkedHashMap<String, ByteArray>()
        var total = 0L
        for (e in entries) {
            if (e.name.isEmpty() || e.name.endsWith("/")) continue
            val bytes = e.inflated ?: unpack(b, e, budget - total)
            total += bytes.size
            if (total > budget) fail(Reason.UNPACKED_TOO_BIG, e.name)
            out.getOrPut(e.name) { bytes }
        }
        // no file in it: nothing a skin is
        if (out.isEmpty()) fail(Reason.NOT_ZIP)
        return out
    }

    // [inflated]: a local scan's entry whose size comes after its data, inflated already to find where it ends
    private class Entry(val name: String, val flags: Int, val method: Int, val data: Int, val packed: Int, val inflated: ByteArray? = null)

    // null where there is none to read, or one that says none (a tool left it empty)
    private fun central(b: ByteArray): List<Entry>? {
        val end = (b.size - END_SIZE downTo maxOf(0, b.size - END_SIZE - MAX_COMMENT)).firstOrNull { u32(b, it) == END } ?: return null
        val count = u16(b, end + END_COUNT)
        val at = u32(b, end + END_OFFSET)
        if (count > SkinLimits.MAX_ENTRIES) fail(Reason.TOO_MANY_FILES)
        if (count == 0 || at < 0 || at >= end) return null
        val out = ArrayList<Entry>()
        var p = at.toInt()
        repeat(count) {
            if (p + CEN_SIZE > b.size || u32(b, p) != CENTRAL) return null
            val flags = u16(b, p + CEN_FLAGS)
            val method = u16(b, p + CEN_METHOD)
            val packed = u32(b, p + CEN_PACKED)
            val nameLen = u16(b, p + CEN_NAME)
            val extra = u16(b, p + CEN_EXTRA)
            val comment = u16(b, p + CEN_COMMENT)
            val local = u32(b, p + CEN_LOCAL)
            if (p + CEN_SIZE + nameLen > b.size) return null
            val name = name(b, p + CEN_SIZE, nameLen, flags)
            if (local < 0 || local + LOC_SIZE > b.size || u32(b, local.toInt()) != LOCAL) return null
            val l = local.toInt()
            val data = l + LOC_SIZE + u16(b, l + LOC_NAME) + u16(b, l + LOC_EXTRA)
            if (packed < 0 || data + packed > b.size) return null
            out += Entry(name, flags, method, data, packed.toInt())
            p += CEN_SIZE + nameLen + extra + comment
        }
        return out
    }

    // entries read one after another from the start: a ZIP whose directory is broken or missing
    private fun local(b: ByteArray, budget: Long): List<Entry> {
        val out = ArrayList<Entry>()
        var held = 0L
        var p = 0
        while (p + LOC_SIZE <= b.size && u32(b, p) == LOCAL) {
            if (out.size >= SkinLimits.MAX_ENTRIES) fail(Reason.TOO_MANY_FILES)
            val flags = u16(b, p + LOC_FLAGS)
            val method = u16(b, p + LOC_METHOD)
            val nameLen = u16(b, p + LOC_NAME)
            val data = p + LOC_SIZE + nameLen + u16(b, p + LOC_EXTRA)
            if (data > b.size) fail(Reason.NOT_ZIP)
            val name = name(b, p + LOC_SIZE, nameLen, flags)
            var packed = u32(b, p + LOC_PACKED)
            var inflated: ByteArray? = null
            if (flags and DESCRIPTOR != 0) {
                // sizes after the data: a deflated stream ends itself, a stored one cannot be found
                if (method != DEFLATED) fail(Reason.NOT_ZIP)
                if (flags and ENCRYPTED != 0) fail(Reason.ENCRYPTED, name)
                val (bytes, used) = inflate(b, data, b.size - data, null, minOf(SkinLimits.MAX_ENTRY_BYTES, budget - held), name)
                held += bytes.size
                inflated = bytes
                packed = used
            }
            if (packed < 0 || data + packed > b.size) fail(Reason.NOT_ZIP)
            out += Entry(name, flags, method, data, packed.toInt(), inflated)
            p = data + packed.toInt()
            if (flags and DESCRIPTOR != 0) p += if (p + 4 <= b.size && u32(b, p) == DESCRIPTOR_SIG) DESCRIPTOR_SIZE + 4 else DESCRIPTOR_SIZE
        }
        if (out.isEmpty()) fail(Reason.NOT_ZIP)
        return out
    }

    private fun unpack(b: ByteArray, e: Entry, left: Long): ByteArray {
        if (e.flags and ENCRYPTED != 0) fail(Reason.ENCRYPTED, e.name)
        val cap = minOf(SkinLimits.MAX_ENTRY_BYTES, left)
        return when (e.method) {
            STORED -> {
                if (e.packed > SkinLimits.MAX_ENTRY_BYTES) fail(Reason.UNPACKED_TOO_BIG, e.name)
                if (e.packed > left) fail(Reason.UNPACKED_TOO_BIG, e.name)
                b.copyOfRange(e.data, e.data + e.packed)
            }
            DEFLATED -> inflate(b, e.data, e.packed, e.packed.toLong(), cap, e.name).first
            // ENCRYPTED's case too, as its reason says: a file encrypted or packed in a way not read
            else -> fail(Reason.ENCRYPTED, e.name)
        }
    }

    // [packed] is the ratio's base; none (a local scan's), the bytes read so far, and the stream must end
    private fun inflate(b: ByteArray, at: Int, len: Int, packed: Long?, cap: Long, name: String): Pair<ByteArray, Long> {
        val inf = Inflater(true)
        try {
            inf.setInput(b, at, len)
            val out = ByteArrayOutputStream()
            val buf = ByteArray(BUFFER)
            while (!inf.finished()) {
                val n = inf.inflate(buf)
                if (n == 0 && (inf.needsInput() || inf.needsDictionary())) {
                    if (packed == null) fail(Reason.NOT_ZIP, name)
                    break
                }
                out.write(buf, 0, n)
                val size = out.size().toLong()
                if (size > cap) fail(Reason.UNPACKED_TOO_BIG, name)
                if (size > SkinLimits.RATIO_FROM && size > (packed ?: inf.bytesRead) * SkinLimits.MAX_RATIO) fail(Reason.UNPACKED_TOO_BIG, name)
            }
            // the data ran out before the stream's end: a file cut short, never taken as whole
            if (!inf.finished()) fail(Reason.NOT_ZIP, name)
            return out.toByteArray() to inf.bytesRead
        } catch (x: DataFormatException) {
            fail(Reason.NOT_ZIP, name, x)
        } finally {
            inf.end()
        }
    }

    // UTF-8 if flagged or valid, else GB18030 (Chinese tools' ZIPs); one leading out refused
    private fun name(b: ByteArray, at: Int, len: Int, flags: Int): String {
        val raw = b.copyOfRange(at, at + len)
        val text = if (flags and UTF8 != 0) String(raw, Charsets.UTF_8) else strictUtf8(raw) ?: String(raw, GB18030)
        val name = text.replace('\\', '/')
        val parts = name.split('/')
        val out = name.startsWith("/") || DRIVE.containsMatchIn(name)
        if (out || parts.any { it == ".." } || name.any { it < ' ' }) fail(Reason.UNSAFE_NAME, name)
        return parts.filter { it.isNotEmpty() && it != "." }.joinToString("/") + if (name.endsWith("/")) "/" else ""
    }

    // null where it is not UTF-8: the failure is the answer
    @Suppress("SwallowedException")
    private fun strictUtf8(raw: ByteArray): String? = try {
        Charsets.UTF_8.newDecoder().onMalformedInput(CodingErrorAction.REPORT).onUnmappableCharacter(CodingErrorAction.REPORT)
            .decode(ByteBuffer.wrap(raw)).toString()
    } catch (e: CharacterCodingException) {
        null
    }

    private fun fail(reason: Reason, detail: String = "", cause: Throwable? = null): Nothing = throw SkinError(reason, detail, cause)

    val GB18030: Charset = Charset.forName("GB18030")

    private fun u16(b: ByteArray, at: Int) = if (at + 2 > b.size) 0 else (b[at].toInt() and BYTE) or (b[at + 1].toInt() and BYTE shl BITS)
    private fun u32(b: ByteArray, at: Int): Long = if (at < 0 || at + 4 > b.size) -1 else (u16(b, at).toLong() or (u16(b, at + 2).toLong() shl BITS * 2))

    private const val BUFFER = 64 * 1024
    private const val LOCAL = 0x04034b50L
    private const val CENTRAL = 0x02014b50L
    private const val END = 0x06054b50L
    private const val DESCRIPTOR_SIG = 0x08074b50L
    private const val DESCRIPTOR_SIZE = 12
    private const val END_SIZE = 22
    private const val END_COUNT = 10
    private const val END_OFFSET = 16
    private const val MAX_COMMENT = 0xFFFF
    private const val CEN_SIZE = 46
    private const val CEN_FLAGS = 8
    private const val CEN_METHOD = 10
    private const val CEN_PACKED = 20
    private const val CEN_NAME = 28
    private const val CEN_EXTRA = 30
    private const val CEN_COMMENT = 32
    private const val CEN_LOCAL = 42
    private const val LOC_SIZE = 30
    private const val LOC_FLAGS = 6
    private const val LOC_METHOD = 8
    private const val LOC_PACKED = 18
    private const val LOC_NAME = 26
    private const val LOC_EXTRA = 28
    private const val ENCRYPTED = 1
    private const val DESCRIPTOR = 8
    private const val UTF8 = 0x800
    private const val STORED = 0
    private const val DEFLATED = 8
    private const val BYTE = 0xFF
    private const val BITS = 8
    private val DRIVE = Regex("^[A-Za-z]:")
}
