/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings

import android.os.Looper
import android.view.View
import android.view.ViewGroup
import android.widget.CheckedTextView
import androidx.appcompat.app.AlertDialog
import androidx.recyclerview.widget.RecyclerView
import com.google.android.material.tabs.TabLayout
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.keyboard.KeyShortcutLooks
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.robolectric.Shadows.shadowOf
import org.robolectric.shadows.ShadowDialog

/** The commands' picker on top ([CommandPicker]), as a finger goes through it. */
class CommandPicks {
    val dialog = ShadowDialog.getLatestDialog() as AlertDialog
    val tabs: TabLayout = dialog.findViewById(R.id.command_tabs)!!

    init {
        idle()
    }

    private fun idle() = shadowOf(Looper.getMainLooper()).idle()

    fun tabNames() = (0 until tabs.tabCount).map { tabs.getTabAt(it)!!.text.toString() }

    fun openTab() = tabNames()[tabs.selectedTabPosition]

    fun open(tab: String) {
        tabs.getTabAt(tabNames().indexOf(tab))!!.view.performClick()
        idle()
    }

    /** The rows in sight of the open tab, 无 over them apart ([none]). */
    fun rows(): List<CheckedTextView> = KeyboardHarness.all(dialog.findViewById(R.id.command_pages)!!).filterIsInstance<CheckedTextView>()
        .filter { it.isShown && it.getGlobalVisibleRect(android.graphics.Rect()) }.toList()

    private fun list(): RecyclerView = KeyboardHarness.all((dialog.findViewById<View>(R.id.command_pages) as ViewGroup).getChildAt(0))
        .filterIsInstance<RecyclerView>().last { it.isShown && it.getGlobalVisibleRect(android.graphics.Rect()) }

    private fun rowAt(position: Int): CheckedTextView {
        list().scrollToPosition(position)
        idle()
        return list().findViewHolderForAdapterPosition(position)!!.itemView as CheckedTextView
    }

    /** Every row of the open tab, scrolled through. */
    fun names() = (0 until list().adapter!!.itemCount).map { rowAt(it).text.toString() }.also { rowAt(0) }

    fun marked() = rows().filter { it.isChecked }.map { it.text.toString() }

    fun none(label: Int = R.string.two_finger_none): CheckedTextView? = KeyboardHarness.all(dialog.window!!.decorView)
        .filterIsInstance<CheckedTextView>().firstOrNull { it.isShown && it.text.toString() == dialog.context.getString(label) }

    fun pick(command: KeyCommand) {
        open(dialog.context.getString(KeyShortcutLooks.groupName(command.group)))
        val name = dialog.context.getString(KeyShortcutLooks.of(command).label)
        rowAt(names().indexOf(name)).performClick()
        idle()
    }
}
