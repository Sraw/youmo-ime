/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings.behavior

import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import android.os.LocaleList
import android.view.View
import android.widget.Button
import android.widget.LinearLayout
import android.widget.ProgressBar
import android.widget.RadioButton
import android.widget.RadioGroup
import android.widget.TextView
import androidx.activity.result.contract.ActivityResultContracts
import androidx.annotation.Keep
import androidx.annotation.StringRes
import androidx.annotation.VisibleForTesting
import androidx.appcompat.app.AlertDialog
import androidx.core.content.ContextCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.repeatOnLifecycle
import androidx.navigation.fragment.findNavController
import androidx.preference.ListPreference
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
import org.fcitx.fcitx5.android.data.prefs.ManagedPreference
import org.fcitx.fcitx5.android.data.prefs.ManagedPreferenceCategory
import org.fcitx.fcitx5.android.data.prefs.ManagedPreferenceFragment
import org.fcitx.fcitx5.android.engine.rs.ffi.RsProbeState
import org.fcitx.fcitx5.android.input.bar.ToolbarButton
import org.fcitx.fcitx5.android.engine.rs.RustBarRules
import org.fcitx.fcitx5.android.input.keyboard.SpaceLongPressBehavior
import org.fcitx.fcitx5.android.input.keyboard.VoiceSensitivity
import org.fcitx.fcitx5.android.input.voice.VoiceAvailability
import org.fcitx.fcitx5.android.input.voice.VoiceAvailability.Reason
import org.fcitx.fcitx5.android.input.voice.VoiceFeature
import org.fcitx.fcitx5.android.input.voice.VoiceProbeMic
import org.fcitx.fcitx5.android.input.voice.VoiceStart
import org.fcitx.fcitx5.android.pack.PackKind
import org.fcitx.fcitx5.android.pack.PackStatus
import org.fcitx.fcitx5.android.ui.main.settings.SettingsRoute
import org.fcitx.fcitx5.android.ui.main.settings.search.SearchHighlight
import org.fcitx.fcitx5.android.utils.navigateWithAnim
import org.fcitx.fcitx5.android.utils.toast
import splitties.dimensions.dp

/** 语音输入: two sections of AppPrefs.Keyboard and the rows the page adds, greyed while the voice pack cannot run, a card saying why. */
class VoiceSettingsFragment : ManagedPreferenceFragment(AppPrefs.getInstance().keyboard) {

    private lateinit var card: CardPreference
    private lateinit var pack: Preference
    private lateinit var howToTalk: Preference
    private lateinit var asks: SwitchPreferenceCompat
    private lateinit var probe: Preference
    private var probing: VoiceProbeMic? = null
    private var probeDialog: AlertDialog? = null
    private var endMark: ListPreference? = null
    private var sensitivityRow: ListPreference? = null
    private val settings = mutableListOf<Preference>()

    private val voiceAsk = AppPrefs.getInstance().internal.voiceAskRemember

    // held here: the preference keeps its listeners weakly
    @Keep
    private val spacedChanged = ManagedPreference.OnChangeListener<Boolean> { _, _ -> if (view != null) show() }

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
        probe = probeRow(ctx)
        section(screen, R.string.section_voice_talk).addPreference(probe)
        val board = pageRow(ctx, BOARD_KEY, R.string.voice_board, R.string.voice_board_summary, SettingsRoute.VoiceBoard)
        section(screen, R.string.section_voice_talk).addPreference(board)
        val text = section(screen, R.string.section_voice_text)
        val writing = pageRow(ctx, WRITING_KEY, R.string.voice_writing, R.string.voice_writing_summary, SettingsRoute.VoiceWriting)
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
        endMark = screen.findPreference(keyboard.voiceEndMark.key)
        sensitivityRow = screen.findPreference(keyboard.voiceSensitivity.key)
        settings += listOfNotNull(
            screen.findPreference(keyboard.voicePausePlayback.key),
            screen.findPreference(keyboard.voiceSensitivity.key),
            probe,
            board,
            screen.findPreference(keyboard.voiceEndMark.key),
            screen.findPreference(keyboard.voiceMarksAsSpaces.key),
            writing,
            asks,
        )
        keyboard.voiceMarksAsSpaces.registerOnChangeListener(spacedChanged)
        // the first frame as it will be: the shelf is read by then (FcitxApplication), the library as last read
        show()
    }

    private fun pageRow(ctx: Context, name: String, title: Int, summary: Int, page: SettingsRoute) = Preference(ctx).apply {
        key = name
        isIconSpaceReserved = false
        isSingleLineTitle = false
        isPersistent = false
        setTitle(title)
        setSummary(summary)
        setOnPreferenceClickListener {
            navigateWithAnim(page)
            true
        }
    }

    private fun section(screen: PreferenceScreen, @StringRes title: Int): PreferenceCategory =
        checkNotNull(screen.findPreference(ManagedPreferenceCategory.sectionKey(title)))

    private val askMicrophone = registerForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        if (granted) showProbe() else context?.toast(R.string.voice_probe_no_mic)
    }

    // the list row shows the choice: set through it, not under it
    private fun choose(sensitivity: VoiceSensitivity) {
        val row = sensitivityRow
        if (row != null) row.value = sensitivity.name else AppPrefs.getInstance().keyboard.voiceSensitivity.setValue(sensitivity)
    }

    // listens while it is open: a level for the meter, each sensitivity said to hear once it has
    private fun probeRow(ctx: Context) = Preference(ctx).apply {
        key = PROBE_KEY
        isIconSpaceReserved = false
        isSingleLineTitle = false
        isPersistent = false
        setTitle(R.string.voice_sensitivity_test)
        setSummary(R.string.voice_sensitivity_test_summary)
        setOnPreferenceClickListener {
            if (ContextCompat.checkSelfPermission(ctx, Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED) {
                showProbe()
            } else {
                askMicrophone.launch(Manifest.permission.RECORD_AUDIO)
            }
            true
        }
    }

    private fun showProbe() {
        val ctx = requireContext()
        val current = AppPrefs.getInstance().keyboard.voiceSensitivity.getValue()
        val pad = ctx.dp(PROBE_PAD_DP)
        val hint = TextView(ctx).apply { setText(R.string.voice_probe_hint) }
        val level = ProgressBar(ctx, null, android.R.attr.progressBarStyleHorizontal).apply { max = PROBE_LEVEL_MAX }
        val group = RadioGroup(ctx)
        val buttons = VoiceSensitivity.entries.map { s ->
            RadioButton(ctx).apply {
                id = View.generateViewId()
                text = probeLine(ctx, s, heard = false)
                isChecked = s == current
                group.addView(this)
            }
        }
        group.setOnCheckedChangeListener { _, id -> buttons.indexOfFirst { it.id == id }.takeIf { it >= 0 }?.let { choose(VoiceSensitivity.entries[it]) } }
        val layout = LinearLayout(ctx).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(pad, pad, pad, 0)
            addView(hint)
            addView(level)
            addView(group)
        }
        val mic = probeMic({ state ->
            level.progress = (state.level * PROBE_LEVEL_MAX).toInt()
            buttons.forEachIndexed { i, b ->
                // each window, 30 a second: set only when it changes, each set asking for a layout
                val line = probeLine(ctx, VoiceSensitivity.entries[i], state.heard.getOrElse(i) { false })
                if (b.text.toString() != line) b.text = line
            }
        }, { hint.setText(R.string.voice_probe_ended) })
        probing?.stop()
        probing = mic
        // shown again before the last went (a double tap, the permission's answer): the last one's level would stand still
        probeDialog?.dismiss()
        probeDialog = AlertDialog.Builder(ctx)
            .setTitle(R.string.voice_sensitivity_test)
            .setView(layout)
            .setPositiveButton(android.R.string.ok, null)
            .setOnDismissListener { mic.stop() }
            .show()
        if (!mic.start()) hint.setText(R.string.voice_probe_failed)
    }

    // a dialog the activity's going takes away calls no dismiss listener: rotated, sent home, the microphone left on
    override fun onStop() {
        probing?.stop()
        probing = null
        probeDialog?.dismiss()
        probeDialog = null
        super.onStop()
    }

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
        // 标点换成空格 puts no end mark: the row says so, its value kept
        val keyboard = AppPrefs.getInstance().keyboard
        endMark?.let { row ->
            val spaced = keyboard.voiceMarksAsSpaces.getValue()
            if (spaced) row.isEnabled = false
            row.summaryProvider = if (spaced) null else ListPreference.SimpleSummaryProvider.getInstance()
            if (spaced) row.setSummary(R.string.voice_end_mark_by_spaces)
        }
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
        const val PROBE_KEY = "voice_sensitivity_test"
        const val BOARD_KEY = "voice_board_page"
        private const val PROBE_PAD_DP = 20
        private const val PROBE_LEVEL_MAX = 100

        /** 试一试's line for [sensitivity]: its name, and that it heard speech once it has. */
        fun probeLine(ctx: Context, sensitivity: VoiceSensitivity, heard: Boolean): String {
            val name = ctx.getString(sensitivity.stringRes)
            return if (heard) ctx.getString(R.string.voice_probe_heard, name) else name
        }

        /** 试一试's microphone; tests give one of fake samples and odds. */
        @VisibleForTesting
        internal var probeMic: ((RsProbeState) -> Unit, () -> Unit) -> VoiceProbeMic = { shown, ended -> VoiceProbeMic(shown, ended) }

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
            return VoiceStart.of(holdTalks, RustBarRules.toolbarShows(prefs.internal.toolbarButtons.getValue(), ToolbarButton.Voice))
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
