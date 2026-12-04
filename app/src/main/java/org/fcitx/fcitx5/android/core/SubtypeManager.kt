/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2023 Fcitx5 for Android Contributors
 */

package org.fcitx.fcitx5.android.core

import android.os.Build
import android.view.inputmethod.InputMethodManager
import android.view.inputmethod.InputMethodSubtype
import androidx.annotation.RequiresApi
import org.fcitx.fcitx5.android.utils.InputMethodUtil

/**
 * The system lists this keyboard once, by input_method.xml's one subtype: a subtype an input method each made its
 * picker list the keyboard two or three times. The system keeps those an older version added till told otherwise.
 */
object SubtypeManager {

    /** The input method an older version's subtype named; null for input_method.xml's own. */
    fun inputMethodOf(subtype: InputMethodSubtype): String? {
        return subtype.extraValue.ifEmpty { null }
    }

    fun addedBefore(subtypes: List<InputMethodSubtype>): Boolean = subtypes.any { inputMethodOf(it) != null }

    /** Asks nothing of the system while none is left, so a start costs one read. */
    @RequiresApi(Build.VERSION_CODES.UPSIDE_DOWN_CAKE)
    fun clearAdded(imm: InputMethodManager): Boolean {
        val id = InputMethodUtil.componentName
        val info = imm.inputMethodList.firstOrNull { it.id == id } ?: return false
        if (!addedBefore(List(info.subtypeCount, info::getSubtypeAt))) return false
        // deprecated, still the only way to drop added subtypes; an empty list is the system's default again
        @Suppress("DEPRECATION")
        imm.setAdditionalInputMethodSubtypes(id, emptyArray())
        imm.setExplicitlyEnabledInputMethodSubtypes(id, IntArray(0))
        return true
    }
}
