/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.theme

import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.scene.skin.Pixels
import org.fcitx.fcitx5.android.uat.SkinUatSamples
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.ByteArrayOutputStream
import java.io.File
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.zip.CRC32
import javax.crypto.Cipher
import javax.crypto.spec.IvParameterSpec
import javax.crypto.spec.SecretKeySpec

@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class AndroidSkinCodecTest {
    @get:Rule
    val folder = TemporaryFolder()

    private fun file(bytes: ByteArray): File = folder.newFile().apply { writeBytes(bytes) }

    private fun picture(bytes: ByteArray, most: Long = 100) = AndroidSkinCodec.picture(file(bytes), most)

    @Test
    fun aPicturesRowsAreItsColours() {
        // opaque colours and a transparent corner: not premultiplied
        val p = Pixels(5, 4, IntArray(20) { if (it == 0) 0 else 0xFF000000.toInt() or (it * 0x0A0B0C) })
        picture(SkinUatSamples.png(p))!!.use { read ->
            assertEquals(5 to 4, read.width to read.height)
            fun argb(b: ByteArray) = IntArray(b.size / 4).also { ByteBuffer.wrap(b).order(ByteOrder.LITTLE_ENDIAN).asIntBuffer().get(it) }
            assertArrayEquals(p.argb, argb(read.rows(0, 4)))
            assertArrayEquals(p.argb.copyOfRange(5, 15), argb(read.rows(1, 2)))
        }
    }

    @Test
    fun aHugeImageIsNotDecoded() {
        // refused from its size alone
        assertNull(picture(header(5000, 5000), 24_999_999))
        assertNull(picture("not an image".toByteArray()))
    }

    @Test
    fun aFontReadsOnlyWhereItIsOne() {
        assertTrue(AndroidSkinCodec.fontReads(file(SkinUatSamples.font)))
        assertFalse(AndroidSkinCodec.fontReads(file("not a font".toByteArray())))
        assertFalse(AndroidSkinCodec.fontReads(file(ByteArray(0))))
    }

    @Test
    fun whatIsSealedIsDecryptedWholeOrNotAtAll() {
        val key = ByteArray(32) { it.toByte() }
        val iv = ByteArray(16) { (it * 3).toByte() }
        val plain = ByteArray(200_000) { (it * 31 % 251).toByte() }
        val sealed = Cipher.getInstance("AES/CBC/PKCS5Padding").run {
            init(Cipher.ENCRYPT_MODE, SecretKeySpec(key, "AES"), IvParameterSpec(iv))
            doFinal(plain)
        }
        val into = File(folder.root, "plain")
        fun opens(b: ByteArray) = AndroidSkinCodec.unseal(file(b), into, key, iv)
        assertTrue(opens(sealed))
        assertArrayEquals(plain, into.readBytes())
        assertFalse(opens(sealed.copyOf(sealed.size - 5)))
        assertFalse(opens(sealed.copyOf(sealed.size - 16)))
        assertFalse(opens(sealed.copyOf().also { it[it.size - 1] = (it[it.size - 1] + 1).toByte() }))
    }

    // a PNG of its signature, an IHDR of [w]×[h] and IEND: what a header read sees
    private fun header(w: Int, h: Int): ByteArray {
        val out = ByteArrayOutputStream()
        out.write(byteArrayOf(0x89.toByte(), 'P'.code.toByte(), 'N'.code.toByte(), 'G'.code.toByte(), 13, 10, 26, 10))
        fun chunk(type: String, data: ByteArray) {
            out.write(ByteBuffer.allocate(4).putInt(data.size).array())
            val body = type.toByteArray() + data
            out.write(body)
            out.write(ByteBuffer.allocate(4).putInt(CRC32().also { it.update(body) }.value.toInt()).array())
        }
        chunk("IHDR", ByteBuffer.allocate(13).putInt(w).putInt(h).put(8).put(6).put(0).put(0).put(0).array())
        chunk("IEND", ByteArray(0))
        return out.toByteArray()
    }
}
