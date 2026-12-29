/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings

import android.annotation.SuppressLint
import android.content.Context
import android.content.res.ColorStateList
import android.graphics.Color
import android.text.StaticLayout
import android.text.TextUtils
import android.view.View
import android.view.accessibility.AccessibilityEvent
import android.widget.CheckBox
import android.widget.EditText
import android.widget.TextView
import androidx.annotation.StringRes
import androidx.appcompat.widget.AppCompatTextView
import androidx.core.view.ViewCompat
import androidx.core.view.isVisible
import com.google.android.flexbox.FlexWrap
import com.google.android.flexbox.FlexboxLayout
import com.google.android.material.button.MaterialButton
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.core.HostConfigDir
import org.fcitx.fcitx5.android.core.KotlinHost
import org.fcitx.fcitx5.android.data.punctuation.PunctuationMaps
import org.fcitx.fcitx5.android.engine.rs.RustListEditor
import org.fcitx.fcitx5.android.host.ConfigHome
import org.fcitx.fcitx5.android.input.LiveVariables
import org.fcitx.fcitx5.android.input.keys.ItemMark
import org.fcitx.fcitx5.android.utils.styledColor
import splitties.dimensions.dp
import splitties.views.dsl.core.add
import splitties.views.dsl.core.wrapContent
import java.io.IOException
import java.util.Calendar
import com.google.android.material.R as MaterialR

/**
 * The long press editor's item marks (使用变量, 不转中文标点): toggles on the button row, the line over it, and the
 * check boxes by [field]. [convertible]: the marks a Chinese punctuation table converts; [changed] redraws the editor;
 * [offered]: the marks shown (a scroll list's 不转中文标点 at most).
 */
class PopupItemMarks(
    private val ctx: Context,
    private val editor: RustListEditor,
    private val field: EditText,
    private val convertible: Set<String>,
    private val offered: List<ItemMark> = ItemMark.entries,
    private val menu: Boolean = true,
    private val changed: () -> Unit,
) {
    /**
     * Always as many lines so nothing under it moves: a hint with nothing selected, what a variable item types now, else
     * how the selected is dragged; in a scroll list one line, blank for the last.
     */
    val line: TextView get() = steady

    private val steady: SteadyLine = SteadyLine(ctx, if (menu) listOf(ctx.getString(R.string.long_press_card_line), selected("国".repeat(SHOWN) + "…"), ctx.getString(R.string.long_press_rows_apart)) else emptyList()).apply {
        textSize = 12f
        setTextColor(ctx.styledColor(MaterialR.attr.colorOnSurfaceVariant))
        ViewCompat.setAccessibilityLiveRegion(this, ViewCompat.ACCESSIBILITY_LIVE_REGION_POLITE)
        tick = { selectedTemplate()?.let { text = TextVariableHelp.typedNow(ctx, it, Calendar.getInstance()) } }
    }

    private fun selected(item: String) = ctx.getString(R.string.long_press_selected, item)

    /** A drag sprang back: said till the next change. */
    fun refused() {
        line.setText(R.string.long_press_rows_apart)
    }

    private val toggles = MARKS.filter { it.first in offered }.map { (mark, title) ->
        val button = textButton(ctx, title).apply {
            isCheckable = true
            // a text button has no border: a toggle on is filled, so on and off tell apart
            backgroundTintList = ColorStateList(
                arrayOf(intArrayOf(android.R.attr.state_checked), intArrayOf()),
                intArrayOf(ctx.styledColor(MaterialR.attr.colorSecondaryContainer), Color.TRANSPARENT),
            )
            setOnClickListener {
                editor.toggle(mark)
                changed()
            }
        }
        Triple(button, mark, title)
    }

    private val help = TextVariableHelp(ctx, field, RustListEditor::template)
    private val asIsHint = small().apply {
        setText(R.string.text_as_is_hint)
        isVisible = false
    }
    private val addVariables = CheckBox(ctx).apply {
        setText(R.string.text_variables_use)
        isVisible = ItemMark.Variables in offered
    }
    private val addAsIs = CheckBox(ctx).apply {
        setText(R.string.text_as_is)
        isVisible = ItemMark.AsIs in offered
    }
    private val addPress = CheckBox(ctx).apply {
        setText(R.string.text_press)
        isVisible = ItemMark.Press in offered
    }
    private val boxes = listOf(addVariables to ItemMark.Variables, addAsIs to ItemMark.AsIs, addPress to ItemMark.Press)
    private val pressHint = small().apply {
        setText(R.string.text_press_hint)
        isVisible = false
    }

    init {
        addVariables.setOnCheckedChangeListener { _, on ->
            if (on) only(addVariables)
            help.on = on
            field.hint = ctx.getString(if (on) R.string.text_variables_item_hint else addHint(ctx))
        }
        addAsIs.setOnCheckedChangeListener { _, on ->
            if (on) only(addAsIs)
            asIsHint.isVisible = on
        }
        addPress.setOnCheckedChangeListener { _, on ->
            if (on) only(addPress)
            pressHint.isVisible = on
        }
    }

    /** As the check boxes by the field are. */
    val adding: ItemMark?
        get() = boxes.firstOrNull { it.first.isChecked }?.second

    private fun only(box: CheckBox) = boxes.forEach { (other, _) -> if (other !== box) other.isChecked = false }

    fun addTo(actions: FlexboxLayout) = toggles.forEach { (button, _, _) ->
        with(actions) { add(button, FlexboxLayout.LayoutParams(wrapContent, wrapContent)) }
    }

    /** Null for none. */
    fun tag(item: String): String? = editor.marks[item]?.let { ctx.getString(tagOf(it)) }

    fun render() {
        toggles.forEach { (button, mark, title) ->
            val on = editor.selectedMark == mark
            button.isChecked = on
            button.isEnabled = editor.canMark(mark, convertible)
            button.contentDescription = ctx.getString(title)
            ViewCompat.setStateDescription(button, ctx.getString(if (on) R.string.text_mark_on else R.string.text_mark_off))
        }
        val template = selectedTemplate()
        val at = Calendar.getInstance()
        line.text = when {
            template != null -> TextVariableHelp.typedNow(ctx, template, at)
            editor.selected !in editor.items.indices -> noneSelected()
            // selected as it opens: what it is says more than how it is dragged
            menu && editor.items[editor.selected] == editor.under -> noneSelected()
            menu -> selected(shortened(editor.items[editor.selected]))
            else -> ""
        }
        steady.shown.show(listOfNotNull(template), at)
    }

    private fun selectedTemplate() = editor.items.getOrNull(editor.selected)?.takeIf { editor.selectedMark == ItemMark.Variables }

    // with no first the one letting go types is not one the user set
    private fun noneSelected(): String {
        val opens = editor.under.takeIf { editor.first == null }
        return when {
            !menu -> ctx.getString(R.string.scroll_list_line)
            // the editor says over it that nothing pops up
            editor.items.isEmpty() -> ""
            opens != null -> ctx.getString(R.string.long_press_no_first, shortened(opens))
            else -> ctx.getString(R.string.long_press_card_line)
        }
    }

    /** Each with its top margin in dp: check boxes, the as-is hint, the variables' help. */
    fun underField(): List<Pair<View, Int>> {
        val row = FlexboxLayout(ctx).apply {
            flexWrap = FlexWrap.WRAP
            add(addVariables, FlexboxLayout.LayoutParams(wrapContent, wrapContent).apply { marginEnd = ctx.dp(16) })
            add(addAsIs, FlexboxLayout.LayoutParams(wrapContent, wrapContent).apply { marginEnd = ctx.dp(16) })
            add(addPress, FlexboxLayout.LayoutParams(wrapContent, wrapContent))
        }
        return listOf(row to 0, asIsHint to 0, pressHint to 0, help.view to 0)
    }

    private fun shortened(item: String) = if (item.codePointCount(0, item.length) <= SHOWN) item else item.substring(0, item.offsetByCodePoints(0, SHOWN)) + "…"

    private fun small() = TextView(ctx).apply {
        textSize = 12f
        setTextColor(ctx.styledColor(MaterialR.attr.colorOnSurfaceVariant))
    }

    companion object {
        /** Compact: no border, 40 dp high, disabled only fades the text. */
        fun textButton(ctx: Context, @StringRes title: Int) = MaterialButton(ctx, null, androidx.appcompat.R.attr.borderlessButtonStyle).apply {
            setText(title)
            insetTop = 0
            insetBottom = 0
            minHeight = ctx.dp(TEXT_BUTTON_DP)
            minimumHeight = ctx.dp(TEXT_BUTTON_DP)
            // as wide as its words: four actions on one phone line, not Material's 88 dp each
            minWidth = 0
            minimumWidth = 0
            setPaddingRelative(ctx.dp(TEXT_BUTTON_PAD_DP), paddingTop, ctx.dp(TEXT_BUTTON_PAD_DP), paddingBottom)
        }

        /** What a field has room for: its longer words are cut at large text. */
        @StringRes
        fun addHint(ctx: Context) = if (cramped(ctx)) R.string.long_press_add_hint_short else R.string.long_press_add_hint

        /** Large text or a narrow screen. */
        fun cramped(ctx: Context) = ctx.resources.configuration.run { fontScale > LARGE_TEXT || screenWidthDp < NARROW_DP }

        private const val LARGE_TEXT = 1.2f
        private const val NARROW_DP = 360
        private const val SHOWN = 6
        private const val TEXT_BUTTON_DP = 40
        private const val TEXT_BUTTON_PAD_DP = 12

        private val MARKS = listOf(ItemMark.Variables to R.string.text_variables_use, ItemMark.AsIs to R.string.text_as_is, ItemMark.Press to R.string.text_press)

        @StringRes
        private fun tagOf(mark: ItemMark): Int = when (mark) {
            ItemMark.Variables -> R.string.text_mark_variables
            ItemMark.AsIs -> R.string.text_mark_as_is
            ItemMark.Press -> R.string.text_press
        }

        /** The built-in table's and the user's: the items 不转中文标点 is for. */
        fun convertible(ctx: Context): Set<String> {
            val app = ctx.applicationContext
            val maps = PunctuationMaps(HostConfigDir.inUse(ConfigHome.DATA).dir) { lang ->
                try {
                    app.assets.open("pkgdata/punctuation/punc.mb.$lang")
                } catch (_: IOException) {
                    null
                }
            }
            // the one language with a punctuation table
            val lang = KotlinHost.ZH_CN
            return (maps.builtIn(lang) + maps.load(lang)).mapTo(HashSet()) { it.key }
        }
    }
}

/** As tall as the longest of [rooms] would be whatever it says, one line with none; more than fits ends in an ellipsis. */
@SuppressLint("ViewConstructor")
private class SteadyLine(ctx: Context, private val rooms: List<String>) : AppCompatTextView(ctx) {
    /** The clock moved on: what it shows of variables is another. */
    var tick: () -> Unit = {}

    private val live = LiveVariables()
    val shown = live.source { tick() }

    init {
        ellipsize = TextUtils.TruncateAt.END
    }

    override fun onWindowVisibilityChanged(visibility: Int) {
        super.onWindowVisibilityChanged(visibility)
        live.seen(visibility == VISIBLE)
    }

    // a live region, which would say every second
    override fun sendAccessibilityEventUnchecked(event: AccessibilityEvent) {
        if (!live.quiet) super.sendAccessibilityEventUnchecked(event)
    }

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        val width = (MeasureSpec.getSize(widthMeasureSpec) - paddingLeft - paddingRight).coerceAtLeast(1)
        val laid = rooms.ifEmpty { listOf(" ") }.map {
            StaticLayout.Builder.obtain(it, 0, it.length, paint, width).setUseLineSpacingFromFallbacks(isFallbackLineSpacing).build()
        }
        val lines = laid.maxOf { it.lineCount }
        if (maxLines != lines) maxLines = lines
        super.onMeasure(widthMeasureSpec, heightMeasureSpec)
        // not lines by lineHeight: a fallback font's (Chinese) are taller
        setMeasuredDimension(measuredWidth, laid.maxOf { it.height } + paddingTop + paddingBottom)
    }
}
