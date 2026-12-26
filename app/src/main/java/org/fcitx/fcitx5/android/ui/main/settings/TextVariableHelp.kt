/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings

import android.content.Context
import android.view.View
import android.widget.CheckBox
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.TextView
import androidx.appcompat.app.AlertDialog
import androidx.core.view.isVisible
import androidx.core.widget.doAfterTextChanged
import com.google.android.material.button.MaterialButton
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.engine.phrase.TextVariables
import org.fcitx.fcitx5.android.engine.rs.RustTextVariables
import org.fcitx.fcitx5.android.input.LiveVariables
import org.fcitx.fcitx5.android.ui.common.TwoLineItem
import org.fcitx.fcitx5.android.ui.common.showTwoLineItems
import org.fcitx.fcitx5.android.utils.styledColor
import splitties.views.dsl.core.add
import splitties.views.dsl.core.lParams
import splitties.views.dsl.core.matchParent
import java.util.Calendar

/** 插入变量, the preview and what is not filled in, while [on]; [shape] makes the text what is stored. */
class TextVariableHelp(
    private val ctx: Context,
    private val field: EditText,
    private val shape: (String) -> String = { it },
    private val now: () -> Calendar = Calendar::getInstance,
) {
    private val insert = MaterialButton(ctx, null, androidx.appcompat.R.attr.borderlessButtonStyle).apply {
        setText(R.string.text_variables_insert)
        setOnClickListener { choose() }
    }

    private val preview = small()

    private val problems = small().apply { setTextColor(ctx.styledColor(android.R.attr.colorError)) }

    /** 使用变量's own tick, for a form of one text; an item's is with its other marks. */
    val tick: CheckBox by lazy {
        CheckBox(ctx).apply {
            setText(R.string.text_variables_use)
            setOnCheckedChangeListener { _, ticked -> on = ticked }
        }
    }

    // 现在打出 goes on with the clock
    private val live = LiveVariables()
    private val typed = live.source(::update)

    val view: LinearLayout = Watched().apply {
        orientation = LinearLayout.VERTICAL
        add(insert, lParams())
        add(preview, lParams(matchParent))
        add(problems, lParams(matchParent))
        isVisible = false
    }

    var on: Boolean = false
        set(value) {
            field = value
            view.isVisible = value
            update()
        }

    /** For tests. */
    val previewed: String get() = preview.text.toString()

    /** Empty for none; for tests. */
    val told: String get() = problems.text.toString().takeIf { problems.isVisible }.orEmpty()

    init {
        field.doAfterTextChanged { update() }
    }

    private fun small() = TextView(ctx).apply {
        textSize = 13f
        setTextColor(ctx.styledColor(android.R.attr.textColorSecondary))
    }

    private fun update() {
        if (!on) return typed.none()
        val template = shape(field.text.toString())
        val at = now()
        preview.text = typedNow(ctx, template, at)
        typed.show(listOf(template), at)
        val said = problemsOf(ctx, template)
        problems.text = said
        problems.isVisible = said.isNotEmpty()
    }

    private inner class Watched : LinearLayout(ctx) {
        override fun onWindowVisibilityChanged(visibility: Int) {
            super.onWindowVisibilityChanged(visibility)
            live.seen(visibility == VISIBLE)
        }

        // the clock's turn is no news to a screen reader
        override fun notifySubtreeAccessibilityStateChanged(child: View, source: View, changeType: Int) {
            if (!live.quiet) super.notifySubtreeAccessibilityStateChanged(child, source, changeType)
        }
    }

    private fun choose() {
        val at = now()
        val words = ctx.resources.getStringArray(R.array.text_variable_descriptions)
        val names = TextVariables.NAMES
        val rows = names.mapIndexed { i, name -> TwoLineItem("\${$name}", "${words.getOrElse(i) { "" }}  ${RustTextVariables.at("\${$name}", at)}") }
        AlertDialog.Builder(ctx)
            .setTitle(R.string.text_variables_insert)
            .showTwoLineItems(rows) { i ->
                val text = field.text
                val start = minOf(field.selectionStart, field.selectionEnd).takeIf { it >= 0 } ?: text.length
                val end = maxOf(field.selectionStart, field.selectionEnd).takeIf { it >= 0 } ?: text.length
                text.replace(start, end, "\${${names[i]}}")
                field.requestFocus()
            }
    }

    companion object {
        fun typedNow(ctx: Context, template: String, now: Calendar): String =
            RustTextVariables.at(template, now).let { if (it.isEmpty()) ctx.getString(R.string.text_variables_nothing) else ctx.getString(R.string.text_variables_now, it) }

        /** A line each ([TextVariables.problems]); empty for none. */
        fun problemsOf(ctx: Context, template: String): String = TextVariables.problems(template).joinToString("\n") {
            ctx.getString(if (it.dropped) R.string.text_variables_dropped else R.string.text_variables_kept, it.written)
        }
    }
}
