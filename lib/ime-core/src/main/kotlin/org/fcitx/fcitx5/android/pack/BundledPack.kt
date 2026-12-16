/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.pack

import java.io.FilterInputStream
import java.io.IOException
import java.io.InputStream
import java.util.zip.ZipInputStream

/** A pack that comes with the app (Google Play's fast-follow asset pack), put on the shelf by the same import as a picked file's. */
object BundledPack {

    // a manifest lists a few hundred files: far below this
    private const val MAX_MANIFEST = 1 shl 20
    private const val BUFFER = 8192
    private const val PERCENT = 100

    // the import's own (shelf.rs DEFAULT_MARGIN)
    private const val MARGIN = 32L shl 20

    // the shelf's directories; an import under way writes in ".staging-…"
    private val GENERATION = Regex("g\\d+-\\d+")
    private const val STAGING = ".staging-"

    /** Whether [bundled] goes in over what is there: nothing, one damaged or this app cannot use, or an older one; a user's newer one stays. */
    fun installs(installed: PackStatus, bundled: PackManifest): Boolean = when (installed) {
        PackStatus.Missing, is PackStatus.Damaged, is PackStatus.NeedsUpdate, is PackStatus.NeedsNewerApp -> true
        is PackStatus.Ready -> installed.manifest.engine != bundled.engine || installed.manifest.version < bundled.version
    }

    /** The pack on the shelf beside the one the app ships. */
    enum class Standing {
        /** None the keyboard types with. */
        NONE,

        /** One it types with, older than the app's: to be replaced, while typing goes on. */
        OLDER,
        CURRENT,
    }

    /** [installed] beside the [shipped] version, known without Play's copy. */
    fun standing(installed: PackStatus, shipped: Int): Standing = when {
        installed !is PackStatus.Ready -> Standing.NONE
        installed.manifest.version < shipped -> Standing.OLDER
        else -> Standing.CURRENT
    }

    /**
     * Bytes to free before the [shipped] pack (its size) goes in beside the one in use, 0 with room: Play's copy, less what is
     * downloaded ([done]) or nothing once it is there ([copied]), and the import's.
     */
    fun roomShort(shipped: Long, copied: Boolean, done: Long, free: Long): Long {
        val copy = if (copied) 0 else (shipped - done).coerceIn(0, shipped)
        return (copy + shipped + MARGIN - free).coerceAtLeast(0)
    }

    enum class Tidy {
        WAIT,

        /** No host runs: nothing reads them. */
        DELETE,

        /** The host may read them still: restarted, then deleted. */
        RESTART,
    }

    /** The packs no longer used among [names], the shelf's directory of the kind whose pack in use is [used]. */
    fun replaced(names: Collection<String>, used: String): Set<String> = names.filterTo(HashSet()) { it != used && GENERATION.matches(it) }

    /**
     * What to do about the replaced packs an import left because the host did not restart in time. Only about those also
     * there at the look before ([seen]): an import just done still deletes its own. Not while another import writes (it
     * restarts the host itself), nor over a word being typed.
     */
    fun tidy(seen: Set<String>, names: Collection<String>, used: String, running: Boolean, composing: Boolean): Tidy = when {
        replaced(names, used).none { it in seen } || names.any { it.startsWith(STAGING) } || composing -> Tidy.WAIT
        running -> Tidy.RESTART
        else -> Tidy.DELETE
    }

    /** The download's percent, null while its size is not known. */
    fun percent(done: Long, total: Long): Int? = if (total <= 0) null else (done.coerceIn(0, total) * PERCENT / total).toInt()

    /** The manifest at the head of [input] (not closed), unchecked: the import checks it; null if it is no pack. */
    fun manifestOf(input: InputStream): PackManifest? = try {
        val zip = ZipInputStream(input)
        if (zip.nextEntry?.name != PackManifest.NAME) {
            null
        } else {
            // not readNBytes: Android 10 has none
            val out = java.io.ByteArrayOutputStream()
            val buf = ByteArray(BUFFER)
            while (out.size() <= MAX_MANIFEST) {
                val n = zip.read(buf)
                if (n < 0) break
                out.write(buf, 0, n)
            }
            if (out.size() > MAX_MANIFEST) null else PackManifest.parse(out.toByteArray())
        }
    } catch (_: IOException) {
        null
    } catch (_: IllegalArgumentException) {
        null
    }

    /**
     * Imports the bundled pack [open] gives when [installs] says so; null when there is none (a build without it) or nothing is
     * to do. [open] is called again for the import, the first stream only read for its head. The import's first read asks
     * [installs] again: the app's import reads only under its lock, so a pack the user picked meanwhile stays (null).
     */
    fun install(open: () -> InputStream?, status: (PackKind) -> PackStatus, import: (InputStream) -> ImportResult): ImportResult? {
        val manifest = open()?.use(::manifestOf) ?: return null
        val still = { installs(status(manifest.kind), manifest) }
        if (!still()) return null
        return open()?.use {
            val checked = Checked(it, still)
            val result = import(checked)
            if (checked.dropped) null else result
        }
    }

    private class Checked(input: InputStream, private val still: () -> Boolean) : FilterInputStream(input) {
        var dropped = false
            private set
        private var asked = false

        private fun ask() {
            if (asked) return
            asked = true
            if (!still()) {
                dropped = true
                throw IOException("no longer needed")
            }
        }

        override fun read(): Int {
            ask()
            return super.read()
        }

        override fun read(b: ByteArray, off: Int, len: Int): Int {
            ask()
            return super.read(b, off, len)
        }
    }
}
