/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings.behavior

import android.content.Context
import android.os.Bundle
import android.widget.LinearLayout
import androidx.annotation.StringRes
import androidx.appcompat.app.AlertDialog
import androidx.preference.Preference
import androidx.preference.PreferenceCategory
import androidx.preference.PreferenceScreen
import androidx.preference.SwitchPreferenceCompat
import com.google.android.material.checkbox.MaterialCheckBox
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.rs.RustCommandGroups
import org.fcitx.fcitx5.android.engine.rs.RustVoiceBoard
import org.fcitx.fcitx5.android.engine.rs.RustVoiceBoard.Slot
import org.fcitx.fcitx5.android.input.floating.FloatingStore
import org.fcitx.fcitx5.android.input.keyboard.KeyShortcutLooks
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.ui.common.PaddingPreferenceFragment
import org.fcitx.fcitx5.android.ui.main.settings.CommandPicker
import org.fcitx.fcitx5.android.ui.main.settings.search.PageEntry
import org.fcitx.fcitx5.android.ui.main.settings.search.SearchablePage
import org.fcitx.fcitx5.android.ui.main.settings.search.SearchHighlight
import org.fcitx.fcitx5.android.utils.materialTextInput
import org.fcitx.fcitx5.android.utils.toast
import splitties.dimensions.dp

/** 悬浮语音键盘: its four slots, 撤销 after a talk, and its place. */
class VoiceBoardFragment : PaddingPreferenceFragment() {

    private val prefs = AppPrefs.getInstance().internal
    private lateinit var slots: List<Preference>
    private lateinit var undo: SwitchPreferenceCompat

    override fun onCreatePreferences(savedInstanceState: Bundle?, rootKey: String?) {
        val ctx = requireContext()
        val screen: PreferenceScreen = preferenceManager.createPreferenceScreen(ctx)
        preferenceScreen = screen
        fun row(rowKey: String, @StringRes title: Int, click: () -> Unit) = Preference(ctx).apply {
            key = rowKey
            isIconSpaceReserved = false
            isSingleLineTitle = false
            isPersistent = false
            setTitle(title)
            setOnPreferenceClickListener {
                click()
                true
            }
        }
        val section = PreferenceCategory(ctx).apply {
            isIconSpaceReserved = false
            setTitle(R.string.voice_board_slots)
        }
        screen.addPreference(section)
        slots = NAMES.mapIndexed { i, name -> row(SLOT_KEY + i, name) { edit(i) }.also(section::addPreference) }
        undo = SwitchPreferenceCompat(ctx).apply {
            key = prefs.voiceBoardUndo.key
            isPersistent = false
            isIconSpaceReserved = false
            setTitle(R.string.voice_board_undo)
            setOnPreferenceChangeListener { _, value ->
                prefs.voiceBoardUndo.setValue(value as Boolean)
                true
            }
        }
        val rest = PreferenceCategory(ctx).apply {
            isIconSpaceReserved = false
            setTitle(R.string.voice_board)
        }
        screen.addPreference(rest)
        rest.addPreference(undo)
        rest.addPreference(row(PLACE_KEY, R.string.voice_board_place_reset) {
            for (landscape in listOf(false, true)) FloatingStore.keepVoiceSpot(landscape, null)
            ctx.toast(R.string.voice_board_place_reset_done)
        })
        rest.addPreference(row(RESET_KEY, R.string.voice_board_reset) {
            AlertDialog.Builder(ctx)
                .setTitle(R.string.voice_board_reset)
                .setMessage(R.string.voice_board_reset_ask)
                .setPositiveButton(android.R.string.ok) { _, _ ->
                    prefs.voiceBoardSlots.setValue("")
                    prefs.voiceBoardUndo.setValue(true)
                    show()
                }
                .setNegativeButton(android.R.string.cancel, null)
                .show()
        })
        show()
    }

    // a restore may have changed them under the page
    override fun onResume() {
        super.onResume()
        show()
    }

    private fun show() {
        undo.isChecked = prefs.voiceBoardUndo.getValue()
        RustVoiceBoard.slots(prefs.voiceBoardSlots.getValue()).zip(slots).forEach { (slot, row) -> row.summary = said(requireContext(), slot) }
    }

    private fun set(at: Int, slot: Slot) {
        prefs.voiceBoardSlots.setValue(RustVoiceBoard.withSlot(prefs.voiceBoardSlots.getValue(), at, slot))
        show()
    }

    private fun edit(at: Int) {
        val ctx = requireContext()
        val now = RustVoiceBoard.slots(prefs.voiceBoardSlots.getValue())[at]
        val (layout, field) = ctx.materialTextInput {
            setHint(R.string.voice_board_slot_text)
        }
        if (now.kind != Slot.Kind.COMMAND) field.setText(now.text)
        val variables = MaterialCheckBox(ctx).apply {
            setText(R.string.text_mark_variables)
            isChecked = now.kind == Slot.Kind.VARIABLES
        }
        val body = LinearLayout(ctx).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(20), dp(8), dp(20), 0)
            addView(layout)
            addView(variables)
        }
        AlertDialog.Builder(ctx)
            .setTitle(NAMES[at])
            .setView(body)
            .setPositiveButton(android.R.string.ok) { _, _ ->
                val text = field.text?.toString().orEmpty()
                // nothing typed: as it was
                if (text.isNotEmpty()) set(at, Slot(if (variables.isChecked) Slot.Kind.VARIABLES else Slot.Kind.TEXT, text))
            }
            .setNegativeButton(android.R.string.cancel, null)
            .setNeutralButton(R.string.voice_board_slot_command) { _, _ -> choose(at, now) }
            .show()
    }

    private fun choose(at: Int, now: Slot) {
        val groups = RustCommandGroups.of(scroll = false)
            .map { (group, commands) -> group to commands.filter { RustVoiceBoard.offered(it.key) } }
            .filter { it.second.isNotEmpty() }
        CommandPicker(groups, now.takeIf { it.kind == Slot.Kind.COMMAND }?.let { KeyCommand.ofKey(it.text) }, choice = true) {
            set(at, Slot(Slot.Kind.COMMAND, it.key))
        }.show(AlertDialog.Builder(requireContext()).setTitle(NAMES[at]))
    }

    companion object : SearchablePage {
        const val SLOT_KEY = "voice_board_slot_"
        const val PLACE_KEY = "voice_board_place"
        const val RESET_KEY = "voice_board_reset"
        private val NAMES = listOf(R.string.voice_board_slot_1, R.string.voice_board_slot_2, R.string.voice_board_slot_3, R.string.voice_board_slot_4)

        internal fun said(ctx: Context, slot: Slot): String =
            if (slot.kind != Slot.Kind.COMMAND) slot.text
            else KeyCommand.ofKey(slot.text)?.let { ctx.getString(KeyShortcutLooks.of(it).label) } ?: ctx.getString(R.string.voice_board_unknown)

        override fun searchEntries(context: Context) =
            NAMES.mapIndexed { i, name -> PageEntry(context.getString(name), SearchHighlight.PREF + SLOT_KEY + i) } + listOf(
                PageEntry(context.getString(R.string.voice_board_undo), SearchHighlight.PREF + AppPrefs.getInstance().internal.voiceBoardUndo.key),
                PageEntry(context.getString(R.string.voice_board_place_reset), SearchHighlight.PREF + PLACE_KEY),
                PageEntry(context.getString(R.string.voice_board_reset), SearchHighlight.PREF + RESET_KEY),
            )

        override val notSearched = setOf(
            R.string.voice_board_slots, R.string.voice_board_slot_text, R.string.voice_board_slot_command, R.string.voice_board_unknown,
            R.string.voice_board_place_reset_done, R.string.voice_board_reset_ask, R.string.text_mark_variables,
        )
    }
}
