/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.app.KeyguardManager
import android.content.ActivityNotFoundException
import android.content.ContextWrapper
import android.content.pm.PackageManager.PERMISSION_DENIED
import android.content.pm.PackageManager.PERMISSION_GRANTED
import android.content.Intent
import android.os.UserManager
import android.text.InputType
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.EngineNotices
import org.fcitx.fcitx5.android.input.voice.VoiceFeature
import org.fcitx.fcitx5.android.input.voice.VoicePermissionActivity
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import timber.log.Timber

/** Voice asked for without the microphone's permission. Robolectric starts no activity by itself: not built here, the page was blocked. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class VoicePermissionUatTest : VoiceTapUat() {

    private val said = mutableListOf<Triple<String, Boolean, Long?>>()
    private val refused = mutableListOf<String>()

    private val log = object : Timber.Tree() {
        override fun log(priority: Int, tag: String?, message: String, t: Throwable?) {
            if (message.startsWith("voice refused: ")) refused += message.removePrefix("voice refused: ")
        }
    }

    @Before
    fun listen() {
        h.start()
        EngineNotices.sayer = object : EngineNotices.Sayer {
            override fun say(message: String, steady: Boolean) = say(message, steady, null)
            override fun say(message: String, steady: Boolean, ms: Long?) = said.add(Triple(message, steady, ms))
        }
        Timber.plant(log)
    }

    @After
    fun unlisten() {
        Timber.uproot(log)
        EngineNotices.sayer = null
    }

    private val app get() = RuntimeEnvironment.getApplication()

    private fun asked() = generateSequence { shadowOf(app).nextStartedActivity }
        .count { it.component?.className == VoicePermissionActivity::class.java.name }

    private fun holdSpace() {
        val space = h.keyNamed("space")
        val f = h.finger(space, h.at(space))
        h.advance(700)
        f.up(h.at(space))
    }

    private fun pastTheWait() = h.advance(VoicePermissionActivity.COMES_UP_MS + 100)

    private val blocked get() = Triple(string(R.string.voice_permission_needed), true, 4000L)

    @Test
    @Uat("VO-90")
    fun aPageThatDoesNotComeUpIsSaidAboveTheKeys() {
        tapMic()
        assertEquals(1, asked())
        assertEquals("not before the page had its time", emptyList<Any>(), said)
        pastTheWait()
        assertEquals(listOf(blocked), said)
        assertEquals(listOf("no microphone permission, its page blocked"), refused)
        assertEquals(0, voice.opened)
        holdSpace()
        pastTheWait()
        assertEquals("asked for and said again", listOf(1, 2), listOf(asked(), said.size))
    }

    @Test
    @Uat("VO-90")
    fun aPageThatComesUpIsSaidNothingOver() {
        tapMic()
        Robolectric.buildActivity(VoicePermissionActivity::class.java).setup()
        pastTheWait()
        assertEquals(emptyList<Any>(), said)
        assertEquals(listOf("no microphone permission, its page shown"), refused)
    }

    // the dialog's window put the keyboard away, and below Android 12 the system leaves it so
    @Test
    @Uat("VO-01")
    fun theKeyboardComesBackToTheFieldTheMicrophoneWasAskedForInAndToNoOther() {
        var shown = 0
        h.service.showSelf = { shown++ }
        fun answered(granted: Boolean) {
            holdSpace()
            val page = Robolectric.buildActivity(VoicePermissionActivity::class.java).setup().get()
            h.finish()
            val request = shadowOf(page).lastRequestedPermission
            @Suppress("DEPRECATION")
            page.onRequestPermissionsResult(request.requestCode, request.requestedPermissions, intArrayOf(if (granted) PERMISSION_GRANTED else PERMISSION_DENIED))
        }
        h.start(fieldId = 7)
        answered(granted = false)
        assertEquals("not before the field has the focus again", 0, shown)
        h.start(fieldId = 7)
        assertEquals("refused", 1, shown)
        answered(granted = true)
        h.start(fieldId = 8)
        h.start(fieldId = 7)
        assertEquals("another field came first", 1, shown)
        h.finish()
        h.start(fieldId = 7)
        assertEquals("nothing asked", 1, shown)
        answered(granted = true)
        h.advance(VoicePermissionActivity.COMES_BACK_MS)
        h.start(fieldId = 7)
        assertEquals("the user long gone elsewhere", 1, shown)
        // a web page's field, which no id tells from the page's others
        h.start(fieldId = -1)
        answered(granted = true)
        h.start(fieldId = -1, packageName = "org.example.other")
        assertEquals("another app's", 1, shown)
        h.start(fieldId = -1)
        assertEquals("not the first since", 1, shown)
        answered(granted = true)
        h.start(fieldId = -1)
        assertEquals("the first to start, at once", 2, shown)
    }

    @Test
    @Uat("VO-90")
    fun aSecondPressWhileTheFirstWaitsIsOneNotice() {
        tapMic()
        holdSpace()
        pastTheWait()
        assertEquals(1, asked())
        assertEquals(listOf(blocked), said)
        assertEquals(listOf("no microphone permission, its page on its way", "no microphone permission, its page blocked"), refused)
    }

    @Test
    fun aPageRefusedWithAnErrorIsSaidAtOnce() {
        VoicePermissionActivity.start(object : ContextWrapper(app) {
            override fun startActivity(intent: Intent?) = throw ActivityNotFoundException()
        }, null)
        h.advance(0)
        assertEquals(listOf(blocked), said)
        pastTheWait()
        assertEquals(1, said.size)
    }

    @Test
    @Uat("VO-90")
    fun beforeTheFirstUnlockItSaysWhenVoiceWorks() {
        shadowOf(app.getSystemService(UserManager::class.java)).setUserUnlocked(false)
        tapMic()
        pastTheWait()
        assertEquals(0, asked())
        assertEquals(listOf(string(R.string.voice_permission_locked)), said.map { it.first })
        assertEquals(listOf("no microphone permission, the phone locked"), refused)
    }

    // an app's field over the lock screen
    @Test
    @Uat("VO-90")
    fun overTheLockScreenNoPageComesUpBehindIt() {
        shadowOf(app.getSystemService(KeyguardManager::class.java)).setKeyguardLocked(true)
        tapMic()
        pastTheWait()
        assertEquals(0, asked())
        assertEquals(listOf(string(R.string.voice_permission_locked)), said.map { it.first })
    }

    @Test
    @Uat("VO-90")
    fun withThePermissionVoiceStartsAndSaysNothing() {
        allowMicrophone()
        tapMic()
        pastTheWait()
        assertTrue(talking)
        assertEquals(0, asked())
        assertEquals(emptyList<Any>(), said)
        assertEquals(emptyList<String>(), refused)
    }

    @Test
    fun aPasswordFieldIsSilentAndLogged() {
        h.start(InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD)
        holdSpace()
        VoiceFeature.tap(h.inputView) {}
        pastTheWait()
        assertEquals(emptyList<Any>(), said)
        assertEquals(listOf("a password field", "a password field"), refused)
    }
}
