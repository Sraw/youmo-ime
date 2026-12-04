/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.core

import android.view.ContextThemeWrapper
import android.view.inputmethod.EditorInfo
import android.widget.AutoCompleteTextView
import android.widget.MultiAutoCompleteTextView
import android.widget.SearchView
import android.widget.TextView
import androidx.test.core.app.ApplicationProvider
import org.junit.Assert.assertFalse
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/** The inputType a widget forces on the field, as the keyboard reads it: these are ordinary fields. */
@RunWith(RobolectricTestRunner::class)
class CapabilityFlagsWidgetsTest {

    private val context = ApplicationProvider.getApplicationContext<android.content.Context>()

    private fun TextView.flags(): Pair<Int, CapabilityFlags> {
        val info = EditorInfo()
        onCreateInputConnection(info)
        return info.inputType to CapabilityFlags.fromEditorInfo(info)
    }

    private fun assertSuggests(name: String, field: TextView) {
        val (type, flags) = field.flags()
        assertFalse("$name 0x${type.toString(16)}", flags.has(CapabilityFlag.NoSpellCheck))
    }

    @Test
    fun completingAndSearchWidgetsAreOrdinaryFields() {
        assertSuggests("AutoCompleteTextView", AutoCompleteTextView(context))
        assertSuggests("MultiAutoCompleteTextView", MultiAutoCompleteTextView(context))
        val framework = SearchView(context)
        assertSuggests("SearchView", framework.findViewById(context.resources.getIdentifier("search_src_text", "id", "android")))
        val themed = ContextThemeWrapper(context, androidx.appcompat.R.style.Theme_AppCompat_Light_NoActionBar)
        val compat = androidx.appcompat.widget.SearchView(themed)
        assertSuggests("appcompat SearchView", compat.findViewById(androidx.appcompat.R.id.search_src_text))
    }
}
