/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input

import org.fcitx.fcitx5.android.engine.rs.RustAddressLearning
import org.fcitx.fcitx5.android.engine.rs.RustClearedText
import org.fcitx.fcitx5.android.engine.rs.RustLineRush
import org.fcitx.fcitx5.android.engine.rs.RustStickyNumbers
import org.fcitx.fcitx5.android.engine.rs.RustTakenKey
import org.fcitx.fcitx5.android.uat.withLibraryThrowing
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

@RunWith(RobolectricTestRunner::class)
class ServiceLibraryTest {

    // made with the service, on the main thread: the library would load there
    @Test
    fun whatIsMadeWithTheServiceDoesNotAskForTheLibrary() {
        withLibraryThrowing {
            RustStickyNumbers()
            RustClearedText()
            RustLineRush()
            RustTakenKey()
            RustAddressLearning()
            HardwareKeyboard({}, { true }, { true }, { InputMethodQuickSwitch("", { true }, {}) })
        }
    }
}
