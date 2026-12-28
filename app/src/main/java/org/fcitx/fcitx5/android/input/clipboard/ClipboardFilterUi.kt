/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.clipboard

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.InsetDrawable
import android.text.TextUtils
import android.view.Gravity
import android.view.View
import android.widget.FrameLayout
import android.widget.HorizontalScrollView
import android.widget.LinearLayout
import android.widget.TextView
import androidx.core.view.AccessibilityDelegateCompat
import androidx.core.view.ViewCompat
import androidx.core.view.accessibility.AccessibilityNodeInfoCompat
import androidx.core.view.accessibility.AccessibilityNodeInfoCompat.AccessibilityActionCompat
import androidx.core.view.doOnNextLayout
import androidx.core.view.isVisible
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.engine.rs.RustClipFolders.Button
import org.fcitx.fcitx5.android.engine.rs.RustClipFolders.Chip
import org.fcitx.fcitx5.android.engine.rs.RustClipboardPages
import org.fcitx.fcitx5.android.scene.engine.PanelLooks
import splitties.dimensions.dp
import kotlin.math.max

/** What of a page is shown: 收藏's [folder], or else the entries of a [kind] ([ClipboardKind.bit]); neither: all. */
data class ClipFilter(val folder: String = "", val kind: Int = 0)

/** 「全部 号码 链接 地址」 over the cards, with 收藏's own folders and its ＋; a finger a little below it means it still. */
@SuppressLint("ViewConstructor")
class ClipboardFilterUi(
    context: Context,
    private val theme: Theme,
    private val look: PanelLooks.Clipboard,
    private val acts: Acts?,
) : FrameLayout(context) {

    interface Acts {
        fun choose(filter: ClipFilter)
        fun newFolder()
        fun folderMenu(anchor: View, name: String)
    }

    private val sizes = RustClipboardPages.filterRow(0f)

    /** What the cards leave for it; more than its usual height where the font is large. */
    val rowHeight: Int

    private val row = LinearLayout(context)

    private val scroll = HorizontalScrollView(context).apply { isHorizontalScrollBarEnabled = false }

    // at the row's end, the others scrolling beside it
    private val add = chip("＋", context.getString(R.string.clip_folder_new)) { acts?.newFolder() }

    private var chips = emptyMap<Chip, TextView>()

    private var shown = emptyList<Chip>()

    private var chosen: Chip? = null

    private var told: Pair<List<Chip>, ClipFilter>? = null

    init {
        isVisible = false
        val font = add.paint.fontMetricsInt
        rowHeight = max(context.dp(sizes.height).toInt(), font.bottom - font.top + context.dp(2 * (INSET_DP + 2)))
        val height = rowHeight + context.dp(sizes.reach).toInt()
        row.setPadding(context.dp(SIDE_DP), 0, context.dp(SIDE_DP), 0)
        scroll.addView(row, LayoutParams(LayoutParams.WRAP_CONTENT, height))
        addView(scroll, LayoutParams(LayoutParams.WRAP_CONTENT, height))
        addView(add, LayoutParams(LayoutParams.WRAP_CONTENT, height, Gravity.END).apply { marginEnd = context.dp(SIDE_DP) })
        draw(add, chosen = false)
    }

    // only as wide as its buttons: beside them a finger is the cards'
    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        val beside = if (!add.isVisible) 0 else {
            val any = MeasureSpec.makeMeasureSpec(0, MeasureSpec.UNSPECIFIED)
            add.measure(any, any)
            add.measuredWidth + dp(SIDE_DP)
        }
        (scroll.layoutParams as LayoutParams).run {
            marginEnd = beside
            // else this pass still measures with the last one's
            resolveLayoutDirection(layoutDirection)
        }
        super.onMeasure(widthMeasureSpec, heightMeasureSpec)
    }

    private fun chip(label: String, description: String, longPress: String? = null, onClick: () -> Unit) = TextView(context).apply {
        text = label
        textSize = TEXT_SP
        isSingleLine = true
        ellipsize = TextUtils.TruncateAt.END
        gravity = Gravity.CENTER
        minWidth = dp(LEAST_WIDTH_DP)
        maxWidth = dp(MOST_WIDTH_DP)
        contentDescription = description
        ViewCompat.setAccessibilityDelegate(this, object : AccessibilityDelegateCompat() {
            override fun onInitializeAccessibilityNodeInfo(host: View, info: AccessibilityNodeInfoCompat) {
                super.onInitializeAccessibilityNodeInfo(host, info)
                info.className = android.widget.Button::class.java.name
                longPress?.let { info.addAction(AccessibilityActionCompat(AccessibilityNodeInfoCompat.ACTION_LONG_CLICK, it)) }
            }
        })
        setOnClickListener { onClick() }
    }

    private fun made(chip: Chip): TextView {
        val folder = chip.what == Button.Folder
        val name = when (chip.what) {
            Button.Folder -> chip.folder
            Button.Kind -> context.getString(LABELS.getValue(chip.kind))
            else -> context.getString(R.string.clipboard_kind_all)
        }
        val long = if (folder) context.getString(R.string.clip_folder_actions) else null
        val view = chip(name, context.getString(R.string.clipboard_kind_description, name), long) { acts?.choose(ClipFilter(chip.folder, chip.kind)) }
        if (folder) view.setOnLongClickListener {
            acts?.folderMenu(it, name)
            true
        }
        draw(view, chosen = false)
        return view
    }

    /** [now]: the buttons there are; with none there is no row. */
    fun show(now: List<Chip>, filter: ClipFilter) {
        if (told == now to filter) return
        told = now to filter
        isVisible = now.isNotEmpty()
        val scrolled = now.filter { it.what != Button.New }
        add.isVisible = scrolled.size < now.size
        (chips.keys - scrolled.toSet()).forEach { row.removeView(chips[it]) }
        chips = scrolled.associateWith { chips[it] ?: made(it) }
        // one in its place stays there: a screen reader's focus and a finger down are on it
        chips.values.forEachIndexed { i, view ->
            if (row.getChildAt(i) !== view) {
                row.removeView(view)
                row.addView(view, i, LinearLayout.LayoutParams(LayoutParams.WRAP_CONTENT, LayoutParams.MATCH_PARENT))
            }
        }
        val on = scrolled.firstOrNull { it.folder == filter.folder && it.kind == filter.kind }
        for ((chip, view) in chips) if (view.isSelected != (chip == on)) draw(view, chip == on)
        // not as the user scrolls the row about while the page is read again
        val moved = on != chosen || scrolled.indexOf(on) != shown.indexOf(on)
        shown = scrolled
        chosen = on
        if (moved && on != null) chips[on]?.let(::reveal)
    }

    private fun reveal(chip: View) {
        if (scroll.isLayoutRequested) scroll.doOnNextLayout { scrollTo(chip) } else scrollTo(chip)
    }

    private fun scrollTo(chip: View) {
        if (chip.parent !== row) return
        val side = dp(SIDE_DP)
        scroll.scrollTo(scroll.scrollX.coerceAtLeast(chip.right + side - scroll.width).coerceAtMost(chip.left - side), 0)
    }

    private fun draw(chip: TextView, chosen: Boolean) {
        chip.isSelected = chosen
        chip.setTextColor(if (chosen) theme.genericActiveForegroundColor else look.color.value)
        val fill = GradientDrawable().apply {
            setColor(if (chosen) theme.genericActiveBackgroundColor else look.fill.value)
            cornerRadius = rowHeight / 2f
        }
        val inset = dp(INSET_DP)
        chip.background = InsetDrawable(fill, inset, inset, inset, inset + dp(sizes.reach).toInt())
        // the background's insets are its padding too: the word stays amid what is drawn
        chip.setPadding(dp(TEXT_SIDE_DP), 0, dp(TEXT_SIDE_DP), dp(sizes.reach).toInt())
    }

    private companion object {
        val LABELS = mapOf(
            ClipboardKind.Number.bit to R.string.clipboard_kind_number,
            ClipboardKind.Link.bit to R.string.clipboard_kind_link,
            ClipboardKind.Address.bit to R.string.clipboard_kind_address,
        )
        const val TEXT_SP = 14f
        const val LEAST_WIDTH_DP = 52
        const val MOST_WIDTH_DP = 120
        const val TEXT_SIDE_DP = 16
        const val SIDE_DP = 2
        const val INSET_DP = 4
    }
}
