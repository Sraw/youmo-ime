/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings.behavior

import android.content.Context
import android.os.LocaleList
import android.widget.Button
import androidx.annotation.StringRes
import androidx.annotation.VisibleForTesting
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.repeatOnLifecycle
import androidx.navigation.fragment.findNavController
import androidx.preference.Preference
import androidx.preference.PreferenceCategory
import androidx.preference.PreferenceScreen
import androidx.preference.PreferenceViewHolder
import androidx.preference.SwitchPreferenceCompat
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.pack.PackImports
import org.fcitx.fcitx5.android.data.pack.PackStore
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.prefs.ManagedPreferenceCategory
import org.fcitx.fcitx5.android.data.prefs.ManagedPreferenceFragment
import org.fcitx.fcitx5.android.input.bar.ToolbarConfig
import org.fcitx.fcitx5.android.input.keyboard.SpaceLongPressBehavior
import org.fcitx.fcitx5.android.input.voice.VoiceAvailability
import org.fcitx.fcitx5.android.input.voice.VoiceAvailability.Reason
import org.fcitx.fcitx5.android.input.voice.VoiceFeature
import org.fcitx.fcitx5.android.input.voice.VoiceStart
import org.fcitx.fcitx5.android.pack.PackKind
import org.fcitx.fcitx5.android.pack.PackStatus
import org.fcitx.fcitx5.android.ui.main.settings.SettingsRoute
import org.fcitx.fcitx5.android.ui.main.settings.search.SearchHighlight
import org.fcitx.fcitx5.android.utils.navigateWithAnim

/** 语音输入: two sections of AppPrefs.Keyboard and the rows the page adds, greyed while the voice pack cannot run, a card saying why. */
class VoiceSettingsFragment : ManagedPreferenceFragment(AppPrefs.getInstance().keyboard) {

    private lateinit var card: CardPreference
    private lateinit var pack: Preference
    private lateinit var howToTalk: Preference
    private lateinit var asks: SwitchPreferenceCompat
    private val settings = mutableListOf<Preference>()

    private val voiceAsk = AppPrefs.getInstance().internal.voiceAskRemember

    private var reading: Job? = null

    override fun createUi(screen: PreferenceScreen) {
        val ctx = requireContext()
        card = CardPreference(ctx).apply {
            key = CARD_KEY
            open = { navigateWithAnim(SettingsRoute.Packs) }
        }
        screen.addPreference(card)
        pack = Preference(ctx).apply {
            key = ENGINE_KEY
            isIconSpaceReserved = false
            isSingleLineTitle = false
            isPersistent = false
            setTitle(R.string.voice_engine)
            // the last line said till the pack is read anew, a blank one at first or in another language: the row keeps its height
            summary = lastEngineLine?.takeIf { it.first == ctx.resources.configuration.locales }?.second ?: " "
            setOnPreferenceClickListener {
                navigateWithAnim(SettingsRoute.Packs)
                true
            }
        }
        screen.addPreference(pack)
        build(screen)
        val keyboard = AppPrefs.getInstance().keyboard
        howToTalk = Preference(ctx).apply {
            key = HOW_TO_TALK_KEY
            isIconSpaceReserved = false
            isSingleLineTitle = false
            isPersistent = false
            // before 说话时暂停播放, the section's first by its own order
            order = -1
            setTitle(R.string.voice_how_to_talk)
            setOnPreferenceClickListener {
                navigateWithAnim(SettingsRoute.Keys)
                // before 按键's fragment is made: it reads the id there, as a search result's page does
                findNavController().currentBackStackEntry?.let { SearchHighlight.point(it, SearchHighlight.PREF + keyboard.spaceKeyLongPressBehavior.key) }
                true
            }
        }
        section(screen, R.string.section_voice_talk).addPreference(howToTalk)
        val text = section(screen, R.string.section_voice_text)
        val writing = Preference(ctx).apply {
            key = WRITING_KEY
            isIconSpaceReserved = false
            isSingleLineTitle = false
            isPersistent = false
            setTitle(R.string.voice_writing)
            setSummary(R.string.voice_writing_summary)
            setOnPreferenceClickListener {
                navigateWithAnim(SettingsRoute.VoiceWriting)
                true
            }
        }
        text.addPreference(writing)
        // read by the keyboard as a talk's text goes in: nothing to tell the engine
        asks = SwitchPreferenceCompat(ctx).apply {
            key = VOICE_ASK_KEY
            isPersistent = false
            isIconSpaceReserved = false
            setTitle(R.string.learning_voice_ask)
            setSummary(R.string.learning_voice_ask_summary)
            isChecked = voiceAsk.getValue()
            setOnPreferenceChangeListener { _, value ->
                voiceAsk.setValue(value as Boolean)
                true
            }
        }
        text.addPreference(asks)
        settings += listOfNotNull(
            screen.findPreference(keyboard.voicePausePlayback.key),
            screen.findPreference(keyboard.voiceEndMark.key),
            writing,
            asks,
        )
        // the first frame as it will be: the shelf is read by then (FcitxApplication), the library as last read
        show()
    }

    private fun section(screen: PreferenceScreen, @StringRes title: Int): PreferenceCategory =
        checkNotNull(screen.findPreference(ManagedPreferenceCategory.sectionKey(title)))

    override fun onPreferenceUiCreated(screen: PreferenceScreen) {
        lifecycleScope.launch {
            repeatOnLifecycle(Lifecycle.State.STARTED) {
                // the card says only that an import goes on: not each percent of it
                combine(PackStore.state, PackImports.running.map { it != null }.distinctUntilChanged()) { _, _ -> }.collect { refresh() }
            }
        }
    }

    // the collector redraws the rest each start; this switch, not bound to its key, is read again as it may be set elsewhere
    override fun onResume() {
        super.onResume()
        asks.isChecked = voiceAsk.getValue()
    }

    // a status of a pack being imported is the one before it: the page changes once PackStore says it is in
    private fun show(status: PackStatus = PackStore.status(PackKind.VOICE)) {
        val availability = VoiceAvailability.of(status, VoiceFeature.lastFunLoads)
        for (row in settings) row.isEnabled = availability.usable
        card.said = availability.card(importing = PackImports.running.value != null)
        howToTalk.summary = getString(startLine(howToStart()))
    }

    private fun refresh() {
        val status = PackStore.status(PackKind.VOICE)
        show(status)
        // not the application's: below Android 13 the app's own language reaches only an activity's resources
        val ctx = requireContext()
        reading?.cancel()
        // the estimate's file and the runtime's library are read, not on main; the library loads or not for the process
        reading = lifecycleScope.launch {
            val line = withContext(Dispatchers.IO) { VoiceFeature.engineLine(ctx, status) { VoiceFeature.lastFunLoads ?: VoiceFeature.funLoads() } }
            lastEngineLine = ctx.resources.configuration.locales to line
            pack.summary = line
            show(status)
        }
    }

    /** Not selectable: its button opens 资源包, which imports and shows the progress. */
    internal class CardPreference(context: Context) : Preference(context) {

        init {
            layoutResource = R.layout.preference_voice_card
            isSelectable = false
            isPersistent = false
            isVisible = false
        }

        var open: () -> Unit = {}

        var said: VoiceAvailability.Card? = null
            set(value) {
                if (field == value) return
                field = value
                isVisible = value != null
                value ?: return
                title = context.getString(cardLine(value), value.version)
                summary = if (value.offersImport) context.getString(R.string.voice_card_missing_detail) else null
                notifyChanged()
            }

        @get:StringRes
        val button: Int get() = if (said?.offersImport == true) R.string.voice_card_import else R.string.voice_card_packs

        override fun onBindViewHolder(holder: PreferenceViewHolder) {
            super.onBindViewHolder(holder)
            (holder.findViewById(R.id.voice_card_button) as Button).apply {
                setText(button)
                setOnClickListener { open() }
            }
        }
    }

    companion object {
        /** The rows the page adds, which search points at. */
        const val ENGINE_KEY = "voice_engine"
        const val HOW_TO_TALK_KEY = "voice_how_to_talk"
        const val VOICE_ASK_KEY = "learning_voice_ask"
        const val WRITING_KEY = "voice_writing"
        const val CARD_KEY = "voice_card"

        // set and read on the main thread
        @VisibleForTesting
        internal var lastEngineLine: Pair<LocaleList, String>? = null

        /** The page's managed preferences under their titles, as SettingsIndex reads them too: nothing that reads a pack. */
        fun build(screen: PreferenceScreen) {
            val keyboard = AppPrefs.getInstance().keyboard
            for (title in listOf(R.string.section_voice_talk, R.string.section_voice_text)) {
                keyboard.createUi(ManagedPreferenceCategory.addSection(screen, title), title)
            }
        }

        /** As the long press and the bar are set now: both cheap reads. */
        fun howToStart(): VoiceStart {
            val prefs = AppPrefs.getInstance()
            val holdTalks = prefs.keyboard.spaceKeyLongPressBehavior.getValue() == SpaceLongPressBehavior.Voice
            return VoiceStart.of(holdTalks, VoiceStart.micOnBar(ToolbarConfig.parse(prefs.internal.toolbarButtons.getValue())))
        }

        @StringRes
        fun startLine(start: VoiceStart): Int = when (start) {
            VoiceStart.HOLD_OR_MIC -> R.string.voice_start_hold_or_mic
            VoiceStart.HOLD -> R.string.voice_start_hold
            VoiceStart.MIC -> R.string.voice_start_mic
            VoiceStart.NEITHER -> R.string.voice_start_neither
        }

        @StringRes
        fun cardLine(card: VoiceAvailability.Card): Int = if (card.importing) R.string.voice_card_importing else when (card.reason) {
            Reason.MISSING -> R.string.voice_card_missing
            Reason.NEEDS_UPDATE -> R.string.voice_card_needs_update
            Reason.DAMAGED -> R.string.voice_card_damaged
            Reason.NEEDS_APP -> R.string.voice_card_needs_app
            Reason.ENHANCED_UNLOADABLE -> R.string.voice_card_fun_unloadable
        }
    }
}
