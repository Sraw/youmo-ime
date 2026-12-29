/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings

import android.content.ClipData
import android.content.Context
import android.os.Build
import android.view.DragEvent
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.view.Window
import android.view.WindowManager
import android.view.inputmethod.InputMethodManager
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.TextView
import androidx.annotation.StringRes
import androidx.core.content.ContextCompat
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.isVisible
import androidx.core.view.updatePadding
import com.google.android.flexbox.FlexWrap
import com.google.android.flexbox.FlexboxLayout
import com.google.android.material.R as MaterialR
import com.google.android.material.button.MaterialButton
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.engine.rs.RustListEditor
import org.fcitx.fcitx5.android.input.keys.ItemMark
import org.fcitx.fcitx5.android.input.keys.KeyLists
import org.fcitx.fcitx5.android.input.popup.PopupOverrides
import org.fcitx.fcitx5.android.ui.main.settings.cards.AccordionLayout
import org.fcitx.fcitx5.android.ui.main.settings.cards.FoldCard
import org.fcitx.fcitx5.android.utils.styledColor
import splitties.dimensions.dp
import splitties.views.dsl.core.add
import splitties.views.dsl.core.horizontalLayout
import splitties.views.dsl.core.lParams
import splitties.views.dsl.core.wrapContent

/** A key code within longer text is text, kept. */
internal fun keyCodeIn(text: String): String? = PopupOverrides.tokens(text).firstOrNull(PopupOverrides::rejects)

/** The first item longer than one may be; with 使用变量 the whole field is one, shown cut to its own most. */
internal fun tooLongIn(text: String, mark: ItemMark?): String? =
    if (mark == ItemMark.Variables) null else PopupOverrides.tokens(text).firstOrNull { KeyLists.clip(it) != it }

/** Private-use code points (双拼's 18 keys) are shown as U+F8C1: most fonts draw them blank. */
internal fun shownCode(code: String): String = code.codePointAt(0).let {
    if (Character.getType(it) == Character.PRIVATE_USE.toInt()) "U+%04X".format(it) else code
}

internal fun text(ctx: Context, s: String, body: Boolean) = TextView(ctx).apply {
    text = s
    textSize = if (body) 14f else 12f
    setTextColor(ctx.styledColor(MaterialR.attr.colorOnSurfaceVariant))
}

private fun otherParams(ctx: Context) = FlexboxLayout.LayoutParams(ctx.dp(PopupOverridesFragment.OtherKeyWidth), ctx.dp(KeyCaps.HEIGHT_DP)).apply {
    setMargins(0, 0, ctx.dp(6), ctx.dp(6))
}

private class Action(@StringRes val text: Int, val enabled: () -> Boolean, val run: () -> Unit)

/**
 * A tap only selects; buttons act on it (a moving tap or a × beside it surprised). Buttons always there, so nothing moves.
 * [menu]: a long press's items as they pop up (the item's mark in words, a drag refused, a change); a [scroll] list's, and a
 * long press's with no key to draw it over, in their own order.
 */
@Suppress("LongParameterList")
internal fun chars(
    ctx: Context,
    editor: RustListEditor,
    field: EditText,
    @StringRes emptyText: Int,
    punctuationKeys: Set<String>,
    onChange: () -> Unit,
    adder: (() -> Boolean) -> Unit,
    scroll: ScrollEditing? = null,
    presses: Boolean = false,
    menu: ((tag: (String) -> String?, refused: () -> Unit, changed: () -> Unit) -> MenuStage)? = null,
): List<Pair<View, Int>> {
    val keys = FlexboxLayout(ctx).apply { flexWrap = FlexWrap.WRAP }
    val empty = text(ctx, ctx.getString(emptyText), body = true)
    val actions = FlexboxLayout(ctx).apply { flexWrap = FlexWrap.WRAP }
    lateinit var render: () -> Unit
    // one read from elsewhere can still be taken off
    val offered = scroll?.offered ?: ItemMark.entries.filter { it != ItemMark.Press || presses || ItemMark.Press in editor.marks.values }
    lateinit var marks: PopupItemMarks
    val stage = menu?.invoke({ marks.tag(it) }, { marks.refused() }) { render() }?.takeIf { it.drawn }
    marks = PopupItemMarks(ctx, editor, field, punctuationKeys, offered, menu = stage != null) { render() }
    val full = scroll?.full ?: R.string.long_press_full
    val buttons = listOfNotNull(
        Action(R.string.long_press_make_first, { editor.canMakeFirst }, editor::makeFirst).takeIf { scroll == null },
        Action(R.string.long_press_move_left, { editor.canMoveLeft }, editor::moveLeft),
        Action(R.string.long_press_move_right, { editor.canMoveRight }, editor::moveRight),
        Action(R.string.delete, { editor.canDelete }, editor::delete),
    ).map { action ->
        val button = PopupItemMarks.textButton(ctx, action.text).apply {
            setOnClickListener { action.run(); render() }
        }
        with(actions) { add(button, FlexboxLayout.LayoutParams(wrapContent, wrapContent)) }
        button to action.enabled
    }
    marks.addTo(actions)
    scroll?.addCommandButton(ctx, actions, editor, field) { render() }
    render = {
        stage?.render()
        keys.removeAllViews()
        if (stage == null) editor.items.forEachIndexed { i, item ->
            val moved = { keys.post { render() }; Unit }
            val key = scroll?.key(ctx, editor, i, marks.tag(item), moved) ?: plainKey(ctx, editor, i, marks.tag(item), moved)
            key.setOnClickListener { editor.tap(i); render() }
            keys.add(key, otherParams(ctx))
        }
        empty.isVisible = editor.items.isEmpty()
        buttons.forEach { (button, enabled) -> button.isEnabled = enabled() }
        marks.render()
        onChange()
    }
    // false where the field holds a key code or what was typed did not all fit
    fun addTyped(): Boolean {
        if (rejected(ctx, field, marks.adding)) return false
        val fit = editor.add(field.text.toString(), marks.adding, punctuationKeys)
        field.text = null
        if (!fit) {
            field.error = ctx.getString(full, editor.max)
            field.requestFocus()
        }
        render()
        return fit
    }
    adder(::addTyped)
    // on error the keyboard stays up
    field.setOnEditorActionListener { v, _, _ ->
        if (addTyped()) {
            v.clearFocus()
            ctx.getSystemService(InputMethodManager::class.java)?.hideSoftInputFromWindow(v.windowToken, 0)
        }
        true
    }
    val addRow = ctx.horizontalLayout {
        gravity = Gravity.CENTER_VERTICAL
        add(field, lParams(0, wrapContent) { weight = 1f })
        add(MaterialButton(ctx, null, androidx.appcompat.R.attr.borderlessButtonStyle).apply {
            setText(R.string.add)
            setOnClickListener { addTyped() }
        }, lParams())
    }
    render()
    val rule = View(ctx).apply {
        setBackgroundColor(ctx.styledColor(MaterialR.attr.colorOutlineVariant))
        layoutParams = ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ctx.dp(1))
    }
    return listOf((stage ?: keys) to 4, empty to 0, marks.line to 4, actions to 0, rule to 4, addRow to 4) + marks.underField()
}

/** An item in its list's own order, the first framed. */
private fun plainKey(ctx: Context, editor: RustListEditor, i: Int, tag: String?, moved: () -> Unit): View = editor.items[i].let { item ->
    KeyCaps.key(ctx, item, "", marked = item == editor.first, dimmed = false, selected = i == editor.selected, tag = tag).also { draggable(it, i, editor, moved) }
}

/** Held, it is carried to the item it is let go on (left and right stay for a screen reader). */
internal fun draggable(key: View, i: Int, editor: RustListEditor, moved: () -> Unit) {
    key.setOnLongClickListener { v -> v.startDragAndDrop(ClipData.newPlainText("", ""), View.DragShadowBuilder(v), i, 0) }
    key.setOnDragListener { _, e ->
        if (e.action == DragEvent.ACTION_DROP) {
            (e.localState as? Int)?.let { from -> editor.dropOn(from, i) }
            // not while the drag is still being dispatched to these views
            moved()
        }
        true
    }
}

/** A key code is never kept (a key typing it would read as that key), nor an item over [KeyLists.MAX_ITEM]: said, not silently dropped or cut. */
private fun rejected(ctx: Context, field: EditText, mark: ItemMark?): Boolean {
    val text = field.text.toString()
    val code = keyCodeIn(text)
    field.error = when {
        code != null -> ctx.getString(R.string.popup_overrides_code_rejected, shownCode(code))
        tooLongIn(text, mark) != null -> ctx.getString(R.string.popup_overrides_too_long, KeyLists.MAX_ITEM)
        else -> return false
    }
    field.requestFocus()
    return true
}

/** From API 30 a floating window is not resized for the IME, so it takes the screen height and fits content above it. */
internal fun aboveTheKeyboard(window: Window) {
    @Suppress("DEPRECATION")
    window.setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE)
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.R) return
    val content = window.findViewById<View>(android.R.id.content)
    var up: Boolean? = null
    ViewCompat.setOnApplyWindowInsetsListener(window.decorView) { v, insets ->
        val ime = insets.isVisible(WindowInsetsCompat.Type.ime())
        val below = if (ime) insets.getInsets(WindowInsetsCompat.Type.ime()).bottom else 0
        content.updatePadding(bottom = below)
        if (ime != up) {
            up = ime
            window.setLayout(window.attributes.width, if (ime) ViewGroup.LayoutParams.MATCH_PARENT else ViewGroup.LayoutParams.WRAP_CONTENT)
        }
        ViewCompat.onApplyWindowInsets(v, insets)
    }
}

internal class EditorCards(
    ctx: Context,
    press: Boolean,
    hint: String?,
    ways: List<String>,
    private val sections: List<SwipeSlotSection>,
    private val first: () -> String?,
    private val pressSummary: () -> String,
    pressTitle: String = ctx.getString(R.string.long_press_card),
) {
    private val pressCard = if (press) FoldCard(ctx, pressTitle, hint) else null
    private val wayCards = ways.map { FoldCard(ctx, it) }
    private val cards = listOfNotNull(pressCard) + wayCards

    val layout = AccordionLayout(ctx, cards).apply {
        val pad = ctx.dp(16)
        setPadding(pad, ctx.dp(8), pad, ctx.dp(8))
        clipToPadding = false
    }

    init {
        sections.forEachIndexed { i, section ->
            section.onChange = { wayCards[i].summarize(section) }
            wayCards[i].content.addView(section.view)
        }
    }

    fun fill(views: List<Pair<View, Int>>) {
        val content = pressCard?.content ?: return
        views.forEach { (view, top) ->
            content.addView(view, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, view.layoutParams?.height ?: LinearLayout.LayoutParams.WRAP_CONTENT).apply {
                topMargin = content.context.dp(top)
            })
        }
    }

    fun changed() {
        pressCard?.summary(pressSummary())
        sections.forEachIndexed { i, section ->
            section.firstChar = first()
            wayCards[i].summarize(section)
        }
    }

    /** [way] 0 is 上滑; null is the long press card. */
    fun showError(way: Int?) = layout.showError(if (way == null) 0 else cards.indexOf(wayCards[way]))

    fun FoldCard.summarize(section: SwipeSlotSection) =
        summary(section.summary(), section.summaryIcon?.let { ContextCompat.getDrawable(view.context, it)?.mutate() })
}

// e.g. 首选 @ · 共 12 个, 长按不弹出字符, 只读
internal fun longPressSummary(ctx: Context, editor: RustListEditor?): String = when {
    editor == null -> ctx.getString(R.string.long_press_card_read_only)
    editor.items.isEmpty() -> ctx.getString(R.string.long_press_card_summary_none)
    // the count is what large text or a narrow screen has no room for
    editor.first != null && PopupItemMarks.cramped(ctx) -> ctx.getString(R.string.long_press_card_summary_short, editor.first)
    editor.first != null -> ctx.getString(R.string.long_press_card_summary, editor.first, editor.items.size)
    // a long press let go at once types it all the same; 长按首选 does nothing
    PopupItemMarks.cramped(ctx) -> ctx.getString(R.string.long_press_no_first, editor.under.orEmpty())
    else -> ctx.getString(R.string.long_press_card_summary_no_first, editor.under.orEmpty(), editor.items.size)
}
