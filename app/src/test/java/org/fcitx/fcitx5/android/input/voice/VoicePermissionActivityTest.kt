/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import android.Manifest
import android.content.pm.PackageManager
import android.os.Looper
import android.provider.Settings
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.core.EngineNotices
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.android.controller.ActivityController
import org.robolectric.annotation.Config
import java.time.Duration

/** No rationale (Robolectric's default): the refusal opens the app's settings page only when the system refused with no dialog. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class VoicePermissionActivityTest {

    private val app get() = RuntimeEnvironment.getApplication()

    private fun started(): ActivityController<VoicePermissionActivity> {
        val c = Robolectric.buildActivity(VoicePermissionActivity::class.java).setup()
        drainStarted()
        return c
    }

    private fun drainStarted() {
        while (shadowOf(app).nextStartedActivity != null) Unit
    }

    @Suppress("DEPRECATION")
    private fun refuse(activity: VoicePermissionActivity, asked: VoicePermissionActivity = activity) {
        val request = shadowOf(asked).lastRequestedPermission
        assertNotNull("the microphone was asked for", request)
        activity.onRequestPermissionsResult(
            request.requestCode,
            arrayOf(Manifest.permission.RECORD_AUDIO),
            intArrayOf(PackageManager.PERMISSION_DENIED),
        )
        shadowOf(Looper.getMainLooper()).idle()
    }

    @Test
    fun anAskRefusedAtOnceOpensTheSettings() {
        val c = started()
        refuse(c.get())
        val settings = shadowOf(app).nextStartedActivity
        assertEquals(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, settings?.action)
        assertTrue(c.get().isFinishing)
    }

    @Test
    fun aDialogDismissedAfterAWhileOpensNothingAndIsSaidOnTheKeyboard() {
        EngineNotices.forgetToldOnce()
        val said = mutableListOf<String>()
        EngineNotices.sayer = EngineNotices.Sayer { message, _ -> said.add(message) }
        val c = started()
        shadowOf(Looper.getMainLooper()).idleFor(Duration.ofMillis(600))
        refuse(c.get())
        assertNull(shadowOf(app).nextStartedActivity)
        assertTrue(c.get().isFinishing)
        shadowOf(Looper.getMainLooper()).idleFor(Duration.ofSeconds(1))
        assertEquals(listOf(app.getString(R.string.voice_permission_needed)), said)
    }

    @After
    fun noKeyboard() {
        EngineNotices.sayer = null
        EngineNotices.forgetToldOnce()
    }

    @Test
    fun rebuiltWithTheDialogUpKeepsWhatItKnewAndOpensNothing() {
        // the clock past NO_DIALOG_MS since boot, as a device's always is (a rebuilt one counts from 0)
        shadowOf(Looper.getMainLooper()).idleFor(Duration.ofSeconds(1))
        val c = started()
        // the system holds the request across the rebuild: asked by the first, answered to the rebuilt
        val first = c.get()
        c.recreate()
        drainStarted()
        // the dialog was up before the rebuild: the user's answer, not the system's; no settings page
        refuse(c.get(), asked = first)
        assertNull(shadowOf(app).nextStartedActivity)
    }
}
