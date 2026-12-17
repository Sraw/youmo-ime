/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import android.Manifest
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.provider.Settings
import androidx.activity.ComponentActivity
import androidx.activity.result.contract.ActivityResultContracts
import androidx.annotation.VisibleForTesting
import androidx.core.os.UserManagerCompat
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.core.EngineNotices
import timber.log.Timber

/**
 * An input method cannot ask from its own window. Once refused for good the system shows no dialog and
 * refuses at once: then, and only then, the app's settings page.
 */
class VoicePermissionActivity : ComponentActivity() {

    // a refusal that comes back at once is the system's, no dialog shown
    private var askedAt = 0L

    private val ask = registerForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        // a dialog dismissed (Android 11+: a tap outside) is no refusal for good, though the system gives no rationale
        // after it either: only a refusal with no dialog opens the settings. This page's first ask too: refused for
        // good in 试一试灵敏度 beforehand, it would end with nothing seen
        val noDialog = SystemClock.uptimeMillis() - askedAt < NO_DIALOG_MS
        val mayAskAgain = shouldShowRequestPermissionRationale(Manifest.permission.RECORD_AUDIO)
        if (!granted && !mayAskAgain) {
            if (noDialog) {
                startActivity(
                    Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", packageName, null))
                        .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                )
            } else {
                // dismissed, or a slow phone's refusal with no dialog: the two cannot be told apart, and the second showed nothing
                main.postDelayed(needed, BACK_MS)
            }
        }
        finish()
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        main.removeCallbacks(blocked)
        // rebuilt with the dialog up (a rotation, the dark theme): its answer is the user's, [askedAt] left at 0
        if (savedInstanceState != null) return
        VoiceFeature.refused("no microphone permission, its page shown")
        askedAt = SystemClock.uptimeMillis()
        ask.launch(Manifest.permission.RECORD_AUDIO)
    }

    companion object {
        // a dialog the user answers takes longer than this; the system's own refusal comes back within it
        private const val NO_DIALOG_MS = 500L

        // the system pauses the app below first, waiting up to 500 ms for it
        @VisibleForTesting
        internal const val COMES_UP_MS = 1500L

        // a line to read through, as the themes' news
        private const val NOTICE_MS = 4000L

        // the field taking the focus back restarts its input, which puts a notice away
        private const val BACK_MS = 700L

        private val needed = Runnable { EngineNotices.toldUntilSeen(R.string.voice_permission_needed, ms = NOTICE_MS) }

        private val main = Handler(Looper.getMainLooper())

        private val blocked = Runnable {
            VoiceFeature.refused("no microphone permission, its page blocked")
            EngineNotices.failed(R.string.voice_permission_needed, NOTICE_MS)
        }

        /** Some systems (MIUI, ColorOS, OriginOS) drop an activity an input method starts, with no error: told by its not being created in time. */
        fun start(context: Context) {
            // before the first unlock the keyboard runs, this activity cannot
            if (!UserManagerCompat.isUserUnlocked(context)) {
                VoiceFeature.refused("no microphone permission, the phone not unlocked yet")
                EngineNotices.failed(R.string.voice_permission_locked)
                return
            }
            if (main.hasCallbacks(blocked)) return VoiceFeature.refused("no microphone permission, its page on its way")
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
