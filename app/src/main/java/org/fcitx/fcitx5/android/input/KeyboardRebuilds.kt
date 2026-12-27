/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input

import android.content.Context
import androidx.annotation.Keep
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch
import org.fcitx.fcitx5.android.core.EngineState
import org.fcitx.fcitx5.android.data.pack.PackStore
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.prefs.ManagedPreference
import org.fcitx.fcitx5.android.data.prefs.ManagedPreferenceProvider
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.input.bar.ToolbarButton
import org.fcitx.fcitx5.android.input.keyboard.KeyboardArea
import org.fcitx.fcitx5.android.input.keyboard.KeyboardStyles
import org.fcitx.fcitx5.android.input.keyboard.keyboardCompact
import org.fcitx.fcitx5.android.pack.PackKind
import org.fcitx.fcitx5.android.pack.PackStatus

/** The settings, the theme and the packs whose change remakes the keyboard's views, compared with what those were made with. */
internal class KeyboardRebuilds(private val prefs: AppPrefs, private val views: Views) {

    interface Views {
        /** There is a keyboard to remake. */
        val made: Boolean
        fun screen(): KeyboardArea.Screen

        /** Before the views go: what is typed ended or kept, by [why]. */
        fun rebuilding(why: ViewRebuild)
        fun replaceBoth(theme: Theme)
        fun replaceInput(theme: Theme)
        fun replaceCandidates(theme: Theme)

        /** The keys alone, the rest of the view kept. */
        fun remakeKeyboards()
        fun focusForTalkBack(button: ToolbarButton)

        /** The engine restarted under the field. */
        fun refocus()
    }

    // read by the keyboards alone: they are remade, the rest of the view kept (InputView.remakeKeyboards)
    private val remakeKeyboardsPrefs: Array<ManagedPreference<*>> = arrayOf(
        prefs.keyboard.t9Letters,
        prefs.keyboard.pinyinKeyboard,
        prefs.keyboard.shuangpinKeyboard,
        prefs.keyboard.englishKeyboard,
        prefs.keyboard.pinyinKeyboardLayout,
        prefs.keyboard.shuangpinKeyboardLayout,
        prefs.keyboard.englishKeyboardLayout,
        prefs.keyboard.tableKeyboardLayout,
        *prefs.keyboard.eachTableKeyboard.values.toTypedArray(),
        *prefs.keyboard.eachTableKeyboardLayout.values.toTypedArray(),
        // the symbol panel's layout is read as it opens, not here
        prefs.keyboard.numberKeyboardLayout,
        prefs.keyboard.swipeUpPosition,
        prefs.keyboard.swipeDownPosition,
        prefs.keyboard.swipeLeftPosition,
        prefs.keyboard.swipeRightPosition,
        prefs.keyboard.letterCase,
    )

    private val recreateInputViewPrefs: Array<ManagedPreference<*>> = arrayOf(
        prefs.advanced.disableAnimation,
        ThemeManager.prefs.petAbove,
    )

    private val keyboardHeightPrefs = with(prefs.keyboard) {
        listOf(keyboardHeightPercent, keyboardHeightPercentLandscape, keyboardHeightFollowTheme)
    }

    private val keyboardStylePrefs = with(ThemeManager.prefs) { listOf(keyboardStylePortrait, keyboardStyleLandscape, boardStyles) }

    // made under PackGateView without it: remade when that changes
    private var textBuilt = false

    private var voiceBuilt = false

    private var compactBuilt = keyboardCompact()

    private var readingBuilt = EngineState.candidateReading.value

    var screenBuilt: KeyboardArea.Screen? = null
        private set

    // floating or not, and what splits
    private var styleBuilt: Pair<Boolean, String?>? = null

    var focusAfterStyleRebuild: ToolbarButton? = null

    /** The input view is about to be made: with these. */
    fun building(context: Context) {
        compactBuilt = keyboardCompact()
        screenBuilt = KeyboardArea.screen(context).also { styleBuilt = KeyboardStyles.of(it).floating to KeyboardStyles.madeWith(it) }
        readingBuilt = EngineState.candidateReading.value
    }

    /** It is made, the text pack as [text] says. */
    fun builtOn(text: PackStatus) {
        textBuilt = text is PackStatus.Ready
        voiceBuilt = PackStore.ready(PackKind.VOICE)
    }

    @Keep
    private val keyboardStyleListener = ManagedPreference.OnChangeListener<String> { key, _ ->
        val landscape = screenBuilt?.landscape ?: return@OnChangeListener
        val built = styleBuilt ?: return@OnChangeListener
        if (key != KeyboardStyles.styleKey(landscape).key && key != ThemeManager.prefs.boardStyles.key) return@OnChangeListener
        val screen = views.screen()
        if (screen.landscape != landscape) return@OnChangeListener
        if (KeyboardStyles.of(screen).floating to KeyboardStyles.madeWith(screen) == built) return@OnChangeListener
        views.rebuilding(ViewRebuild.STYLE)
        views.replaceBoth(ThemeManager.activeTheme)
        focusAfterStyleRebuild?.let(views::focusForTalkBack)
    }

    @Keep
    private val recreateInputViewListener = ManagedPreference.OnChangeListener<Any> { _, _ -> replaceInput(ViewRebuild.SETTING) }

    @Keep
    private val remakeKeyboardsListener = ManagedPreference.OnChangeListener<Any> { _, _ ->
        if (!views.made) return@OnChangeListener
        views.rebuilding(ViewRebuild.SETTING)
        views.remakeKeyboards()
    }

    // 紧凑 in or out remakes the keys; another level only resizes. A level sets both numbers in one edit
    @Keep
    private val keyboardHeightListener = ManagedPreference.OnChangeListener<Any> { _, _ ->
        if (keyboardCompact() != compactBuilt) replaceInput(ViewRebuild.SETTING)
    }

    @Keep
    private val recreateCandidatesViewListener = ManagedPreferenceProvider.OnChangeListener {
        views.rebuilding(ViewRebuild.SETTING)
        views.replaceCandidates(ThemeManager.activeTheme)
    }

    @Keep
    private val onThemeChangeListener = ThemeManager.OnThemeChangeListener {
        views.rebuilding(ViewRebuild.SETTING)
        views.replaceBoth(it)
    }

    private val watchedPrefs: List<Pair<ManagedPreference<*>, ManagedPreference.OnChangeListener<Any>>> =
        recreateInputViewPrefs.map { it to recreateInputViewListener } + remakeKeyboardsPrefs.map { it to remakeKeyboardsListener } +
            keyboardHeightPrefs.map { it to keyboardHeightListener }

    fun start(scope: CoroutineScope) {
        // 候选词注音 is set on the fcitx thread; the bar's height follows it. Compared with the style the view was
        // made with, not the flow's first value: the engine's first configure sets the kept style
        scope.launch {
            EngineState.candidateReading.collect {
                if (views.made && it != readingBuilt) replaceInput(ViewRebuild.READING)
            }
        }
        scope.launch {
            var generation = PackStore.state.value.generation
            PackStore.state.collect {
                if (it.generation != generation) {
                    generation = it.generation
                    views.refocus()
                }
                if (views.made && (it.ready(PackKind.TEXT) != textBuilt || it.ready(PackKind.VOICE) != voiceBuilt)) replaceInput(ViewRebuild.SETTING)
            }
        }
        watchedPrefs.forEach { (pref, listener) -> pref.registerOnChangeListener(listener) }
        keyboardStylePrefs.forEach { it.registerOnChangeListener(keyboardStyleListener) }
        prefs.candidates.registerOnChangeListener(recreateCandidatesViewListener)
        ThemeManager.addOnChangedListener(onThemeChangeListener)
    }

    fun stop() {
        watchedPrefs.forEach { (pref, listener) -> pref.unregisterOnChangeListener(listener) }
        keyboardStylePrefs.forEach { it.unregisterOnChangeListener(keyboardStyleListener) }
        prefs.candidates.unregisterOnChangeListener(recreateCandidatesViewListener)
        ThemeManager.removeOnChangedListener(onThemeChangeListener)
    }

    private fun replaceInput(why: ViewRebuild) {
        views.rebuilding(why)
        views.replaceInput(ThemeManager.activeTheme)
    }
}
