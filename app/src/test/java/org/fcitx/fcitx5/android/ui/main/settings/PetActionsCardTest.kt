/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings

import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.rs.RustPetActions
import org.fcitx.fcitx5.android.input.pet.PetActionStore
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.uat.PrefsRule
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class PetActionsCardTest {

    @get:Rule
    val prefs = PrefsRule()

    private val actions get() = AppPrefs.getInstance().internal.petActions

    // 全部恢复默认 says a later version's are kept: they are, though Snackbar's 撤销 is long gone
    @Test
    fun resetAllLeavesALaterVersionsGesturesAsTheyAre() {
        val later = "@9\ntap\tselect_all\nhold\tcopy"
        prefs.set(actions, later)
        PetActionsCard.resetAll()
        assertEquals(later, actions.getValue())
        prefs.set(actions, RustPetActions.Empty.with(PetActionStore.Gesture.TAP, KeyCommand.Copy).serialize())
        PetActionsCard.resetAll()
        assertTrue(RustPetActions.parse(actions.getValue()).isEmpty)
    }
}
