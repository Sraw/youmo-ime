/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings

import android.content.Context
import android.graphics.Typeface
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import android.widget.BaseAdapter
import android.widget.TextView
import androidx.appcompat.app.AlertDialog
import androidx.core.view.AccessibilityDelegateCompat
import androidx.core.view.ViewCompat
import org.fcitx.fcitx5.android.input.keyboard.KeyShortcutLooks
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.utils.styledColor
import splitties.dimensions.dp

/**
 * A commands' picker's list ([RustCommandGroups][org.fcitx.fcitx5.android.engine.rs.RustCommandGroups]'s): each group's
 * name over its commands, a name no item to pick. [single]: a dialog's single-choice rows, else its plain ones.
 */
class CommandListAdapter(builder: AlertDialog.Builder, groups: List<Pair<KeyCommand.Group, List<KeyCommand>>>, single: Boolean) : BaseAdapter() {
    private val ctx: Context = builder.context
    private val rows: List<Any> = groups.flatMap { (group, commands) -> listOf(group) + commands }

    // the rows the dialog's own list would make, as its theme names them (AlertController's)
    private val itemLayout = ctx.obtainStyledAttributes(null, androidx.appcompat.R.styleable.AlertDialog, androidx.appcompat.R.attr.alertDialogStyle, 0).run {
        val at = if (single) androidx.appcompat.R.styleable.AlertDialog_singleChoiceItemLayout else androidx.appcompat.R.styleable.AlertDialog_listItemLayout
        getResourceId(at, 0).also { recycle() }
    }

    fun commandAt(position: Int): KeyCommand? = rows.getOrNull(position) as? KeyCommand

    fun positionOf(command: KeyCommand): Int = rows.indexOf(command)

    override fun getCount() = rows.size

    override fun getItem(position: Int): String = when (val row = rows[position]) {
        is KeyCommand -> ctx.getString(KeyShortcutLooks.of(row).label)
        else -> ctx.getString(KeyShortcutLooks.groupName(row as KeyCommand.Group))
    }

    override fun getItemId(position: Int) = position.toLong()

    override fun getViewTypeCount() = 2

    override fun getItemViewType(position: Int) = if (rows[position] is KeyCommand) 0 else 1

    override fun areAllItemsEnabled() = false

    override fun isEnabled(position: Int) = rows[position] is KeyCommand

    override fun getView(position: Int, convertView: View?, parent: ViewGroup): View {
        if (rows[position] is KeyCommand) {
            val v = convertView ?: LayoutInflater.from(ctx).inflate(itemLayout, parent, false)
            (v as? TextView ?: v.findViewById(android.R.id.text1)).text = getItem(position)
            return v
        }
        return (convertView as? TextView ?: TextView(ctx).apply {
            textSize = 14f
            typeface = Typeface.DEFAULT_BOLD
            setTextColor(ctx.styledColor(androidx.appcompat.R.attr.colorPrimary))
            setPaddingRelative(dp(24), dp(16), dp(24), dp(4))
            isFocusable = false
            importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_YES
            isAccessibilityHeading = true
            // the list's own delegate would have TalkBack say "disabled" of a row no item to pick
            ViewCompat.setAccessibilityDelegate(this, AccessibilityDelegateCompat())
        }).apply { text = getItem(position) }
    }
}
