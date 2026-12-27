/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.core.CoreLog
import org.fcitx.fcitx5.android.engine.rs.ffi.RsSkin
import org.fcitx.fcitx5.android.engine.rs.ffi.RsSkinRefusal
import org.fcitx.fcitx5.android.engine.rs.ffi.RsSkinStep
import org.fcitx.fcitx5.android.engine.rs.ffi.SkinJob
import java.io.Closeable
import java.io.File
import java.io.IOException
import java.io.InputStream

/** What a skin's conversion asks of the system, each on the thread that converts. */
interface SkinCodec {
    /** Null where [file] does not read, or has more than [mostPixels]. */
    fun picture(file: File, mostPixels: Long): SkinPicture?

    fun fontReads(file: File): Boolean

    /** [sealed] decrypted whole to [into], by AES in CBC with PKCS#7; false where it does not open. */
    fun unseal(sealed: File, into: File, key: ByteArray, iv: ByteArray): Boolean
}

interface SkinPicture : Closeable {
    val width: Int
    val height: Int

    /** [count] rows from the [y]th: ARGB, not premultiplied, little-endian. */
    fun rows(y: Int, count: Int): ByteArray
}

class SkinRefused(val why: RsSkinRefusal) : Exception("$why")

/** The phone's storage took no more. */
class SkinNotSaved(reason: String?, cause: Throwable? = null) : IOException(reason, cause)

/** Another input method's skin as a theme's files, by `youmo-themes`. Throws a [LinkageError] where the library does not load. */
object RustSkins {
    /** [millis] to convert it in; [unsealed]: how large the files of a sealed one may be, where less than the format's limit. */
    class Most(val millis: Long, val unsealed: Int = Int.MAX_VALUE)

    /**
     * [src], a file named [fileName], into [folder], an empty one of the import's own; [src] is closed, and not read where the
     * name alone tells it is not converted. [own]: whether a name is one of the app's own themes'. Throws a [SkinRefused], a
     * [SkinNotSaved], and [src]'s [IOException]. Interrupted, it stops, broken; [folder] is the caller's to delete.
     */
    fun convert(src: InputStream, fileName: String, folder: File, most: Most, codec: SkinCodec, own: (String) -> Boolean): RsSkin =
        SkinJob(fileName, folder.path, most.millis.toUInt(), most.unsealed).use { job ->
            src.use { given(it, job) }
            var made: RsSkin? = null
            while (made == null) {
                if (Thread.currentThread().isInterrupted) throw SkinRefused(RsSkinRefusal.Broken)
                when (val step = job.next(WAIT_MILLIS)) {
                    is RsSkinStep.Working -> Unit
                    is RsSkinStep.Picture -> job.answer(shown(job, codec.picture(File(step.file), step.mostPixels)))
                    is RsSkinStep.Font -> job.answer(codec.fontReads(File(step.file)))
                    is RsSkinStep.Sealed -> job.answer(unsealed(step, codec))
                    is RsSkinStep.Name -> job.answer(own(step.name))
                    is RsSkinStep.Done -> made = step.skin
                    is RsSkinStep.Refused -> throw SkinRefused(step.why)
                    is RsSkinStep.Failed -> throw SkinNotSaved(step.reason)
                    is RsSkinStep.Panicked -> {
                        CoreLog.e("a skin's conversion panicked: ${step.trace}")
                        throw SkinRefused(RsSkinRefusal.Broken)
                    }
                }
            }
            made
        }

    private fun given(src: InputStream, job: SkinJob) {
        val buffer = ByteArray(PART)
        var wanted = job.give(ByteArray(0))
        while (wanted) {
            val n = src.read(buffer)
            if (n < 0 || Thread.currentThread().isInterrupted) break
            wanted = job.give(buffer.copyOf(n))
        }
    }

    private fun shown(job: SkinJob, picture: SkinPicture?): Boolean = picture?.use {
        val taken = job.picture(it.width, it.height)
        if (taken) {
            val strip = maxOf(1, PART / it.width)
            for (y in 0 until it.height step strip) job.rows(it.rows(y, minOf(strip, it.height - y)))
        }
        taken
    } ?: false

    private fun unsealed(step: RsSkinStep.Sealed, codec: SkinCodec): Boolean = try {
        codec.unseal(File(step.file), File(step.into), hex(step.key), hex(step.iv))
    } catch (e: IOException) {
        throw SkinNotSaved(e.message, e)
    }

    private fun hex(s: String) = ByteArray(s.length / 2) { s.substring(2 * it, 2 * it + 2).toInt(HEX).toByte() }

    // how long a let go import may wait for the job's answer
    private const val WAIT_MILLIS = 100u
    private const val PART = 1 shl 18
    private const val HEX = 16
}
