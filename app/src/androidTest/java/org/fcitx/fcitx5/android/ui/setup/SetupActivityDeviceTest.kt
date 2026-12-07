/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.setup

import android.content.Intent
import android.widget.Button
import androidx.test.core.app.ActivityScenario
import androidx.test.platform.app.InstrumentationRegistry
import org.fcitx.fcitx5.android.DeviceKeyboards
import org.fcitx.fcitx5.android.R
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Test

/**
 * MainActivity checks on every resume, so a back that did not keep it away would bring it straight back. On a device: the
 * system steps here read the system's real input-method state (enabled, selected), which the JVM tests only shadow.
 */
class SetupActivityDeviceTest {

    private val keyboards = DeviceKeyboards.save()

    // this app's keyboard enabled opens the guide past its system steps, where back is 上一步
    @Before
    fun reset() {
        keyboards.disableThis()
        SetupActivity.skipped = false
    }

    @After
    fun forget() {
        SetupActivity.skipped = false
        keyboards.putBack()
    }

    @Test
    fun shownItIsNotSkippedAndBackSkipsIt() {
        val seen = mutableListOf<Boolean>()
        launch {
            seen += SetupActivity.skipped
            it.onBackPressedDispatcher.onBackPressed()
            seen += SetupActivity.skipped
            seen += it.isFinishing
        }
        assertEquals(listOf(false, true, true), seen)
    }

    @Test
    fun theSkipButtonSkipsIt() {
        val seen = mutableListOf<Boolean>()
        launch {
            it.findViewById<Button>(R.id.skip_button).performClick()
            seen += SetupActivity.skipped
            seen += it.isFinishing
        }
        assertEquals(listOf(true, true), seen)
    }

    private val context get() = InstrumentationRegistry.getInstrumentation().targetContext

    private fun launch(intent: Intent = SetupActivity.system(context), action: (SetupActivity) -> Unit) {
        ActivityScenario.launch<SetupActivity>(intent).use { scenario ->
            scenario.onActivity { action(it) }
        }
    }
}
