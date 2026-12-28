/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings.im

import android.app.Activity
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RectF
import android.view.View.MeasureSpec
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.rs.RustSchemes
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(qualifiers = "w360dp-h800dp-xhdpi")
class SchemeMapViewTest {

    private class Heard(bitmap: Bitmap) : Canvas(bitmap) {
        val keys = mutableListOf<RectF>()
        val outside = mutableListOf<String>()

        override fun drawRoundRect(left: Float, top: Float, right: Float, bottom: Float, rx: Float, ry: Float, paint: Paint) {
            keys += RectF(left, top, right, bottom)
        }

        override fun drawText(text: String, x: Float, y: Float, paint: Paint) {
            val half = paint.measureText(text) / 2
            val said = RectF(x - half, y + paint.ascent() * CAP, x + half, y + paint.descent())
            if (!keys.last().contains(said)) outside += text
        }
    }

    @Uat("SP-134")
    @Test
    fun whateverAKeyHoldsStaysInIt() {
        val activity = Robolectric.buildActivity(Activity::class.java).get().apply { setTheme(R.style.Theme_FcitxAppTheme) }
        fun key(finals: String) = RustSchemes.Key("H", "zh", finals)
        val two = listOf(listOf(key("ia ua")))
        val five = listOf(List(10) { key("a") }, List(9) { key(if (it == 3) "o uai uan üan iong" else "a") })
        val heights = listOf(two, five).map { rows ->
            val view = SchemeMapView(activity, RustSchemes.KeyMap(rows, ""))
            view.measure(MeasureSpec.makeMeasureSpec(640, MeasureSpec.EXACTLY), MeasureSpec.UNSPECIFIED)
            view.layout(0, 0, view.measuredWidth, view.measuredHeight)
            val canvas = Heard(Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888))
            view.draw(canvas)
            assertEquals(emptyList<String>(), canvas.outside)
            view.height / rows.size
        }
        assertEquals(true, heights[1] > heights[0])
    }

    private companion object {
        // letters reach about this much of the ascent
        const val CAP = 0.8f
    }
}
