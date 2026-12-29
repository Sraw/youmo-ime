/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.status

import android.app.AlertDialog
import android.content.Context
import android.view.View
import android.widget.ListPopupWindow
import androidx.annotation.StringRes
import androidx.annotation.VisibleForTesting
import androidx.lifecycle.lifecycleScope
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.core.InputMethodNames
import org.fcitx.fcitx5.android.core.engineMissing
import org.fcitx.fcitx5.android.daemon.HostConnection
import org.fcitx.fcitx5.android.daemon.launchOnReady
import org.fcitx.fcitx5.android.data.InputFeedbacks
import org.fcitx.fcitx5.android.data.InputFeedbacks.InputFeedbackMode
import org.fcitx.fcitx5.android.data.Restores
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.learn.control.LearningOp
import org.fcitx.fcitx5.android.engine.reading.ReadingStyle
import org.fcitx.fcitx5.android.engine.rs.RustBarRules
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.host.StatusEntry
import org.fcitx.fcitx5.android.input.FcitxInputMethodService
import org.fcitx.fcitx5.android.input.IconMenu
import org.fcitx.fcitx5.android.input.OpenMenu
import org.fcitx.fcitx5.android.input.bar.ToolbarButton
import org.fcitx.fcitx5.android.input.bar.WordHint
import org.fcitx.fcitx5.android.input.keyboard.KeyboardArea
import org.fcitx.fcitx5.android.input.keyboard.KeyboardPicker
import org.fcitx.fcitx5.android.input.keyboard.KeyboardStyles
import org.fcitx.fcitx5.android.input.keyboard.KeyboardWindow
import org.fcitx.fcitx5.android.input.learning.clearAndTell
import org.fcitx.fcitx5.android.input.learning.clearedAny
import org.fcitx.fcitx5.android.input.learning.clearedFrom
import org.fcitx.fcitx5.android.input.wm.InputWindowManager
import org.fcitx.fcitx5.android.utils.AppUtil
import java.time.LocalTime
import java.time.ZonedDateTime

/** The panel and the bar's buttons call the same, so a button and its entry never differ. */
class PanelActions(
    private val context: Context,
    private val service: FcitxInputMethodService,
    private val fcitx: HostConnection,
    scope: CoroutineScope,
    private val windowManager: InputWindowManager,
) {

    private val useHabits = AppPrefs.getInstance().internal.useHabits

    val habitsOn get() = useHabits.getValue()

    // each shape its own 键盘样式: not the screen there is now, a turn's view not yet made
    private val screen get() = service.rebuilds.screenBuilt ?: KeyboardArea.screen(context)

    val floating get() = KeyboardStyles.of(screen).floating

    val oneHanded get() = KeyboardStyles.of(screen).oneHanded

    // floating, one-handed is of no use. Split, one-handed over it, and off is split again
    val oneHandedOffered get() = !floating

    private val menu = OpenMenu()

    @VisibleForTesting
    internal val shownMenu: ListPopupWindow? get() = menu.shown

    // as the keyboard last heard of it (asking fcitx would block)
    private val keyboardPicker by lazy { KeyboardPicker(context) { fcitx.cached { inputMethodEntryCached }.uniqueName } }

    val keyboardsOffered get() = keyboardPicker.offers()

    fun activate(action: StatusEntry) {
        fcitx.launchOnReady { it.activateAction(action.id) }
    }

    fun inputMethodSettings() = fcitx.cached { inputMethodEntryCached }.let {
        AppUtil.launchMainToInputMethodConfig(context, it.uniqueName, InputMethodNames.of(context, it))
    }

    fun keys() = AppUtil.launchMainToKeyboard(context)

    fun themes() = AppUtil.launchMainToThemeList(context)

    // split to or from it the input view is made anew, on its letters already: this one attaches nothing; from the
    // bar TalkBack's focus goes back to the new view's button
    fun toggleOneHanded(fromBar: Boolean = false) {
        val s = screen
        val madeBefore = KeyboardStyles.madeWith(s)
        if (fromBar) service.rebuilds.focusAfterStyleRebuild = ToolbarButton.OneHanded
        try {
            KeyboardStyles.toggleOneHanded(s)
        } finally {
            service.rebuilds.focusAfterStyleRebuild = null
        }
        val rebuilt = KeyboardStyles.madeWith(s) != madeBefore
        if (!fromBar && !rebuilt) windowManager.attachWindow(KeyboardWindow)
    }

    // the input view is made anew for it, on the letters
    fun toggleFloating() = KeyboardStyles.toggleFloating(screen)

    // the app's preference (read when the engine is made), and the engine told now
    fun toggleHabits() {
        val on = !useHabits.getValue()
        useHabits.setValue(on)
        fcitx.launchOnReady { it.learning(LearningOp.UseHabits(on)) }
        // nothing on the bar shows which
        service.say(if (on) R.string.learning_habits_on_said else R.string.learning_habits_off_said)
    }

    // the engine's sessions are made anew for it: what is half typed goes in as typed first
    fun toggleWordHint(flipped: () -> Unit = {}) {
        val address = service.inAddressField
        service.postFcitxJob {
            with(service) { commitAndReset(address) }
            val values = WordHint.flipped(imOptions(InputMethodCatalog.ENGLISH))
            setImOptions(InputMethodCatalog.ENGLISH, values)
            withContext(Dispatchers.Main) {
                service.say(if (WordHint.on(values)) R.string.word_hint_on else R.string.word_hint_off_said)
                flipped()
            }
        }
    }

    /** 候选词注音 off, or on in the style it last had: the settings page's own, pinyin's for every input method. The view is made anew for it. */
    fun toggleCandidateReading() = fcitx.launchOnReady { host ->
        val last = AppPrefs.getInstance().internal.lastCandidateReading
        val now = host.imOptions(InputMethodCatalog.PINYIN)?.get(EngineSettings.CANDIDATE_READING).orEmpty()
        val to = RustBarRules.readingFlipped(now, last.getValue())
        host.setImOptions(InputMethodCatalog.PINYIN, mapOf(EngineSettings.CANDIDATE_READING to to))
        withContext(Dispatchers.Main) {
            if (to == ReadingStyle.OFF.key) last.setValue(now)
            service.say(
                when (ReadingStyle.of(to)) {
                    ReadingStyle.OFF -> R.string.candidate_reading_off_said
                    ReadingStyle.PINYIN -> R.string.candidate_reading_pinyin_said
                    ReadingStyle.ZHUYIN -> R.string.candidate_reading_zhuyin_said
                }
            )
        }
    }

    private fun feedback(sound: Boolean) = with(AppPrefs.getInstance().keyboard) { if (sound) soundOnKeyPress else hapticOnKeyPress }

    /** 按键音 or 振动 lit on the bar as the keys have it: 跟随系统 by the system's switch. */
    fun feedbackOn(sound: Boolean) = RustBarRules.feedbackOn(feedback(sound).getValue().name, InputFeedbacks.systemOn(sound))

    /** The settings page's own 按键音 or 振动 switch, flipped from what the keys do now; the notice bar says which. */
    fun toggleFeedback(sound: Boolean) {
        val pref = feedback(sound)
        pref.setValue(InputFeedbackMode.valueOf(RustBarRules.feedbackFlipped(pref.getValue().name, InputFeedbacks.systemOn(sound))))
        // the theme's sounds loaded ahead of the next press, as a window's showing loads them
        if (sound) InputFeedbacks.syncSounds()
        val on = feedbackOn(sound)
        service.say(
            when {
                sound && on -> R.string.key_sound_on
                sound -> R.string.key_sound_off
                on -> R.string.vibration_on
                else -> R.string.vibration_off
            }
        )
    }

    /** Asked once more, saying what stays and what goes with it. */
    fun clearRecent(anchor: View) {
        val spans = listOf(
            LearningOp.Span.TEN_MINUTES to R.string.learning_span_ten_minutes,
            LearningOp.Span.HOUR to R.string.learning_span_hour,
            LearningOp.Span.TODAY to R.string.learning_span_today,
        )
        show(IconMenu(anchor, spans.map { (_, label) -> IconMenu.Row(context.getString(label)) }) {
            val (span, label) = spans[it]
            confirmClear(span, label)
        })
    }

    /** A toolbar button's own menu, put away as the others are. */
    fun show(menu: IconMenu) = this.menu.show(menu)

    fun chooseKeyboard(anchor: View) {
        keyboardPicker.menu(anchor)?.let(::show)
    }

    /** True where a menu was up. */
    fun dismiss(): Boolean = menu.close()

    fun menuTakes(downTime: Long): Boolean = menu.takes(downTime)

    private fun confirmClear(span: LearningOp.Span, @StringRes label: Int) {
        val dialog = AlertDialog.Builder(context)
            .setTitle(context.getString(R.string.learning_clear_recent_title, context.getString(label)))
            .setMessage(R.string.learning_clear_recent_message)
            .setPositiveButton(R.string.learning_clear) { _, _ ->
                // the service's scope: the view this was asked over may be made anew under the question (turned, folded, the system's dark mode)
                service.lifecycleScope.launch {
                    // a restart first while learning is not saving
                    val notNow = engineMissing(context) ?: R.string.learning_not_now
                    val address = service.inAddressField
                    var from: LocalTime? = null
                    val said = fcitx.runOnReady {
                        // the sessions are made anew: what is half typed goes in first, and is cleared with the rest
                        with(service) { commitAndReset(address) }
                        clearAndTell(LearningOp.ClearRecent(span), notNow) { from = it.clearedFrom(span, ZonedDateTime.now()) }
                    }
                    service.say(from?.let { context.getString(R.string.learning_cleared_from, "%02d:%02d".format(it.hour, it.minute)) } ?: context.getString(said))
                    if (clearedAny(said)) Restores.dropUndo(context)
                }
            }
            .setNegativeButton(android.R.string.cancel, null)
            .create()
        service.showDialog(dialog)
    }

    companion object {
        const val TRAD_SIMP = "chttrans"

        /** The engine's status action a bar button flips, by fcitx's name. */
        fun action(button: ToolbarButton): String? = when (button) {
            ToolbarButton.TradSimp -> TRAD_SIMP
            ToolbarButton.FullWidth -> "fullwidth"
            ToolbarButton.Punctuation -> "punctuation"
            else -> null
        }
    }
}
