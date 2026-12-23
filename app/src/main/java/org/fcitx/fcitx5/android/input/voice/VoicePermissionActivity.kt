/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import android.Manifest
import android.app.KeyguardManager
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.provider.Settings
import androidx.activity.ComponentActivity
import androidx.activity.result.contract.ActivityResultContracts
import androidx.annotation.VisibleForTesting
import androidx.core.content.ContextCompat
import androidx.core.os.UserManagerCompat
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.core.EngineNotices
import org.fcitx.fcitx5.android.utils.appContext
import timber.log.Timber

/**
 * An input method cannot ask from its own window. Once refused for good the system shows no dialog and
 * refuses at once: then, and only then, the app's settings page.
 */
class VoicePermissionActivity : ComponentActivity() {

    private var refusedForGood = false
    // a refusal that comes back at once is the system's, no dialog shown
    private var askedAt = 0L

    private val ask = registerForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        // a dialog dismissed (Android 11+: a tap outside) is no refusal for good, though the system gives no rationale
        // after it either: only a refusal with no dialog opens the settings. Not on the first ask, whose dialog a double
        // tap on the microphone dismisses as it comes up
        val noDialog = SystemClock.uptimeMillis() - askedAt < NO_DIALOG_MS
        val mayAskAgain = shouldShowRequestPermissionRationale(Manifest.permission.RECORD_AUDIO)
        val settings = !granted && !mayAskAgain && refusedForGood && noDialog
        answered = !settings
        if (!granted && !mayAskAgain) {
            if (settings) {
                startActivity(
                    Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", packageName, null))
                        .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                )
            } else {
                // dismissed, or the system's refusal (a slow phone's, or refused in 试一试灵敏度 before), which showed nothing:
                // the two cannot be told apart
                main.postDelayed(needed, BACK_MS)
            }
        }
        finish()
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        main.removeCallbacks(blocked)
        main.removeCallbacks(needed)
        // rebuilt with the dialog up (a rotation, the dark theme): its answer is the user's, [askedAt] left at 0
        if (savedInstanceState != null) return
        VoiceFeature.refused("no microphone permission, its page shown")
        // not AppPrefs: a mark of what this device's system was asked, not a setting to back up or restore elsewhere
        val prefs = getSharedPreferences(PREFS, MODE_PRIVATE)
        refusedForGood = prefs.getBoolean(ASKED, false) &&
            !shouldShowRequestPermissionRationale(Manifest.permission.RECORD_AUDIO)
        prefs.edit().putBoolean(ASKED, true).apply()
        askedAt = SystemClock.uptimeMillis()
        ask.launch(Manifest.permission.RECORD_AUDIO)
    }

    // left with its dialog up, the page's task is brought forward when asked for again: nothing is created
    override fun onStart() {
        super.onStart()
        if (!main.hasCallbacks(blocked)) return
        main.removeCallbacks(blocked)
        VoiceFeature.refused("no microphone permission, its page shown again")
    }

    companion object {
        private const val PREFS = "voice"
        private const val ASKED = "microphone_asked"
        // a dialog the user answers takes longer than this; the system's own refusal comes back within it
        private const val NO_DIALOG_MS = 500L

        // the system pauses the app below first, waiting up to 500 ms for it
        @VisibleForTesting
        internal const val COMES_UP_MS = 1500L

        // a line to read through, as the themes' news
        private const val NOTICE_MS = 4000L

        // the field taking the focus back restarts its input, which puts a notice away
        private const val BACK_MS = 700L

        // allowed meanwhile in the system's settings, it is true no more
        private val needed = Runnable { if (!granted()) EngineNotices.failedIfShown(R.string.voice_permission_needed, NOTICE_MS) }

        private val main = Handler(Looper.getMainLooper())

        private val blocked = Runnable {
            VoiceFeature.refused("no microphone permission, its page blocked")
            needed.run()
        }

        private var answered = false

        /**
         * Whether the dialog was answered since last asked: its window put the keyboard away, and the system does not
         * bring it back below Android 12.
         */
        fun takeAnswered(): Boolean = answered.also { answered = false }

        private fun granted() =
            ContextCompat.checkSelfPermission(appContext, Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED

        /** Some systems (MIUI, ColorOS, OriginOS) drop an activity an input method starts, with no error: told by its not being created in time. */
        fun start(context: Context) {
            // before the first unlock the keyboard runs, this activity cannot; later, under a field over the lock screen,
            // it would come up behind the lock and put that field away
            if (!UserManagerCompat.isUserUnlocked(context) || context.getSystemService(KeyguardManager::class.java).isKeyguardLocked) {
                VoiceFeature.refused("no microphone permission, the phone locked")
                EngineNotices.failed(R.string.voice_permission_locked)
                return
            }
            if (main.hasCallbacks(blocked)) return VoiceFeature.refused("no microphone permission, its page on its way")
            answered = false
            main.removeCallbacks(needed)
            main.postDelayed(blocked, COMES_UP_MS)
            try {
                context.startActivity(
                    Intent(context, VoicePermissionActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                )
            } catch (@Suppress("TooGenericExceptionCaught") e: RuntimeException) {
                Timber.w(e, "voice permission page")
                main.removeCallbacks(blocked)
                blocked.run()
            }
        }
    }
}
