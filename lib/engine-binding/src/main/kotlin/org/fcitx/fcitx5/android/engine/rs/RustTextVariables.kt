/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.engine.phrase.TextVariables
import org.fcitx.fcitx5.android.engine.rs.ffi.textVariablesExpand
import java.util.Calendar

/** The engine's own filling in, lunar calendar included. Throws a [LinkageError] where the library does not load. */
object RustTextVariables : TextVariables.Fill {
    override fun at(template: String, now: Calendar): String = textVariablesExpand(template.wellFormed(), clockNumber(now))
}
