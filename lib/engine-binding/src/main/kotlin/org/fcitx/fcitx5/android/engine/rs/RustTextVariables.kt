/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.core.CoreLog
import org.fcitx.fcitx5.android.engine.phrase.TextVariables
import org.fcitx.fcitx5.android.engine.rs.ffi.customPhraseForm
import org.fcitx.fcitx5.android.engine.rs.ffi.customPhraseValue
import org.fcitx.fcitx5.android.engine.rs.ffi.textVariablesExpand
import java.util.Calendar

/** The engine's own filling in, lunar calendar included; the template as written where the library does not load. */
object RustTextVariables : TextVariables.Fill {
    // asked again at each change of a text field: said once
    @Volatile
    private var said = false

    override fun at(template: String, now: Calendar): String = orAsWritten(template) { textVariablesExpand(template.wellFormed(), clockNumber(now)) }

    /** A custom phrase's [value] as its editor shows it, and whether 使用变量 is ticked. */
    fun phraseForm(value: String): Pair<String, Boolean> = customPhraseForm(value.wellFormed()).let { it.text to it.ticked }

    /** What the editor's text is stored as. */
    fun phraseValue(text: String, ticked: Boolean): String = customPhraseValue(text.wellFormed(), ticked)

    internal fun orAsWritten(template: String, fill: () -> String): String = try {
        fill()
    } catch (e: LinkageError) {
        if (!said) CoreLog.e("the variables' library did not load: $e")
        said = true
        template
    }
}
