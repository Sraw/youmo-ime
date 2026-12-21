/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.clipboard

import android.annotation.SuppressLint
import android.content.Context
import android.content.res.ColorStateList
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.RippleDrawable
import android.text.SpannableString
import android.text.Spanned
import android.text.TextUtils
import android.text.style.StyleSpan
import android.text.style.UnderlineSpan
import android.view.Gravity
import android.view.View
import android.widget.HorizontalScrollView
import android.widget.LinearLayout
import android.widget.TextView
import androidx.core.content.ContextCompat
import androidx.core.view.ViewCompat
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.clipboard.db.ClipboardEntry
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.engine.rs.RustClipboardSearch
import org.fcitx.fcitx5.android.input.picker.EmojiSearchUi
import org.fcitx.fcitx5.android.scene.engine.PanelLooks
import org.fcitx.fcitx5.android.utils.alpha
import splitties.dimensions.dp

/** Over the clipboard's lists while the user searches, as the emoji's search: the letters typed, what they find, the letter keys. */
@SuppressLint("ViewConstructor")
class ClipboardSearchUi(
    context: Context,
    private val theme: Theme,
    private val look: PanelLooks.Clipboard,
    private val radius: Float,
) : LinearLayout(context) {

    /** [favorite]: the one of its text, found on 最近 or not; [first]: the first of them. */
    class Hit(val entry: ClipboardEntry, val match: IntRange, val favorite: ClipboardEntry?, val first: Boolean)

    private val query = TextView(context).apply {
        textSize = 16f
        typeface = Typeface.DEFAULT_BOLD
        gravity = Gravity.CENTER_VERTICAL
        maxLines = 1
        maxWidth = dp(QUERY_MAX_WIDTH)
        ellipsize = TextUtils.TruncateAt.START
        setPadding(dp(12), 0, dp(8), 0)
        // the count said as it changes, the keys under the finger
        ViewCompat.setAccessibilityLiveRegion(this, ViewCompat.ACCESSIBILITY_LIVE_REGION_POLITE)
    }

    private val row = LinearLayout(context).apply {
        orientation = HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
    }

    private val results = HorizontalScrollView(context).apply {
        isHorizontalScrollBarEnabled = false
        addView(row, LayoutParams(LayoutParams.WRAP_CONTENT, LayoutParams.MATCH_PARENT))
    }

    private val bar = LinearLayout(context).apply {
        orientation = HORIZONTAL
        setBackgroundColor(theme.barColor)
        addView(query, LayoutParams(LayoutParams.WRAP_CONTENT, LayoutParams.MATCH_PARENT))
        addView(results, LayoutParams(0, LayoutParams.MATCH_PARENT, 1f))
    }

    val keyboard = EmojiSearchUi.Keyboard(context, theme)

    var onPick: ((ClipboardEntry) -> Unit)? = null

    /** A result put on a view: its long press and a screen reader's actions put on, their ids given. */
    var onMade: ((View, Hit) -> List<Int>)? = null

    private class Chip(val view: TextView) {
        var entry: ClipboardEntry? = null

        // the last result's, taken off before the next one's go on
        var a11yActions = emptyList<Int>()
    }

    // by place, kept as the results change: a screen reader's focus stays on one, and not all are made anew at each letter
    private val chips = mutableListOf<Chip>()

    // the query's description says it
    private val none = TextView(context).apply {
        setText(R.string.clipboard_search_none)
        textSize = 14f
        setTextColor(theme.altKeyTextColor)
        importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
        visibility = View.GONE
        row.addView(this, LayoutParams(LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT))
    }

    private var shown = ""

    private var lines = 1

    init {
        orientation = VERTICAL
        setBackgroundColor(theme.keyboardColor)
        // its keys below are not pressed through the gaps
        isClickable = true
        addView(bar, LayoutParams(LayoutParams.MATCH_PARENT, 0, 1f))
        addView(keyboard, LayoutParams(LayoutParams.MATCH_PARENT, 0, ROWS.toFloat()))
        // a short landscape row holds one line of a result
        bar.addOnLayoutChangeListener { _, _, top, _, bottom, _, _, _, _ ->
            val fit = if (bottom - top >= dp(TWO_LINES_HEIGHT)) 2 else 1
            if (fit != lines) {
                lines = fit
                for (i in 0 until row.childCount) (row.getChildAt(i) as? TextView)?.maxLines = fit
            }
        }
        show("", emptyList())
    }

    fun show(typed: String, hits: List<Hit>) {
        val letters = RustClipboardSearch.letters(typed)
        query.text = letters.ifEmpty { context.getString(R.string.clipboard_search_hint) }
        query.setTextColor(
            when {
                letters.isEmpty() -> theme.altKeyTextColor
                hits.isEmpty() -> theme.keyTextColor.alpha(NOTHING)
                else -> theme.keyTextColor
            }
        )
        // the search stops at its limit: more may be there
        val found = if (hits.size >= RustClipboardSearch.LIMIT) R.string.clipboard_search_found_more else R.string.clipboard_search_found
        query.contentDescription = if (letters.isEmpty()) null else context.getString(found, letters, hits.size)
        none.visibility = if (letters.isNotEmpty() && hits.isEmpty()) View.VISIBLE else View.GONE
        while (chips.size > hits.size) row.removeView(chips.removeAt(chips.lastIndex).view)
        while (chips.size < hits.size) {
            val chip = Chip(chipView())
            chips += chip
            row.addView(chip.view, LayoutParams(LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT).apply {
                setMargins(dp(MARGIN), 0, dp(MARGIN), 0)
            })
        }
        hits.forEachIndexed { i, hit -> put(hit, chips[i]) }
        // the same letters after one of a result's actions: the row stays where it was, as far as it still goes
        if (typed != shown) results.scrollTo(0, 0)
        shown = typed
    }

    private fun chipView() = TextView(context).apply {
        textSize = 14f
        maxLines = lines
        maxWidth = dp(CHIP_MAX_WIDTH)
        ellipsize = TextUtils.TruncateAt.END
        setTextColor(look.color.value)
        setPadding(dp(8), dp(4), dp(8), dp(4))
        gravity = Gravity.CENTER_VERTICAL
        background = GradientDrawable().apply {
            cornerRadius = radius
            setColor(look.fill.value)
        }
        foreground = RippleDrawable(
            ColorStateList.valueOf(theme.keyPressHighlightColor), null,
            GradientDrawable().apply {
                cornerRadius = radius
                setColor(Color.WHITE)
            }
        )
        compoundDrawablePadding = dp(2)
    }

    private fun star() = ContextCompat.getDrawable(context, R.drawable.ic_baseline_star_24)?.mutate()?.also {
        it.setTint(look.color.value)
        it.setBounds(0, 0, dp(STAR), dp(STAR))
    }

    private fun put(hit: Hit, chip: Chip) = chip.view.run {
        // a finger down on it meant the one before: its lift and its long press do nothing
        if (chip.entry != hit.entry) {
            cancelPendingInputEvents()
            isPressed = false
        }
        chip.entry = hit.entry
        val (shown, at) = RustClipboardSearch.excerpt(hit.entry.text, hit.match)
        text = SpannableString(shown).apply {
            setSpan(StyleSpan(Typeface.BOLD), at.first, at.last + 1, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
            setSpan(UnderlineSpan(), at.first, at.last + 1, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
        }
        val favorite = hit.favorite != null
        setCompoundDrawablesRelative(if (favorite) star() else null, null, null, null)
        contentDescription = if (favorite) context.getString(R.string.clipboard_search_favorite, shown) else null
        setOnClickListener { onPick?.invoke(hit.entry) }
        chip.a11yActions.forEach { ViewCompat.removeAccessibilityAction(this, it) }
        chip.a11yActions = onMade?.invoke(this, hit).orEmpty()
    }

    private companion object {
        const val ROWS = 3
        const val NOTHING = 0.5f
        const val QUERY_MAX_WIDTH = 140
        const val CHIP_MAX_WIDTH = 200
        const val TWO_LINES_HEIGHT = 48
        const val MARGIN = 3
        const val STAR = 14
    }
}
