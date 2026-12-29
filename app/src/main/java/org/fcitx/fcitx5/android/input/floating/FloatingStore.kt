/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.floating

import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.rs.RustFloating
import org.fcitx.fcitx5.android.input.floating.FloatingKeyboard.Spot

/** No view needed, so the keyboard's size is known before its view is (KeyboardArea.floatingSize). */
object FloatingStore {

    private val prefs get() = AppPrefs.getInstance().internal

    // read as kept while the finger is down, written as it lifts
    private var resizing: Pair<Boolean, Int>? = null

    /** Else the one place 0.6.0 kept. */
    fun spot(landscape: Boolean): Spot = prefs.run {
        val old = Spot(floatingKeyboardX.getValue(), floatingKeyboardY.getValue())
        if (landscape) RustFloating.keptSpot(floatingLandscapeX.getValue(), floatingLandscapeY.getValue(), old)
        else RustFloating.keptSpot(floatingPortraitX.getValue(), floatingPortraitY.getValue(), old)
    }

    fun keepSpot(landscape: Boolean, spot: Spot) = prefs.run {
        (if (landscape) floatingLandscapeX else floatingPortraitX).setValue(spot.x)
        (if (landscape) floatingLandscapeY else floatingPortraitY).setValue(spot.y)
    }

    fun places(landscape: Boolean) = object : FloatingPlacer.Places {
        override fun spot() = spot(landscape)
        override fun keep(spot: Spot) = keepSpot(landscape, spot)
    }

    /** 悬浮语音键盘's own, null never dragged. */
    fun voiceSpot(landscape: Boolean): Spot? = voicePlace(landscape).let { (x, y) -> Spot(x.getValue(), y.getValue()) }.takeIf { it.x >= 0 && it.y >= 0 }

    /** Null: back where it first was. */
    fun keepVoiceSpot(landscape: Boolean, spot: Spot?) = voicePlace(landscape).let { (x, y) ->
        x.setValue(spot?.x ?: -1f)
        y.setValue(spot?.y ?: -1f)
    }

    private fun voicePlace(landscape: Boolean) = AppPrefs.getInstance().internal.run {
        if (landscape) voiceBoardLandscapeX to voiceBoardLandscapeY else voiceBoardPortraitX to voiceBoardPortraitY
    }

    /** Negative: never set (its default then). */
    fun widthDp(landscape: Boolean): Float =
        resizing?.takeIf { it.first == landscape }?.second?.toFloat() ?: width(landscape).getValue()

    /** Not kept till [keepWidth]. */
    fun resizing(landscape: Boolean, widthDp: Int?) {
        resizing = widthDp?.let { landscape to it }
    }

    fun keepWidth(landscape: Boolean, widthDp: Int) {
        resizing = null
        width(landscape).setValue(widthDp.toFloat())
    }

    private fun width(landscape: Boolean) = if (landscape) prefs.floatingLandscapeWidthDp else prefs.floatingPortraitWidthDp
}
