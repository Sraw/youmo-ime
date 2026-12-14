/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings.behavior

import android.content.Context
import android.widget.LinearLayout
import android.widget.TextView
import androidx.appcompat.app.AlertDialog
import androidx.preference.Preference
import com.google.android.material.checkbox.MaterialCheckBox
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.prefs.ManagedPreferenceUi
import org.fcitx.fcitx5.android.input.keyboard.KeyDrawing
import splitties.dimensions.dp

/** The four ways' settings, as 滑动方向 and 滑动图标位置 show them: up, down, left, right (the scene's mark_places order). */
internal object SwipeWays {
    val names = listOf(R.string.swipe_up, R.string.swipe_down, R.string.swipe_left, R.string.swipe_right)

    private val keyboard get() = AppPrefs.getInstance().keyboard

    val switches get() = with(keyboard) { listOf(swipeUp, swipeDown, swipeLeft, swipeRight) }

    val positions get() = with(keyboard) { listOf(swipeUpPosition, swipeDownPosition, swipeLeftPosition, swipeRightPosition) }

    /** 滑行输入 takes every sideways move first: left and right can't be on with it, their switches kept. */
    fun glide() = keyboard.keyDrawing.getValue() == KeyDrawing.Glide

    fun sideways(way: Int) = way >= 2
}

/** 滑动方向: the four switches in one dialog, stored as its OK is tapped; 滑行输入 picked, left and right greyed and kept. */
class SwipeWaysRow(key: String) : ManagedPreferenceUi<Preference>(key) {

    override fun createUi(context: Context): Preference = object : Preference(context) {
        override fun onClick() {
            ask(context) { notifyChanged() }
        }
    }.apply {
        key = this@SwipeWaysRow.key
        isIconSpaceReserved = false
        isSingleLineTitle = false
        isPersistent = false
        setTitle(R.string.swipe_ways)
        summaryProvider = Preference.SummaryProvider<Preference> { said(it.context) }
    }

    companion object {
        /** The ways on, else 都关着; with 滑行输入 the note why left and right do nothing. */
        fun said(ctx: Context): String {
            val on = SwipeWays.switches.withIndex().filter { it.value.getValue() }.map { ctx.getString(SwipeWays.names[it.index]) }
            val ways = if (on.isEmpty()) ctx.getString(R.string.swipe_ways_none) else on.joinToString(ctx.getString(R.string.list_separator))
            return if (SwipeWays.glide()) ways + "\n" + ctx.getString(R.string.swipe_sides_glide) else ways
        }

        fun ask(ctx: Context, stored: () -> Unit): AlertDialog {
            val glide = SwipeWays.glide()
            val boxes = SwipeWays.switches.mapIndexed { way, pref ->
                MaterialCheckBox(ctx).apply {
                    setText(SwipeWays.names[way])
                    isChecked = pref.getValue()
                    isEnabled = !(glide && SwipeWays.sideways(way))
                }
            }
            val body = LinearLayout(ctx).apply {
                orientation = LinearLayout.VERTICAL
                setPadding(dp(20), dp(8), dp(20), 0)
                boxes.forEach(::addView)
                if (glide) addView(TextView(ctx).apply {
                    setText(R.string.swipe_sides_glide)
                    setPadding(dp(4), dp(4), 0, 0)
                })
            }
            return AlertDialog.Builder(ctx)
                .setTitle(R.string.swipe_ways)
                .setView(body)
                .setPositiveButton(android.R.string.ok) { _, _ ->
                    // a box greyed out keeps its stored value
                    SwipeWays.switches.forEachIndexed { way, pref -> if (boxes[way].isEnabled) pref.setValue(boxes[way].isChecked) }
                    stored()
                }
                .setNegativeButton(android.R.string.cancel, null)
                .show()
        }
    }
}

/** 滑动图标位置: opens [SwipeMarkPlacesFragment] (KeysSettingsFragment gives it the way there); stored nowhere itself. */
class SwipePlacesRow(key: String) : ManagedPreferenceUi<Preference>(key) {
    override fun createUi(context: Context) = Preference(context).apply {
        key = this@SwipePlacesRow.key
        isIconSpaceReserved = false
        isSingleLineTitle = false
        isPersistent = false
        setTitle(R.string.swipe_mark_places)
        setSummary(R.string.swipe_mark_places_summary)
    }
}
