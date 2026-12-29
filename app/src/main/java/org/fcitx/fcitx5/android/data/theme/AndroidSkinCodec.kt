/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.theme

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.fonts.Font
import org.fcitx.fcitx5.android.engine.rs.SkinCodec
import org.fcitx.fcitx5.android.engine.rs.SkinPicture
import java.io.File
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.security.GeneralSecurityException
import javax.crypto.Cipher
import javax.crypto.spec.IvParameterSpec
import javax.crypto.spec.SecretKeySpec

internal object AndroidSkinCodec : SkinCodec {
    override fun picture(file: File, mostPixels: Long): SkinPicture? {
        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeFile(file.path, bounds)
        val w = bounds.outWidth
        val h = bounds.outHeight
        if (w <= 0 || h <= 0 || w.toLong() * h > mostPixels) return null
        val options = BitmapFactory.Options().apply {
            inPreferredConfig = Bitmap.Config.ARGB_8888
            inPremultiplied = false
        }
        return decode(file, options)?.let(::Decoded)
    }

    private class Decoded(private val bitmap: Bitmap) : SkinPicture {
        override val width = bitmap.width
        override val height = bitmap.height

        override fun rows(y: Int, count: Int): ByteArray {
            val argb = IntArray(width * count)
            bitmap.getPixels(argb, 0, width, 0, y, width, count)
            val out = ByteBuffer.allocate(argb.size * Int.SIZE_BYTES).order(ByteOrder.LITTLE_ENDIAN)
            out.asIntBuffer().put(argb)
            return out.array()
        }

        override fun close() = bitmap.recycle()
    }

    // null where it would not fit in memory: an image not read, as one past the limit is
    @Suppress("SwallowedException")
    private fun decode(file: File, options: BitmapFactory.Options): Bitmap? = try {
        BitmapFactory.decodeFile(file.path, options)
    } catch (e: OutOfMemoryError) {
        null
    }

    override fun fontReads(file: File): Boolean = try {
        Font.Builder(file).build()
        true
    } catch (_: Exception) {
        false
    }

    // by hand: a CipherInputStream may pass over a wrong padding
    override fun unseal(sealed: File, into: File, key: ByteArray, iv: ByteArray): Boolean = try {
        val cipher = Cipher.getInstance("AES/CBC/PKCS5Padding")
        cipher.init(Cipher.DECRYPT_MODE, SecretKeySpec(key, "AES"), IvParameterSpec(iv))
        into.outputStream().use { to ->
            sealed.forEachBlock(STREAM_BUFFER) { part, n -> cipher.update(part, 0, n)?.let(to::write) }
            to.write(cipher.doFinal())
        }
        true
    } catch (_: GeneralSecurityException) {
        false
    }

    private const val STREAM_BUFFER = 64 * 1024
}
