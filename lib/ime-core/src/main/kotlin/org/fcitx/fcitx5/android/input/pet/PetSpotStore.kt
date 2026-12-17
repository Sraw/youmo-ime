/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.pet

import org.fcitx.fcitx5.android.input.pet.PetPlacement.Spot

/** Where the user dragged the pet (`pet_spots`, an app setting kept across themes): [HEADER] then `<port|land>-<docked|floating><TAB>x<TAB>y` lines. */
object PetSpotStore {
    data class Where(val landscape: Boolean, val floating: Boolean)

    const val HEADER = "@1"
}
