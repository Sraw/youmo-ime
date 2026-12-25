/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input

import android.graphics.Bitmap
import android.graphics.Typeface
import android.view.View
import org.fcitx.fcitx5.android.data.theme.TestThemes
import org.fcitx.fcitx5.android.data.theme.ThemeAssets
import org.fcitx.fcitx5.android.scene.look.BoardBase
import org.fcitx.fcitx5.android.scene.look.Crop
import org.fcitx.fcitx5.android.scene.look.Picture
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNotSame
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.GraphicsMode

/** The picture's bottom row, which a bar the system paints under the keys is given, read as the base shows it. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class PictureHostTest {

    private val decoder = ThemeAssets.decoder
    private val runner = ThemeAssets.runner
    private val poster = ThemeAssets.poster
    private val queued = mutableListOf<Runnable>()

    @Before
    fun setUp() {
        ThemeAssets.clear()
        ThemeAssets.decoder = object : ThemeAssets.Decoder {
            override fun size(path: String) = intArrayOf(W, H).takeIf { path == FILE }

            override fun decode(path: String, sample: Int): Bitmap? =
                Bitmap.createBitmap(W / sample, H / sample, Bitmap.Config.ARGB_8888).apply { eraseColor(RED) }.takeIf { path == FILE }

            override fun typeface(path: String): Typeface? = null
        }
        ThemeAssets.runner = { queued += it }
        ThemeAssets.poster = { it.run() }
    }

    @After
    fun tearDown() {
        ThemeAssets.decoder = decoder
        ThemeAssets.runner = runner
        ThemeAssets.poster = poster
        ThemeAssets.clear()
    }

    private fun runQueued() {
        while (queued.isNotEmpty()) queued.removeAt(0).run()
    }

    // the bug: a bar's view placing the base's blur first, the base reused it and the row was never read
    @Test
    fun theBottomRowIsReadWhicheverViewPlacesTheBasesBlurFirst() {
        val look = TestThemes.PixelLight.look.copy(picture = Picture("src.png", Crop(FILE, null, 0), null, 100, 0), base = BoardBase.Picture)
        val ctx = RuntimeEnvironment.getApplication()
        val base = View(ctx).apply { layout(0, 0, W, H) }
        val bar = View(ctx).apply { layout(0, 0, W, H / 8) }
        val told = mutableListOf<Int?>()
        val host = PictureHost(look, base, false) { told += it }
        val paint = PicturePaint()
        // the bar's own blur is not the base's: its bottom row is not what the keys end on
        repeat(2) {
            host.paint(bar, 4, 100, paint)
            runQueued()
        }
        assertNotNull(host.paint(bar, 4, 100, paint))
        assertEquals(listOf<Int?>(), told)
        host.paint(bar, 0, 100, paint)
        runQueued()
        assertNotNull(host.paint(bar, 0, 100, paint))
        assertEquals(listOf<Int?>(RED), told)
        assertNotNull(host.paint(base, 0, 100, paint))
        assertEquals("told once", listOf<Int?>(RED), told)
    }

    // the floating keyboard over a docked one's blur: no frame of the plain colour, and its own once it is in
    @Test
    fun anotherWidthDrawsTheBlurOfTheFirstTillItsOwnIsIn() {
        val look = TestThemes.PixelLight.look.copy(picture = Picture("src.png", Crop(FILE, null, 0), null, 100, 8), base = BoardBase.Picture)
        val ctx = RuntimeEnvironment.getApplication()
        fun host(w: Int) = View(ctx).apply { layout(0, 0, w, H) }.let { it to PictureHost(look, it, false) {} }
        val paint = PicturePaint()
        val (docked, wide) = host(W)
        assertNull("none yet", wide.paint(docked, 8, 100, paint))
        ThemeAssets.prefetch(look, false, W, ctx.resources.displayMetrics.density)
        runQueued()
        assertNotNull(wide.paint(docked, 8, 100, paint))
        assertFalse(wide.decoding(8))
        val first = ThemeAssets.standIn(look, false, 8)!!
        val (floating, narrow) = host(W / 2)
        // each frame till then: the decode and the blur are two steps on the decode thread
        var frames = 0
        do {
            assertNotNull("frame $frames", narrow.paint(floating, 8, 100, paint))
            if (!narrow.decoding(8)) break
            assertSame(first, ThemeAssets.standIn(look, false, 8))
            queued.removeAt(0).run()
        } while (++frames < 10)
        assertTrue("$frames frames", frames in 1..9)
        assertNotSame(first, ThemeAssets.standIn(look, false, 8))
    }

    private companion object {
        const val FILE = "p.png"
        const val W = 400
        const val H = 300
        const val RED = 0xFFFF0000.toInt()
    }
}
