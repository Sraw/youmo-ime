/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings

import android.content.Context
import android.text.InputFilter
import android.text.InputType
import android.view.Gravity
import android.view.View
import android.view.inputmethod.InputMethodManager
import android.widget.CheckBox
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.RadioButton
import android.widget.TextView
import androidx.annotation.StringRes
import androidx.appcompat.app.AlertDialog
import androidx.core.view.isVisible
import androidx.core.widget.doAfterTextChanged
import com.google.android.material.button.MaterialButton
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.engine.rs.RustCommandGroups
import org.fcitx.fcitx5.android.engine.rs.RustTextVariables
import org.fcitx.fcitx5.android.input.keyboard.KeyShortcutLooks
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.input.shortcut.KeyMarkText
import org.fcitx.fcitx5.android.input.shortcut.KeyShortcut
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlot
import org.fcitx.fcitx5.android.utils.letGoOfFocusedField
import org.fcitx.fcitx5.android.utils.styledColor
import splitties.dimensions.dp
import splitties.views.dsl.core.add
import splitties.views.dsl.core.horizontalLayout
import splitties.views.dsl.core.lParams
import splitties.views.dsl.core.matchParent
import splitties.views.dsl.core.verticalLayout
import splitties.views.dsl.core.wrapContent
import java.util.Calendar

/** The text field sits under the last choice so the others never move. [off]: the way is switched off, its choice kept. [presses]: 按键 is offered. */
class SwipeSlotSection(
    private val ctx: Context,
    off: Boolean,
    initial: SwipeSlot,
    @StringRes offNote: Int = R.string.slot_card_off_note,
    presses: Boolean = false,
) {

    private var press = (initial as? SwipeSlot.Press)?.c ?: KeyShortcut.Press.KEYS.first()
    private var command = (initial as? SwipeSlot.Command)?.command ?: KeyCommand.SelectAll

    private val first = RadioButton(ctx).apply { setText(R.string.slot_first) }
    private val commandButton = RadioButton(ctx)
    private val pressButton = RadioButton(ctx).apply { id = R.id.swipe_slot_press }
    private val textButton = RadioButton(ctx).apply { setText(R.string.shortcut_text) }
    private val empty = RadioButton(ctx).apply { setText(R.string.slot_empty) }
    private val radios = listOf(first, commandButton, pressButton, empty, textButton)

    private val field = EditText(ctx).apply {
        inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_MULTI_LINE
        filters = arrayOf(InputFilter.LengthFilter(KeyShortcut.MAX_TEXT))
        setText((initial as? SwipeSlot.Text)?.text)
        // typed in: the text chosen. Not on focus, which the dialog may give unasked and so change a kept choice
        doAfterTextChanged { pick(textButton) }
    }

    private val help = TextVariableHelp(ctx, field)

    private val asText = CheckBox(ctx).apply {
        id = R.id.swipe_slot_as_text
        setText(R.string.shortcut_as_text)
        isChecked = (initial as? SwipeSlot.Command)?.asText == true
        setOnCheckedChangeListener { _, _ -> pick(commandButton) }
    }

    /** 显示为 and its field. TalkBack says the caption with the field, not the hint alone, which reads as the command. */
    private inner class LabelRow(fieldId: Int, label: String?) {
        val field = EditText(ctx).apply {
            id = fieldId
            inputType = InputType.TYPE_CLASS_TEXT
            filters = arrayOf(InputFilter.LengthFilter(KeyShortcut.MAX_TEXT))
            setText(label)
            doAfterTextChanged { onChange?.invoke() }
        }
        val caption = TextView(ctx).apply {
            setText(R.string.shortcut_label)
            labelFor = fieldId
        }
        val row = ctx.horizontalLayout {
            gravity = Gravity.CENTER_VERTICAL
            add(caption, lParams())
            add(field, lParams(0, wrapContent) { weight = 1f; marginStart = ctx.dp(8) })
        }
    }

    private val commandLabel = LabelRow(R.id.swipe_slot_label, (initial as? SwipeSlot.Command)?.label)

    // a field of its own: a command's label never becomes a text's, nor the other way, as the choice changes
    private val textLabel = LabelRow(R.id.swipe_slot_text_label, (initial as? SwipeSlot.Text)?.label)

    private val variables = CheckBox(ctx).apply {
        setText(R.string.text_variables_use)
        isChecked = (initial as? SwipeSlot.Text)?.variables == true
        setOnCheckedChangeListener { _, on ->
            help.on = on
            pick(textButton)
        }
    }

    // shown with the text alone
    private val textOnly = listOf(field, textLabel.row, variables)

    val variableHelp: TextVariableHelp get() = help

    var onChange: (() -> Unit)? = null

    var firstChar: String? = null
        set(value) {
            field = value
            first.text = value?.let { ctx.getString(R.string.swipe_way_said, ctx.getString(R.string.slot_first), it) } ?: ctx.getString(R.string.slot_first)
        }

    private val noteView = small().apply {
        id = R.id.swipe_slot_note
        visibility = View.GONE
    }

    private fun changed(button: RadioButton, choose: () -> Unit) = ctx.horizontalLayout {
        gravity = Gravity.CENTER_VERTICAL
        add(button, lParams(0, wrapContent) { weight = 1f })
        add(MaterialButton(ctx, null, androidx.appcompat.R.attr.borderlessButtonStyle).apply {
            setText(R.string.shortcut_change)
            setOnClickListener { choose() }
        }, lParams())
    }

    val view: LinearLayout = ctx.verticalLayout {
        if (off) add(small().apply { setText(offNote) }, lParams(matchParent) { bottomMargin = ctx.dp(4) })
        add(first, lParams(matchParent))
        add(changed(commandButton, ::chooseCommand), lParams(matchParent))
        add(asText, lParams(matchParent) { marginStart = ctx.dp(32) })
        // always there, greyed where it does nothing: the choices under it never move
        add(commandLabel.row, lParams(matchParent) { marginStart = ctx.dp(64) })
        if (presses || initial is SwipeSlot.Press) add(changed(pressButton, ::choosePress), lParams(matchParent))
        add(empty, lParams(matchParent))
        add(textButton, lParams(matchParent))
        add(field, lParams(matchParent) { marginStart = ctx.dp(32) })
        add(textLabel.row, lParams(matchParent) { marginStart = ctx.dp(32) })
        add(variables, lParams(matchParent) { marginStart = ctx.dp(32) })
        add(help.view, lParams(matchParent) { marginStart = ctx.dp(32) })
        // a note that comes and goes at the foot: only the card's foot moves
        add(noteView, lParams(matchParent) { topMargin = ctx.dp(4) })
    }

    init {
        help.on = variables.isChecked
        radios.forEach { button -> button.setOnClickListener { pick(button) } }
        textButton.setOnClickListener {
            pick(textButton)
            field.requestFocus()
            ctx.getSystemService(InputMethodManager::class.java)?.showSoftInput(field, 0)
        }
        showCommand()
        showPress()
        pick(
            when (initial) {
                SwipeSlot.First -> first
                is SwipeSlot.Command -> commandButton
                is SwipeSlot.Press -> pressButton
                is SwipeSlot.Text -> textButton
                SwipeSlot.Empty -> empty
            },
        )
    }

    private fun pick(button: RadioButton) {
        radios.forEach { it.isChecked = it === button }
        // hidden with the keyboard on it: put away, or its keys type into it and pick the text again
        if (!textButton.isChecked) listOf(field, textLabel.field).forEach { it.letGoOfFocusedField() }
        textOnly.forEach { it.isVisible = textButton.isChecked }
        textLabel.field.hint = typed().takeIf { it.isNotEmpty() }?.let(KeyMarkText::line)
        // greyed, not hidden, so the choices under it never move; a command with no name here (English's strokes) has its icon whatever
        asText.isEnabled = commandButton.isChecked && ctx.getString(KeyShortcutLooks.of(command).mark).isNotEmpty()
        val labelled = asText.isEnabled && asText.isChecked
        if (!labelled) commandLabel.field.letGoOfFocusedField()
        listOf(commandLabel.field, commandLabel.caption).forEach { it.isEnabled = labelled }
        help.view.isVisible = textButton.isChecked && help.on
        onChange?.invoke()
    }

    fun note(text: String?) {
        noteView.text = text
        noteView.visibility = if (text == null) View.GONE else View.VISIBLE
    }

    val noted: String? get() = noteView.text?.toString()?.takeIf { noteView.visibility == View.VISIBLE }

    fun peek(): SwipeSlot? = when {
        first.isChecked -> SwipeSlot.First
        commandButton.isChecked -> commandSlot()
        pressButton.isChecked -> SwipeSlot.Press(press)
        textButton.isChecked -> text()
        else -> SwipeSlot.Empty
    }

    private fun commandSlot() = SwipeSlot.Command(command, asText.isChecked, label())

    // by the tick, not the field: greyed for a command this language doesn't name, the label is kept for another
    private fun label(): String? = if (asText.isChecked) SwipeSlot.labelOf(commandLabel.field.text.toString()) else null

    // stored without variables where they would type the same
    private fun text(): SwipeSlot.Text? = field.text.toString().takeIf { it.isNotEmpty() }
        ?.let { SwipeSlot.Text.of(it, variables.isChecked, SwipeSlot.labelOf(textLabel.field.text.toString())) }

    /** What the text types now: the key draws it where it has no label. */
    private fun typed(): String = field.text.toString().let { if (variables.isChecked) RustTextVariables.at(it, Calendar.getInstance()) else it }

    private fun summed(name: String, label: String?) =
        if (label == null) name else ctx.getString(R.string.shortcut_summary_label, name, KeyMarkText.line(label))

    private fun showCommand() {
        commandButton.text = ctx.getString(R.string.shortcut_command_is, ctx.getString(R.string.shortcut_command), ctx.getString(KeyShortcutLooks.of(command).label))
        commandLabel.field.hint = ctx.getString(KeyShortcutLooks.of(command).mark)
    }

    private fun chooseCommand() {
        // voice input too: without the voice pack it opens the packs page
        CommandPicker(RustCommandGroups.of(scroll = false), command, choice = true) {
            command = it
            showCommand()
            pick(commandButton)
        }.show(AlertDialog.Builder(ctx).setTitle(R.string.shortcut_command))
    }

    private fun showPress() {
        pressButton.text = ctx.getString(R.string.shortcut_command_is, ctx.getString(R.string.shortcut_press), "$press")
    }

    private fun choosePress() {
        val keys = KeyShortcut.Press.KEYS
        AlertDialog.Builder(ctx).setTitle(R.string.shortcut_press)
            .setSingleChoiceItems(keys.map { "$it" }.toTypedArray(), keys.indexOf(press)) { dialog, at ->
                press = keys[at]
                showPress()
                pick(pressButton)
                dialog.dismiss()
            }.setNegativeButton(android.R.string.cancel, null).show()
    }

    fun chosen(): SwipeSlot? = when {
        first.isChecked -> SwipeSlot.First
        commandButton.isChecked -> commandSlot()
        pressButton.isChecked -> SwipeSlot.Press(press)
        textButton.isChecked -> text()
            ?: null.also { field.error = ctx.getString(R.string.invalid_value) }
        else -> SwipeSlot.Empty
    }

    fun summary(): String = when {
        first.isChecked -> first.text.toString()
        commandButton.isChecked -> commandButton.text.toString().let { name ->
            val label = label()
            when {
                !asText.isChecked -> name
                label != null -> summed(name, label)
                else -> ctx.getString(R.string.shortcut_summary_as_text, name)
            }
        }
        pressButton.isChecked -> pressButton.text.toString()
        textButton.isChecked -> summed(
            ctx.getString(R.string.shortcut_command_is, ctx.getString(R.string.shortcut_text), typed()),
            SwipeSlot.labelOf(textLabel.field.text.toString()),
        )
        else -> ctx.getString(R.string.slot_empty)
    }

    val summaryIcon: Int? get() = if (commandButton.isChecked) KeyShortcutLooks.of(command).icon else null

    private fun small() = TextView(ctx).apply {
        textSize = 13f
        setTextColor(ctx.styledColor(android.R.attr.textColorSecondary))
    }

    companion object {
        fun shortLabel(ctx: Context, slot: SwipeSlot): String? = when (slot) {
            SwipeSlot.First -> ctx.getString(R.string.slot_first)
            is SwipeSlot.Command -> ctx.getString(KeyShortcutLooks.of(slot.command).label)
            is SwipeSlot.Text -> slot.text
            is SwipeSlot.Press -> ctx.getString(R.string.shortcut_press_said, "${slot.c}")
            SwipeSlot.Empty -> null
        }
    }
}
