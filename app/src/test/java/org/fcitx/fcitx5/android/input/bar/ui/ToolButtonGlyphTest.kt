/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.bar.ui

import android.content.res.ColorStateList
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.engine.assertRows
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** A glyph button's character tinted as the icons are: by the button's state, and as see-through as the image is made. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class)
class ToolButtonGlyphTest {

    private class Row(val why: String, val set: ToolButton.Glyph.() -> Unit, val color: Int, val alpha: Int)

    // the inkiest pixel: a stroke's inside, the paint's own colour and alpha
    private fun drawn(g: ToolButton.Glyph): Int {
        val bitmap = Bitmap.createBitmap(SIZE, SIZE, Bitmap.Config.ARGB_8888)
        g.setBounds(0, 0, SIZE, SIZE)
        g.draw(Canvas(bitmap))
        return IntArray(SIZE * SIZE).also { bitmap.getPixels(it, 0, SIZE, 0, 0, SIZE, SIZE) }.maxBy { Color.alpha(it) }
    }

    @Test
    fun itsTintFollowsTheStateTimesTheImagesAlpha() = assertRows(
        listOf(
            Row("the image's alpha, then a tint: the tint's colour, still that see-through", {
                alpha = 97
                setTintList(ColorStateList.valueOf(Color.RED))
            }, Color.RED, 97),
            Row("pressed: the tint's pressed colour", {
                setTintList(ColorStateList(arrayOf(intArrayOf(android.R.attr.state_pressed), intArrayOf()), intArrayOf(Color.BLUE, Color.RED)))
                setState(intArrayOf(android.R.attr.state_pressed))
            }, Color.BLUE, 255),
            Row("a half see-through tint, the image half too: a quarter", {
                setTintList(ColorStateList.valueOf(Color.argb(128, 255, 0, 0)))
                alpha = 128
            }, Color.RED, 64),
        ),
        { it.why },
    ) { row ->
        val px = drawn(ToolButton.Glyph("W").apply(row.set))
        assertEquals(Color.rgb(Color.red(row.color), Color.green(row.color), Color.blue(row.color)), px or Color.BLACK)
        assertEquals(row.alpha.toFloat(), Color.alpha(px).toFloat(), 2f)
    }

    private companion object {
        const val SIZE = 64
    }
}
