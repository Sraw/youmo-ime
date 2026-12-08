/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import android.content.Context
import android.graphics.drawable.GradientDrawable
import android.os.Handler
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.TextView
import androidx.annotation.StringRes
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.engine.rs.RustMotion
import org.fcitx.fcitx5.android.utils.motionSettings
import splitties.dimensions.dp

/** In one place so the held and tapped cards stay alike: the held card's going once kept its hint under a failure. */
internal object VoiceCard {

    fun heard(ctx: Context, theme: Theme) = TextView(ctx).apply {
        textSize = 18f
        gravity = Gravity.CENTER or Gravity.BOTTOM
        VoiceStyle.heard(this)
        setTextColor(theme.keyTextColor)
    }

    /** 正在听 once the microphone is really on and the models in ([VoiceCardStatus]), not as the talk starts */
    fun status(ctx: Context, theme: Theme) = TextView(ctx).apply {
        textSize = 15f
        gravity = Gravity.CENTER
        setTextColor(theme.keyTextColor)
        setText(R.string.voice_hold_preparing)
    }

    fun hint(ctx: Context, theme: Theme, @StringRes text: Int) = TextView(ctx).apply {
        textSize = 12f
        gravity = Gravity.CENTER
        setTextColor(theme.altKeyTextColor)
        setText(text)
    }

    fun recognizing(status: TextView, hint: TextView, wave: VoiceWaveView, shown: VoiceCardStatus<Int>) {
        shown.recognizing()
        status.setText(R.string.voice_hold_recognizing)
        hint.visibility = View.INVISIBLE
        wave.active = false
        wave.loading = false
    }

    /** No longer taking touches, so the keys under it get the next press; the hint, no longer true, taken away. */
    fun ended(card: View, status: TextView, hint: TextView, main: Handler, @StringRes message: Int?) {
        card.isClickable = false
        message?.let {
            status.setText(it)
            hint.visibility = View.INVISIBLE
        }
        fadeOut(card, main, message)
    }

    fun wave(ctx: Context, color: Int) = VoiceWaveView(ctx).apply {
        this.color = color
        active = true
        still = !RustMotion.animates(motionSettings())
    }

    /** The status line as [shown] says, the wave pulsing while the models load. */
    fun show(status: TextView, wave: VoiceWaveView, shown: VoiceCardStatus<Int>) {
        status.setText(
            when (shown.line) {
                VoiceCardStatus.Line.CANCEL -> R.string.voice_hold_cancel
                VoiceCardStatus.Line.NOTICE -> shown.notice ?: R.string.voice_hold_listening
                VoiceCardStatus.Line.SILENT -> R.string.voice_hold_silent
                VoiceCardStatus.Line.LOADING -> R.string.voice_hold_loading
                VoiceCardStatus.Line.LISTENING -> R.string.voice_hold_listening
                VoiceCardStatus.Line.PREPARING -> R.string.voice_hold_preparing
            },
        )
        wave.loading = shown.loads
    }

    /** [now]: the microphone come on with the models in, felt as a short vibration. */
    fun cue(card: View, status: TextView, wave: VoiceWaveView, shown: VoiceCardStatus<Int>, now: Boolean) {
        if (now) VoiceStyle.vibrate(card, cue = true)
        show(status, wave, shown)
    }

    fun pill(ctx: Context, wave: View, color: Int) = FrameLayout(ctx).apply {
        background = GradientDrawable().apply {
            cornerRadius = ctx.dp(PILL_HEIGHT / 2).toFloat()
            setColor(color)
        }
        addView(wave, FrameLayout.LayoutParams(ctx.dp(WAVE_WIDTH), ctx.dp(WAVE_HEIGHT), Gravity.CENTER))
    }

    fun pillParams(ctx: Context) = LinearLayout.LayoutParams(ctx.dp(PILL_WIDTH), ctx.dp(PILL_HEIGHT)).apply { topMargin = ctx.dp(PILL_GAP) }

    fun fadeOut(card: View, main: Handler, message: Int?) {
        main.postDelayed({
            card.animate().alpha(0f).setDuration(VoiceStyle.ANIMATE_MS).withEndAction { (card.parent as? ViewGroup)?.removeView(card) }.start()
        }, if (message != null) VoiceSession.MESSAGE_MS else 0L)
    }

    private const val PILL_WIDTH = 168
    private const val PILL_HEIGHT = 52
    private const val PILL_GAP = 8
    private const val WAVE_WIDTH = 104
    private const val WAVE_HEIGHT = 32
}
