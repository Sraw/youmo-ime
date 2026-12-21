/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings

import android.content.Context
import android.os.Bundle
import androidx.appcompat.app.AlertDialog
import androidx.preference.Preference
import androidx.preference.SwitchPreferenceCompat
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.rs.RustTwoFinger
import org.fcitx.fcitx5.android.input.keyboard.KeyShortcutLooks
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.ui.common.PaddingPreferenceFragment
import org.fcitx.fcitx5.android.ui.main.settings.search.PageEntry
import org.fcitx.fcitx5.android.ui.main.settings.search.SearchHighlight
import org.fcitx.fcitx5.android.ui.main.settings.search.SearchablePage
import org.fcitx.fcitx5.android.utils.toast

/** 手势: two fingers swiped together over the letters, each way's command (the board crate's two_finger). */
class GestureSettingsFragment : PaddingPreferenceFragment() {

    private val stored = AppPrefs.getInstance().internal.twoFingerGestures

    private lateinit var on: SwitchPreferenceCompat
    private lateinit var ways: List<Preference>

    override fun onCreatePreferences(savedInstanceState: Bundle?, rootKey: String?) {
        val ctx = requireContext()
        val screen = preferenceManager.createPreferenceScreen(ctx)
        preferenceScreen = screen
        on = SwitchPreferenceCompat(ctx).apply {
            key = ON_KEY
            isPersistent = false
            isIconSpaceReserved = false
            setTitle(R.string.two_finger_gestures)
            setSummary(R.string.two_finger_gestures_summary)
            setOnPreferenceChangeListener { _, value ->
                save(RustTwoFinger.with(stored.getValue(), -1, if (value as Boolean) "on" else "off"))
                true
            }
        }
        screen.addPreference(on)
        ways = WAYS.mapIndexed { way, title ->
            Preference(ctx).apply {
                key = WAY_KEYS[way]
                isIconSpaceReserved = false
                setTitle(title)
                setOnPreferenceClickListener {
                    pick(way)
                    true
                }
                screen.addPreference(this)
            }
        }
        screen.addPreference(Preference(ctx).apply {
            isIconSpaceReserved = false
            isSelectable = false
            setSummary(R.string.two_finger_screen_reader)
        })
        screen.addPreference(Preference(ctx).apply {
            key = HINT_KEY
            isIconSpaceReserved = false
            setTitle(R.string.expanded_zones_hint_again)
            setSummary(R.string.expanded_zones_hint_again_summary)
            setOnPreferenceClickListener {
                AppPrefs.getInstance().internal.expandedZonesHintSeen.setValue("")
                ctx.toast(R.string.expanded_zones_hint_again_done)
                true
            }
        })
        show()
    }

    private fun show() {
        val (isOn, shown) = RustTwoFinger.shown(stored.getValue()) ?: return
        on.isChecked = isOn
        ways.forEachIndexed { way, p ->
            p.isEnabled = isOn
            p.summary = said(requireContext(), shown[way])
        }
    }

    // the key swipes' list and groups (SwipeSlotSection), 无 a button of its own
    private fun pick(way: Int) {
        val shown = RustTwoFinger.shown(stored.getValue())?.second ?: return
        val builder = AlertDialog.Builder(requireContext())
        val list = CommandListAdapter(builder, RustTwoFinger.offered(), single = true)
        val at = KeyCommand.ofKey(shown[way])?.let(list::positionOf) ?: -1
        val dialog = builder
            .setTitle(WAYS[way])
            .setSingleChoiceItems(list, at) { d, i ->
                val command = list.commandAt(i) ?: return@setSingleChoiceItems
                save(RustTwoFinger.with(stored.getValue(), way, command.key))
                d.dismiss()
            }
            .setNeutralButton(R.string.two_finger_none) { _, _ -> save(RustTwoFinger.with(stored.getValue(), way, NONE)) }
            .setNegativeButton(android.R.string.cancel, null)
            .show()
        if (at > 0 && list.commandAt(at - 1) == null) dialog.listView.setSelection(at - 1)
    }

    private fun save(value: String) {
        stored.setValue(value)
        show()
    }

    // used before the first unlock too: copied there as the page is left
    override fun onStop() {
        AppPrefs.getInstance().syncToDeviceEncryptedStorage()
        super.onStop()
    }

    companion object : SearchablePage {
        private const val NONE = "none"
        const val ON_KEY = "two_finger_on_row"
        const val HINT_KEY = "expanded_zones_hint_row"
        private val WAY_KEYS = listOf("two_finger_up_row", "two_finger_down_row", "two_finger_left_row", "two_finger_right_row")
        private val WAYS = listOf(R.string.two_finger_up, R.string.two_finger_down, R.string.two_finger_left, R.string.two_finger_right)

        private fun said(ctx: Context, key: String) = when (val c = KeyCommand.ofKey(key)) {
            null -> ctx.getString(if (key == NONE) R.string.two_finger_none else R.string.two_finger_later)
            else -> ctx.getString(KeyShortcutLooks.of(c).label)
        }

        override fun searchEntries(context: Context) =
            (listOf(R.string.two_finger_gestures to ON_KEY) + WAYS.zip(WAY_KEYS) + (R.string.expanded_zones_hint_again to HINT_KEY)).map { (title, key) ->
                PageEntry(context.getString(title), SearchHighlight.PREF + key)
            }
    }
}
