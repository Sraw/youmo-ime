/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.common

import android.os.Bundle
import android.view.View
import android.view.ViewGroup
import android.widget.CompoundButton
import android.widget.EditText
import android.widget.TextView
import androidx.appcompat.app.AlertDialog
import androidx.core.os.bundleOf
import androidx.core.view.children
import androidx.fragment.app.Fragment

/** A page that may hold what the user typed and has not saved: asked about before another page takes its place. */
interface HoldsTyped {
    val typed: Boolean
}

/**
 * The dialogs [page] shows, taken down with its view: a plain one outlives it, and answered then crashes, saves nothing or
 * stays over the next page.
 */
class PageDialogs(private val page: Fragment) : HoldsTyped {
    private class Shown(val dialog: AlertDialog, val of: String?) {
        private val filled = dialog.window?.decorView?.let(::fields).orEmpty().associateWith(::held)

        // as the dialog has them
        var texts: List<String>
            get() = filled.keys.map(::held)
            set(value) = filled.keys.zip(value).forEach { (field, text) -> if (field is CompoundButton) field.isChecked = text.toBoolean() else field.text = text }

        val typed get() = filled.any { (field, was) -> held(field) != was }

        private fun held(field: TextView) = if (field is CompoundButton) field.isChecked.toString() else field.text.toString()

        private fun fields(view: View): List<TextView> = when (view) {
            is EditText -> listOf(view)
            is CompoundButton -> listOf(view)
            is ViewGroup -> view.children.flatMap(::fields).toList()
            else -> emptyList()
        }
    }

    private val shown = mutableListOf<Shown>()

    val open get() = shown.any { it.dialog.isShowing }

    override val typed get() = shown.any { it.dialog.isShowing && it.typed }

    /** [dialog], just shown: what its fields hold now is not the user's typing. [of]: what it edits, as [askAgain] is to find it. */
    fun own(dialog: AlertDialog, of: String? = null): AlertDialog {
        shown.removeAll { !it.dialog.isShowing }
        // shown by what was still loading as the page went
        if (page.view == null) dialog.dismiss() else shown += Shown(dialog, of)
        return dialog
    }

    /** What is typed in the dialog shown, for the page made again; null with nothing typed, or more than a saved state has room for. */
    fun kept(): ArrayList<String>? = shown.lastOrNull { it.dialog.isShowing && it.typed }?.texts?.takeIf { texts -> texts.sumOf { it.length } <= MOST_KEPT }?.let(::ArrayList)

    /** [kept], in the same dialog just shown again: the user's typing still. */
    fun type(kept: List<String>) {
        shown.lastOrNull()?.texts = kept
    }

    // what was typed as the page went, till the page made again asks it
    private var again: Bundle? = null

    /** In `onSaveInstanceState`. */
    fun save(state: Bundle) {
        state.putBundle(ASKED, kept()?.let { bundleOf(OF to shown.last { s -> s.dialog.isShowing && s.typed }.of, TYPED to it) } ?: again)
    }

    /** In `onCreate`. */
    fun restore(state: Bundle?) {
        again = state?.getBundle(ASKED)
    }

    /** Once the page has what it lists: the dialog left typed in shown again by [ask], given what it was of, with what was typed. */
    fun askAgain(ask: (of: String?) -> Unit) {
        val kept = again ?: return
        again = null
        ask(kept.getString(OF))
        type(kept.getStringArrayList(TYPED).orEmpty())
    }

    /** In `onDestroyView`. */
    fun dismiss() {
        shown.toList().forEach { it.dialog.dismiss() }
        shown.clear()
    }

    private companion object {
        const val MOST_KEPT = 100_000
        const val ASKED = "asked"
        const val OF = "of"
        const val TYPED = "typed"
    }
}
