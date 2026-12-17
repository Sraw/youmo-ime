/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.core

import org.junit.Assert.assertNull
import org.junit.Test

class NativeCpuLoadTest {
    @Test
    fun aLibraryThatDoesNotLoadIsNone() {
        assertNull(NativeCpu.loaded)
    }
}
