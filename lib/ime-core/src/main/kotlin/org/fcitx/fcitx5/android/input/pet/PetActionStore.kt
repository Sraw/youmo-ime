/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.pet

/** What tapping, double-tapping and swiping the pet run (`pet_actions`, an app setting): [HEADER] then `gesture<TAB>command key` lines. */
object PetActionStore {
    enum class Gesture(val id: String) { TAP("tap"), DOUBLE("double"), SWIPE("swipe") }

    const val HEADER = "@1"
}
