/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings

import android.content.Context
import android.graphics.drawable.GradientDrawable
import android.text.InputType
import android.text.TextUtils
import android.view.Gravity
import android.view.View
import android.view.inputmethod.EditorInfo
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.TextView
import androidx.appcompat.app.AlertDialog
import androidx.core.content.ContextCompat
import androidx.core.view.ViewCompat
import androidx.core.widget.doAfterTextChanged
import androidx.navigation.NavController
import androidx.navigation.NavDestination.Companion.hasRoute
import androidx.navigation.toRoute
import com.google.android.flexbox.FlexboxLayout
import com.google.android.material.R as MaterialR
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.rs.RustCommandGroups
import org.fcitx.fcitx5.android.engine.rs.RustListEditor
import org.fcitx.fcitx5.android.input.keyboard.KeyShortcutLooks
import org.fcitx.fcitx5.android.input.keys.ItemMark
import org.fcitx.fcitx5.android.input.keys.ScrollListStore
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.input.shortcut.KeyShortcutPages
import org.fcitx.fcitx5.android.scene.keys.ScrollDefaults
import org.fcitx.fcitx5.android.scene.keys.ScrollItem
import org.fcitx.fcitx5.android.ui.main.settings.cards.ChoiceCard
import org.fcitx.fcitx5.android.ui.main.settings.cards.settingsCard
import org.fcitx.fcitx5.android.ui.main.settings.search.PageEntry
import org.fcitx.fcitx5.android.utils.onPositiveButtonClick
import org.fcitx.fcitx5.android.utils.styledColor
import splitties.dimensions.dp
import splitties.views.dsl.core.add
import splitties.views.dsl.core.horizontalLayout
import splitties.views.dsl.core.lParams
import splitties.views.dsl.core.matchParent
import splitties.views.dsl.core.verticalLayout
import splitties.views.dsl.core.wrapContent

/** 按键字符和快捷键's 滑动列 card, a row a category, and each one's editor; [changed] redraws the page. */
internal class ScrollListsCard(
    private val convertible: Set<String>,
    private val changed: () -> Unit,
    private val show: (AlertDialog.Builder) -> AlertDialog,
) {

    fun view(ctx: Context): View {
        val lists = load()
        val box = ctx.verticalLayout {
            val pad = ctx.dp(PopupOverridesFragment.KEY_CARD_PAD_DP)
            setPadding(pad, pad, pad, pad)
            add(TextView(ctx).apply {
                setText(R.string.scroll_lists)
                textSize = 14f
                setTextColor(ctx.styledColor(android.R.attr.colorPrimary))
            }, lParams(matchParent))
            add(text(ctx, ctx.getString(R.string.scroll_lists_hint), body = true), lParams(matchParent) { topMargin = ctx.dp(4) })
            if (lists.newer) add(text(ctx, ctx.getString(R.string.scroll_list_newer), body = true), lParams(matchParent) { topMargin = ctx.dp(8) })
            ScrollDefaults.IDS.forEach { id -> add(scrollRow(ctx, lists, id), lParams(matchParent) { topMargin = ctx.dp(6) }) }
        }
        return settingsCard(ctx).apply { addView(box) }
    }

    /** 「数字键盘　+ - * / % ,」: its name and first few, outlined where changed. */
    private fun scrollRow(ctx: Context, store: ScrollListStore, id: String): View {
        val name = ctx.getString(nameOf(id))
        val items = store[id]
        return ctx.horizontalLayout {
            tag = ROW + id
            gravity = Gravity.CENTER_VERTICAL
            minimumHeight = ctx.dp(ROW_DP)
            setPadding(ctx.dp(8), 0, ctx.dp(8), 0)
            if (store.isSet(id)) {
                background = GradientDrawable().apply {
                    cornerRadius = ctx.dp(8).toFloat()
                    setStroke(ctx.dp(1), ctx.styledColor(android.R.attr.colorPrimary))
                }
            }
            foreground = ctx.obtainStyledAttributes(intArrayOf(android.R.attr.selectableItemBackground)).run { getDrawable(0).also { recycle() } }
            add(text(ctx, name, body = true).apply {
                setTextColor(ctx.styledColor(MaterialR.attr.colorOnSurface))
                importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
            }, lParams(ctx.dp(ROW_NAME_DP), wrapContent))
            items.take(ROW_ITEMS).forEach { item ->
                val width = if (item is ScrollItem.Text) wrapContent else ctx.dp(ROW_ITEM_DP)
                add(scrollItemView(ctx, item), lParams(width, ctx.dp(ROW_ITEM_DP)) { marginEnd = ctx.dp(4) })
            }
            contentDescription = (listOf(name) + items.take(ROW_ITEMS).map { said(ctx, it) }).joinToString(", ")
            ViewCompat.setStateDescription(this, ctx.getString(R.string.edited_x, name).takeIf { store.isSet(id) })
            setOnClickListener { edit(ctx, id) }
        }
    }

    private fun said(ctx: Context, item: ScrollItem): String = when (item) {
        is ScrollItem.Text -> item.text
        is ScrollItem.Variables -> "${item.text} · ${ctx.getString(R.string.text_mark_variables)}"
        is ScrollItem.Command -> KeyCommand.ofKey(item.key)?.let { ctx.getString(KeyShortcutLooks.of(it).label) } ?: item.key
    }

    private fun scrollItemView(ctx: Context, item: ScrollItem): View {
        val command = (item as? ScrollItem.Command)?.let { KeyCommand.ofKey(it.key) }
        return if (command != null) {
            commandIcon(ctx, command)
        } else {
            text(ctx, said(ctx, item), body = true).apply {
                gravity = Gravity.CENTER
                // a fixed cell broke `.com` inside the word, the line after cut off: as wide as it is, `…` only at the row's end
                minWidth = ctx.dp(ROW_ITEM_DP)
                setSingleLine()
                ellipsize = TextUtils.TruncateAt.END
                setTextColor(ctx.styledColor(MaterialR.attr.colorOnSurface))
            }
        }.apply { importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO }
    }

    /** One category's items: added, deleted, dragged, 不转中文标点 on the nine keys' two; none left is no list (恢复默认 is). */
    fun edit(ctx: Context, id: String) {
        val lists = load()
        val name = ctx.getString(nameOf(id))
        if (lists.newer) {
            show(AlertDialog.Builder(ctx).setTitle(name).setMessage(R.string.scroll_list_newer).setPositiveButton(android.R.string.ok, null))
            return
        }
        val (items, marks) = ScrollListStore.editing(lists[id])
        val editor = RustListEditor.scroll(items, marks, ScrollListStore.MAX_ITEMS)
        val field = EditText(ctx).apply {
            hint = ctx.getString(PopupItemMarks.addHint(ctx))
            inputType = InputType.TYPE_CLASS_TEXT
            imeOptions = EditorInfo.IME_ACTION_DONE
            isSingleLine = true
        }
        var dialog: AlertDialog? = null
        // what is typed is added at OK, so it alone makes a list to keep
        fun okEnabled() = editor.items.isNotEmpty() || field.text.isNotBlank()
        field.doAfterTextChanged { dialog?.getButton(AlertDialog.BUTTON_POSITIVE)?.isEnabled = okEnabled() }
        var addTyped: () -> Boolean = { true }
        val cards = EditorCards(
            ctx, press = true, hint = ctx.getString(R.string.scroll_list_editor_hint), ways = emptyList(), sections = emptyList(),
            first = { null }, pressSummary = { ctx.getString(R.string.scroll_list_summary, editor.items.size) }, pressTitle = ctx.getString(R.string.scroll_lists),
        )
        val list = ScrollEditing(ScrollListStore.keepsAsIs(id)) { add -> chooseCommand(ctx, add) }
        cards.fill(chars(ctx, editor, field, R.string.scroll_list_keep_one, convertible, {
            cards.changed()
            dialog?.getButton(AlertDialog.BUTTON_POSITIVE)?.isEnabled = okEnabled()
        }, { addTyped = it }, list))
        cards.changed()
        val builder = AlertDialog.Builder(ctx)
            .setTitle(name)
            .setView(cards.layout)
            .setPositiveButton(android.R.string.ok, null)
            .setNegativeButton(android.R.string.cancel, null)
        if (lists.isSet(id)) builder.setNeutralButton(R.string.scroll_list_reset) { _, _ -> save(load().without(listOf(id))); changed() }
        val shown = show(builder).apply { setCanceledOnTouchOutside(false); window?.let(::aboveTheKeyboard) }
        dialog = shown
        shown.getButton(AlertDialog.BUTTON_POSITIVE).isEnabled = okEnabled()
        shown.onPositiveButtonClick onClick@{
            if (!addTyped()) return@onClick false.also { cards.showError(way = null) }
            if (editor.items.isEmpty()) return@onClick false
            save(load().with(id, ScrollListStore.edited(editor.items, editor.marks)))
            changed()
            true
        }
    }

    private fun chooseCommand(ctx: Context, add: (KeyCommand) -> Unit) {
        CommandPicker(RustCommandGroups.of(scroll = true), chosen = null, choice = false, pick = add)
            .show(AlertDialog.Builder(ctx).setTitle(R.string.scroll_list_add_command), show)
    }

    companion object {
        fun load(): ScrollListStore = ScrollListStore.parse(AppPrefs.getInstance().internal.scrollLists.getValue())

        /** Nothing written where [value] is a later version's: [ScrollListStore.with] and the rest leave it as it is. */
        fun save(value: ScrollListStore) {
            if (!value.newer) AppPrefs.getInstance().internal.scrollLists.setValue(value.serialize())
        }

        /** The categories set. */
        fun edited(): Int = load().let { s -> ScrollDefaults.IDS.count(s::isSet) }

        fun badge(card: ChoiceCard) {
            card.edited = edited()
            card.editedSaid = R.string.scroll_lists_card_edited
        }

        fun resetAll() {
            save(load().without(ScrollDefaults.IDS))
        }

        /** SettingsRoute.ScrollList's category: opened from the keyboard's long press menu. */
        fun opened(nav: NavController): String? {
            val entry = nav.currentBackStackEntry?.takeIf { it.destination.hasRoute<SettingsRoute.ScrollList>() } ?: return null
            return entry.toRoute<SettingsRoute.ScrollList>().id.takeIf { ScrollDefaults.of(it) != null }
        }

        /** 「滑动列 · 网址」 and the rest, for the settings' search. */
        fun entries(ctx: Context): List<PageEntry> =
            // two names, not one format: the index tells titles apart by their strings
            ScrollDefaults.IDS.map { PageEntry(listOf(R.string.scroll_lists, nameOf(it)).joinToString(" · ", transform = ctx::getString), ROW + it) }

        const val FORM = "scroll"

        /** The card has no keys, so it is no page of KeyShortcutPages. */
        val PAGE = KeyShortcutPages.Page(FORM, emptyList())

        const val ROW = "view:keys/scroll/"
        const val GLYPH_ROWS = 4
        private const val ROW_DP = 48
        private const val ROW_NAME_DP = 88
        private const val ROW_ITEM_DP = 28
        private const val ROW_ITEMS = 6

        fun nameOf(id: String) = when (id) {
            ScrollDefaults.NINE -> R.string.scroll_list_nine
            ScrollDefaults.NINE_ENGLISH -> R.string.scroll_list_nine_english
            ScrollDefaults.NUMBER -> R.string.scroll_list_number
            ScrollDefaults.URL -> R.string.scroll_list_url
            ScrollDefaults.EMAIL -> R.string.scroll_list_email
            else -> error("no name for the scroll list $id")
        }
    }
}

/** A scroll list's editor: no first, items dragged, commands drawn and added; 使用变量, and 不转中文标点 only where [asIs]. */
internal class ScrollEditing(asIs: Boolean, private val chooseCommand: ((KeyCommand) -> Unit) -> Unit) {
    val offered = listOfNotNull(ItemMark.Variables, ItemMark.AsIs.takeIf { asIs })
    val full = R.string.scroll_list_full

    fun addCommandButton(ctx: Context, actions: FlexboxLayout, editor: RustListEditor, field: EditText, render: () -> Unit) {
        val button = PopupItemMarks.textButton(ctx, R.string.scroll_list_add_command).apply {
            setOnClickListener {
                chooseCommand { command ->
                    if (!editor.add(ScrollListStore.editorItem(ScrollItem.Command(command.key)))) field.error = ctx.getString(full, editor.max)
                    render()
                }
            }
        }
        with(actions) { add(button, FlexboxLayout.LayoutParams(wrapContent, wrapContent)) }
    }

    /** A command drawn as its icon; held, any item is dragged. */
    fun key(ctx: Context, editor: RustListEditor, i: Int, tag: String?, moved: () -> Unit): View {
        val item = editor.items[i]
        val command = ScrollListStore.commandIn(item)?.let(KeyCommand::ofKey)
        val key = KeyCaps.key(ctx, if (command != null) "" else item, "", marked = false, dimmed = false, selected = i == editor.selected, tag = tag)
        if (command != null) {
            key.addView(commandIcon(ctx, command).apply { importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO },
                FrameLayout.LayoutParams(ctx.dp(ICON_DP), ctx.dp(ICON_DP), Gravity.CENTER))
            key.contentDescription = ctx.getString(KeyShortcutLooks.of(command).label)
        }
        draggable(key, i, editor, moved)
        return key
    }
}

/** The command's icon in the settings' colour, its name said. */
private fun commandIcon(ctx: Context, command: KeyCommand) = ImageView(ctx).apply {
    val look = KeyShortcutLooks.of(command)
    setImageDrawable(ContextCompat.getDrawable(ctx, look.icon)?.mutate()?.apply { setTint(ctx.styledColor(MaterialR.attr.colorOnSurface)) })
    scaleType = ImageView.ScaleType.FIT_CENTER
    contentDescription = ctx.getString(look.label)
}

private const val ICON_DP = 24
