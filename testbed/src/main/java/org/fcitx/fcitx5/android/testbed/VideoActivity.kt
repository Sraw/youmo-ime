/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.testbed

import android.annotation.TargetApi
import android.app.Activity
import android.content.pm.ActivityInfo
import android.graphics.Color
import android.os.Build
import android.os.Bundle
import android.text.InputType
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.WindowInsets
import android.view.WindowInsetsController
import android.view.WindowManager
import android.view.inputmethod.EditorInfo
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.TextView
import org.json.JSONObject

/**
 * A fullscreen landscape video with a 弹幕 bar at the bottom (Bilibili's): status and navigation bars hidden, drawn into
 * the cutout. `--ez upright true` holds it upright (a browser without its status bar), `--ez light true` makes it white.
 * `--es mode once` keeps the keyboard's height as first reported while it shows, as apps that cache it do;
 * otherwise the bar follows every inset. Each IME inset goes to logcat (tag Testbed, field `video_input`, event `ime`).
 */
class VideoActivity : Activity() {
    private val log = EventLog("video")
    private lateinit var bar: LinearLayout
    private var once = false
    // the height kept while the keyboard shows (mode once); 0: hidden
    private var kept = 0

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        once = intent.getStringExtra("mode") == "once"
        if (intent.getBooleanExtra("upright", false)) requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_PORTRAIT
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            window.attributes = window.attributes.apply {
                layoutInDisplayCutoutMode = WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES
            }
        }
        val root = FrameLayout(this).apply { setBackgroundColor(if (intent.getBooleanExtra("light", false)) Color.WHITE else Color.BLACK) }
        root.addView(TextView(this).apply {
            text = "全屏视频（${if (once) "键盘高度只取第一次" else "跟着键盘高度"}）"
            setTextColor(Color.GRAY)
            gravity = Gravity.CENTER
        }, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
        val input = TbEdit(this, "video_input", log).apply {
            hint = "发个友善的弹幕见证当下"
            setHintTextColor(Color.GRAY)
            setTextColor(Color.BLACK)
            setBackgroundColor(Color.WHITE)
            inputType = InputType.TYPE_CLASS_TEXT
            imeOptions = EditorInfo.IME_ACTION_SEND or EditorInfo.IME_FLAG_NO_EXTRACT_UI or EditorInfo.IME_FLAG_NO_FULLSCREEN
        }
        bar = LinearLayout(this).apply {
            setBackgroundColor(Color.rgb(0xFB, 0x72, 0x99))
            setPadding(dp(8), dp(6), dp(8), dp(6))
            addView(input, LinearLayout.LayoutParams(0, dp(BAR_INPUT_DP), 1f))
        }
        root.addView(bar, FrameLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT, Gravity.BOTTOM))
        setContentView(root)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) follow(root)
    }

    @TargetApi(Build.VERSION_CODES.R)
    private fun follow(root: View) {
        window.setDecorFitsSystemWindows(false)
        window.insetsController?.apply {
            hide(WindowInsets.Type.systemBars())
            systemBarsBehavior = WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        }
        root.setOnApplyWindowInsetsListener { _, insets ->
            val ime = insets.getInsets(WindowInsets.Type.ime()).bottom
            val shown = insets.isVisible(WindowInsets.Type.ime())
            kept = when {
                ime == 0 -> 0
                once && kept > 0 -> kept
                else -> ime
            }
            bar.translationY = -(if (once) kept else ime).toFloat()
            log.event("video_input", "ime", JSONObject().put("bottom", ime).put("visible", shown).put("barAt", kept)
                .put("detail", "ime=$ime visible=$shown kept=$kept"))
            insets
        }
    }

    private companion object {
        const val BAR_INPUT_DP = 36
    }
}
