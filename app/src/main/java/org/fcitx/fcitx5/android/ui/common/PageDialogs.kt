/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.common

import android.view.View
import android.view.ViewGroup
import android.widget.EditText
import androidx.appcompat.app.AlertDialog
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
    private class Shown(val dialog: AlertDialog) {
        private val filled = dialog.window?.decorView?.let(::fields).orEmpty().associateWith { it.text.toString() }

        // as the dialog has them
        var texts: List<String>
            get() = filled.keys.map { it.text.toString() }
            set(value) = filled.keys.zip(value).forEach { (field, text) -> field.setText(text) }

        val typed get() = filled.any { (field, was) -> field.text.toString() != was }

        private fun fields(view: View): List<EditText> = when (view) {
            is EditText -> listOf(view)
            is ViewGroup -> view.children.flatMap(::fields).toList()
            else -> emptyList()
        }
    }

    private val shown = mutableListOf<Shown>()

    val open get() = shown.any { it.dialog.isShowing }

    override val typed get() = shown.any { it.dialog.isShowing && it.typed }

    /** [dialog], just shown: what its fields hold now is not the user's typing. */
    fun own(dialog: AlertDialog): AlertDialog {
        shown.removeAll { !it.dialog.isShowing }
        // shown by what was still loading as the page went
        if (page.view == null) dialog.dismiss() else shown += Shown(dialog)
        return dialog
    }

    /** What is typed in the dialog shown, for the page made again; null with nothing typed, or more than a saved state has room for. */
    fun kept(): ArrayList<String>? = shown.lastOrNull { it.dialog.isShowing && it.typed }?.texts?.takeIf { texts -> texts.sumOf { it.length } <= MOST_KEPT }?.let(::ArrayList)

    /** [kept], in the same dialog just shown again: the user's typing still. */
    fun type(kept: List<String>) {
        shown.lastOrNull()?.texts = kept
    }

    /** In `onDestroyView`. */
    fun dismiss() {
        shown.toList().forEach { it.dialog.dismiss() }
        shown.clear()
    }

    private companion object {
        const val MOST_KEPT = 100_000
    }
}
