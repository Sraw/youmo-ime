/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android

import org.fcitx.fcitx5.android.engine.rs.ffi.BackupLocal
import org.junit.Assert.assertNotSame
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/**
 * contract: Robolectric's lookup of [SharedBindingConfigurer] by its services file and the generated binding's package,
 * which drift apart unseen: the failures come later, by test order, as an "Invalid handle".
 */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class SharedBindingConfigurerTest {
    @Test
    fun theGeneratedBindingIsTheJvmsNotTheSandboxs() {
        val sandbox = javaClass.classLoader!!
        val binding = BackupLocal::class.java.classLoader
        assertTrue(sandbox.javaClass.name, sandbox.javaClass.name.endsWith("SandboxClassLoader"))
        assertNotSame(sandbox, binding)
        assertTrue(binding?.javaClass?.name.toString(), binding?.javaClass?.name?.endsWith("SandboxClassLoader") != true)
    }
}
