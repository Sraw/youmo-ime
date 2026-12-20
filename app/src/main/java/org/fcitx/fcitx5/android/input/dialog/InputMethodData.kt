/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2023 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.dialog

import org.fcitx.fcitx5.android.core.HostApi
import org.fcitx.fcitx5.android.core.InputMethodNames
import org.fcitx.fcitx5.android.input.FcitxInputMethodService
import org.fcitx.fcitx5.android.utils.inputMethodManager

data class InputMethodData(
    val uniqueName: String,
    val name: String,
    val ime: Boolean
) {
    companion object {
        suspend fun resolve(fcitx: HostApi, context: FcitxInputMethodService): List<InputMethodData> {
            val enabled = context.switchable(fcitx.enabledIme())
                .map { InputMethodData(it.uniqueName, InputMethodNames.of(context, it), false) }
                .toMutableList()
            enabled += context.inputMethodManager.enabledInputMethodList
                .filter { it.packageName != context.packageName }
                .map {
                    val label = it.loadLabel(context.packageManager).toString()
                    InputMethodData(it.id, label, true)
                }
            return enabled.toList()
        }
    }
}
