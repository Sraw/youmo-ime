/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings

import android.content.Context
import androidx.core.view.WindowInsetsCompat
import androidx.preference.ListPreference
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.prefs.ManagedPreferenceUi
import org.fcitx.fcitx5.android.engine.rs.RustKeyboardSizes
import org.fcitx.fcitx5.android.input.keyboard.KeyboardArea

/** 键盘底部边距's list ([ManagedPreferenceUi.BottomPadding]); 自己调 asks for the distance with two sliders. */
class BottomPaddingPreference(context: Context, private val padding: ManagedPreferenceUi.BottomPadding) : ListPreference(context) {

    /** The page's window's. */
    var insets: () -> WindowInsetsCompat? = { null }

    /** The sliders' values as they are dragged, null as the dialog closes. */
    var onTry: ((Pair<Int, Int>?) -> Unit)? = null

    // never written back as it opens (see Levels.opening)
    private var opening = false

    init {
        key = padding.key
        isIconSpaceReserved = false
        isSingleLineTitle = false
        setTitle(padding.title)
        setDialogTitle(padding.title)
        setDefaultValue("0")
        list()
        summaryProvider = SummaryProvider<BottomPaddingPreference> { it.said() }
    }

    private fun list() {
        val at = padding.current()
        val old = at - RustKeyboardSizes.OLD_STEP
        val names = listOf(R.string.follow_theme, R.string.level_flush, R.string.level_own).map(context::getString)
        entries = (names + if (old >= 0) listOf(context.getString(R.string.level_picked_before, context.getString(OLD_STEPS[old]))) else emptyList()).toTypedArray()
        entryValues = (names.indices + if (old >= 0) listOf(at) else emptyList()).map { it.toString() }.toTypedArray()
    }

    private fun said(): String {
        val (portrait, landscape) = padding.held()
        val now = if (padding.current() == RustKeyboardSizes.OWN) context.getString(R.string.bottom_padding_own, portrait, landscape) else entry
        return "$now\n${context.getString(R.string.bottom_padding_hint)}"
    }

    override fun getPersistedString(defaultReturnValue: String?) = padding.current().toString()

    override fun onSetInitialValue(defaultValue: Any?) {
        opening = true
        try {
            super.onSetInitialValue(defaultValue)
        } finally {
            opening = false
        }
    }

    override fun persistString(value: String?) = opening || pick(value, again = false)

    private fun pick(value: String?, again: Boolean) = padding.pick(value?.toIntOrNull() ?: -1, again).also { list() }

    override fun callChangeListener(newValue: Any?): Boolean {
        if (!super.callChangeListener(newValue)) return false
        if (newValue == RustKeyboardSizes.OWN.toString()) {
            ask()
            return false
        }
        // setValue sees no change in the shown one: picked all the same
        if (newValue == value) pick(value, again = true)
        return true
    }

    private fun ask() {
        val (portrait, landscape) = KeyboardArea.fromEdge(context, insets())
        TwinSeekBarPreference(context).apply {
            unit = "dp"
            label = context.getString(R.string.portrait)
            secondaryLabel = context.getString(R.string.landscape)
            setDialogTitle(R.string.level_own)
            dialogMessage = listOfNotNull(
                context.getString(R.string.bottom_padding_message),
                context.getString(R.string.bottom_padding_wide).takeIf { KeyboardArea.wideUpright(context) },
            ).joinToString("\n")
            onDrag = { p, l -> onTry?.invoke(p to l) }
            onDialogClosed = { onTry?.invoke(null) }
            onDefault = { this@BottomPaddingPreference.value = "0" }
            setOnPreferenceChangeListener { _, picked ->
                val (p, l) = picked as Pair<*, *>
                val (over, overLandscape) = KeyboardArea.keptOver()
                // one not moved stays where it is, whatever the bar the slider's start was worked out with
                padding.own(p as Int, l as Int, (if (p == portrait) over else -1) to (if (l == landscape) overLandscape else -1))
                list()
                val now = padding.current().toString()
                if (now != this@BottomPaddingPreference.value) this@BottomPaddingPreference.value = now else this@BottomPaddingPreference.notifyChanged()
                false
            }
        }.ask(portrait, landscape)
    }

    private companion object {
        val OLD_STEPS = listOf(R.string.level_none, R.string.level_little, R.string.level_more)
    }
}
