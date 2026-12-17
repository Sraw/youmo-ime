/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.host

/** fcitx's `InputMethodSwitchedReason`; the app's `SwitchInputMethodEvent.Reason` reads it by ordinal, so keep the order. */
enum class SwitchReason { Trigger, Deactivate, AltTrigger, Activate, Enumerate, GroupChange, CapabilityChanged, Other }

/** fcitx's `InputMethodGroup`: a context starts on the first and toggles to the default. */
class ImGroup private constructor(val name: String, val inputMethods: List<String>, val defaultInputMethod: String) {

    /** `InputMethodGroup::setDefaultInputMethod`: never the first while there is a second (toggling would do nothing). */
    fun withDefault(im: String): ImGroup {
        val default = when {
            im in inputMethods -> if (inputMethods.size > 1 && inputMethods[0] == im) inputMethods[1] else im
            inputMethods.size > 1 -> inputMethods[1]
            else -> inputMethods.firstOrNull().orEmpty()
        }
        return ImGroup(name, inputMethods, default)
    }

    /** `InputMethodManager::setGroup` as `setEnabledInputMethods` builds it: unavailable ones dropped, the default kept if listed. */
    fun withInputMethods(list: List<String>, available: Set<String>): ImGroup =
        ImGroup(name, list.filter { it in available }, "").withDefault(defaultInputMethod)

    companion object {
        const val KEYBOARD_US = "keyboard-us"

        fun of(name: String, inputMethods: List<String>, defaultInputMethod: String = "") =
            ImGroup(name, inputMethods, "").withDefault(defaultInputMethod)
    }
}
