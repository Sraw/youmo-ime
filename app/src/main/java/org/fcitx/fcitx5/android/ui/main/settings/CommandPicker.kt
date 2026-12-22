/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings

import android.content.Context
import android.text.TextUtils
import android.util.AttributeSet
import android.view.Gravity
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import android.widget.Button
import android.widget.CheckedTextView
import android.widget.LinearLayout
import android.widget.RadioButton
import androidx.annotation.DrawableRes
import androidx.annotation.StringRes
import androidx.appcompat.app.AlertDialog
import androidx.core.content.ContextCompat
import androidx.core.view.AccessibilityDelegateCompat
import androidx.core.view.ViewCompat
import androidx.core.view.accessibility.AccessibilityNodeInfoCompat
import androidx.core.view.updateLayoutParams
import androidx.recyclerview.widget.LinearLayoutManager
import androidx.recyclerview.widget.RecyclerView
import androidx.viewpager2.widget.ViewPager2
import com.google.android.material.R as MaterialR
import com.google.android.material.tabs.TabLayout
import com.google.android.material.tabs.TabLayoutMediator
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.input.keyboard.KeyShortcutLooks
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.utils.styledColor
import splitties.dimensions.dp
import kotlin.math.max
import kotlin.math.min

/**
 * The commands' picker: a tab a group ([groups], [RustCommandGroups][org.fcitx.fcitx5.android.engine.rs.RustCommandGroups]'s),
 * opened on [chosen]'s. [choice]: one of them is the one set, so rows are marked; else each is only added.
 */
class CommandPicker(
    private val groups: List<Pair<KeyCommand.Group, List<KeyCommand>>>,
    private val chosen: KeyCommand?,
    private val choice: Boolean,
    private val none: None? = null,
    private val pick: (KeyCommand) -> Unit,
) {
    /** 无 ([label]), over the tabs whichever is open; by 取消 where the window is too short for one row more. */
    class None(@StringRes val label: Int, val chosen: Boolean, val pick: () -> Unit)

    private lateinit var dialog: AlertDialog

    /** [show]: the caller's own way to show a dialog, where it keeps track of them. */
    fun show(builder: AlertDialog.Builder, show: (AlertDialog.Builder) -> AlertDialog = AlertDialog.Builder::show): AlertDialog {
        val ctx = builder.context
        val short = ctx.resources.configuration.screenHeightDp < SHORT_DP
        builder.setView(content(ctx, noneRow = !short)).setNegativeButton(android.R.string.cancel, null)
        if (short) none?.let { n -> builder.setNeutralButton((if (n.chosen) "✓ " else "") + ctx.getString(n.label)) { _, _ -> n.pick() } }
        dialog = show(builder)
        return dialog
    }

    private fun content(ctx: Context, noneRow: Boolean): View {
        val root = LayoutInflater.from(ctx).inflate(R.layout.command_picker, null) as LinearLayout
        none?.takeIf { noneRow }?.let { n ->
            val row = row(ctx).apply { fill(ctx.getString(n.label), null, n.chosen) { n.pick() } }
            root.addView(row, 0, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))
        }
        val open = groups.indexOfFirst { chosen in it.second }
        val pages = root.findViewById<ViewPager2>(R.id.command_pages).apply {
            adapter = Pages()
            // the longest group's height on every tab, so nothing jumps
            updateLayoutParams { height = groups.maxOf { it.second.size } * rowHeight(ctx) }
            if (open > 0) setCurrentItem(open, false)
        }
        TabLayoutMediator(root.findViewById<TabLayout>(R.id.command_tabs), pages) { tab, i ->
            val name = ctx.getString(KeyShortcutLooks.groupName(groups[i].first))
            tab.text = name
            if (i == open) {
                tab.orCreateBadge.apply {
                    horizontalOffset = -ctx.dp(1)
                    verticalOffset = -ctx.dp(1)
                    backgroundColor = ctx.styledColor(androidx.appcompat.R.attr.colorPrimary)
                    // said in the tab's own name's place
                    setContentDescriptionNumberless(ctx.getString(R.string.shortcut_group_has_chosen, name))
                }
            }
        }.attach()
        return root
    }

    private fun rowHeight(ctx: Context) = row(ctx).run {
        text = "字"
        measure(View.MeasureSpec.UNSPECIFIED, View.MeasureSpec.UNSPECIFIED)
        max(measuredHeight, minHeight)
    }

    private fun row(ctx: Context) = CheckedTextView(ctx).apply {
        layoutParams = RecyclerView.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT)
        minHeight = dp(ROW_DP)
        textSize = 16f
        gravity = Gravity.CENTER_VERTICAL or Gravity.START
        maxLines = 2
        ellipsize = TextUtils.TruncateAt.END
        setPaddingRelative(dp(24), dp(8), dp(24), dp(8))
        compoundDrawablePadding = dp(16)
        background = ContextCompat.getDrawable(ctx, android.util.TypedValue().run {
            ctx.theme.resolveAttribute(android.R.attr.selectableItemBackground, this, true)
            resourceId
        })
        ViewCompat.setAccessibilityDelegate(this, RowSaid(choice))
    }

    private fun CheckedTextView.fill(name: String, @DrawableRes icon: Int?, on: Boolean, act: () -> Unit) {
        text = name
        val color = context.styledColor(if (on) androidx.appcompat.R.attr.colorPrimary else MaterialR.attr.colorOnSurface)
        setTextColor(color)
        fun tinted(@DrawableRes id: Int) = ContextCompat.getDrawable(context, id)?.mutate()?.apply {
            setTint(color)
            setBounds(0, 0, dp(24), dp(24))
        }
        setCompoundDrawablesRelative(icon?.let(::tinted), null, null, null)
        isChecked = on
        checkMarkDrawable = if (on) tinted(R.drawable.ic_baseline_check_24) else null
        // the check mark's own height was put in its place
        minHeight = dp(ROW_DP)
        setOnClickListener {
            act()
            dialog.dismiss()
        }
    }

    private inner class Pages : RecyclerView.Adapter<Holder>() {
        override fun getItemCount() = groups.size

        override fun onCreateViewHolder(parent: ViewGroup, viewType: Int): Holder {
            val list = LayoutInflater.from(parent.context).inflate(R.layout.command_picker_page, parent, false) as RecyclerView
            list.layoutManager = LinearLayoutManager(parent.context)
            return Holder(list)
        }

        override fun onBindViewHolder(holder: Holder, position: Int) {
            val commands = groups[position].second
            (holder.itemView as RecyclerView).apply {
                adapter = Commands(commands)
                scrollToPosition(max(commands.indexOf(chosen), 0))
            }
        }
    }

    private inner class Commands(private val commands: List<KeyCommand>) : RecyclerView.Adapter<Holder>() {
        override fun getItemCount() = commands.size

        override fun onCreateViewHolder(parent: ViewGroup, viewType: Int) = Holder(row(parent.context))

        override fun onBindViewHolder(holder: Holder, position: Int) {
            val command = commands[position]
            val look = KeyShortcutLooks.of(command)
            (holder.itemView as CheckedTextView).apply { fill(context.getString(look.label), look.icon, command == chosen) { pick(command) } }
        }
    }

    private class Holder(view: View) : RecyclerView.ViewHolder(view)

    /**
     * The dialog measures its content at most as wide first, then as wide as it came out: a pager so measured keeps its
     * pages at their first width, the next one showing beside the open one.
     */
    class Content(ctx: Context, attrs: AttributeSet?) : LinearLayout(ctx, attrs) {
        override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
            val width = MeasureSpec.getSize(widthMeasureSpec)
            val exact = if (MeasureSpec.getMode(widthMeasureSpec) == MeasureSpec.EXACTLY) width else min(width, dp(WIDTH_DP))
            super.onMeasure(MeasureSpec.makeMeasureSpec(exact, MeasureSpec.EXACTLY), heightMeasureSpec)
        }
    }

    private companion object {
        const val ROW_DP = 48
        const val SHORT_DP = 480
        const val WIDTH_DP = 480
    }

    /** One of a choice, or with nothing to choose among a button, not one "not checked". */
    private class RowSaid(private val choice: Boolean) : AccessibilityDelegateCompat() {
        override fun onInitializeAccessibilityNodeInfo(host: View, info: AccessibilityNodeInfoCompat) {
            super.onInitializeAccessibilityNodeInfo(host, info)
            info.className = (if (choice) RadioButton::class.java else Button::class.java).name
            info.isCheckable = choice
        }
    }
}
