/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings

import android.content.Context
import android.net.Uri
import android.os.Bundle
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import android.view.inputmethod.EditorInfo
import android.widget.CheckBox
import android.widget.TextView
import androidx.activity.result.ActivityResultLauncher
import androidx.activity.result.contract.ActivityResultContracts
import androidx.annotation.VisibleForTesting
import androidx.appcompat.app.AlertDialog
import androidx.core.view.isVisible
import androidx.fragment.app.Fragment
import androidx.fragment.app.activityViewModels
import androidx.lifecycle.lifecycleScope
import androidx.navigation.fragment.findNavController
import com.google.android.material.materialswitch.MaterialSwitch
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.voice.VoiceWritingManager
import org.fcitx.fcitx5.android.input.voice.VoiceWriting
import org.fcitx.fcitx5.android.input.voice.VoiceWriting.Problem
import org.fcitx.fcitx5.android.ui.common.BaseDynamicListUi
import org.fcitx.fcitx5.android.ui.common.HoldsTyped
import org.fcitx.fcitx5.android.ui.common.OnItemChangedListener
import org.fcitx.fcitx5.android.ui.common.PageDialogs
import org.fcitx.fcitx5.android.ui.main.MainViewModel
import org.fcitx.fcitx5.android.ui.main.MainViewModel.ButtonMode
import org.fcitx.fcitx5.android.ui.main.addEditDeleteMenu
import org.fcitx.fcitx5.android.ui.main.addOverflowMenu
import org.fcitx.fcitx5.android.ui.main.settings.search.PageEntry
import org.fcitx.fcitx5.android.ui.main.settings.search.SearchAnchors
import org.fcitx.fcitx5.android.ui.main.settings.search.SearchHighlight
import org.fcitx.fcitx5.android.ui.main.settings.search.SearchablePage
import org.fcitx.fcitx5.android.utils.appContext
import org.fcitx.fcitx5.android.utils.materialTextInput
import org.fcitx.fcitx5.android.utils.onPositiveButtonClick
import org.fcitx.fcitx5.android.utils.str
import org.fcitx.fcitx5.android.utils.toast
import splitties.dimensions.dp
import splitties.views.dsl.core.add
import splitties.views.dsl.core.lParams
import splitties.views.dsl.core.matchParent
import splitties.views.dsl.core.verticalLayout
import splitties.views.dsl.core.wrapContent
import splitties.views.setPaddingDp
import timber.log.Timber
import java.io.IOException
import java.time.LocalDate

/** 语音写法: 单位写成符号 above the user's own rules, which only this page writes. */
class VoiceWritingFragment : Fragment(), OnItemChangedListener<VoiceWriting.Rule>, SearchAnchors, HoldsTyped {

    private val viewModel: MainViewModel by activityViewModels()

    private lateinit var ui: BaseDynamicListUi<VoiceWriting.Rule>

    private lateinit var units: MaterialSwitch

    private lateinit var unreadNote: TextView

    // false till read, or when unreadable: nothing saved over it
    private var readable = false

    // an import or export delivered before it ends waits on it
    private var read: Job? = null

    // the file's lines this build did not read, kept after the rules
    private var unread = emptyList<String>()
    private var skipped = 0

    private var dirty = false

    private val dialogs = PageDialogs(this)

    override val typed get() = dialogs.typed

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        dialogs.save(outState)
    }

    private lateinit var importLauncher: ActivityResultLauncher<String>
    private lateinit var exportLauncher: ActivityResultLauncher<String>

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        dialogs.restore(savedInstanceState)
        importLauncher = registerForActivityResult(ActivityResultContracts.GetContent()) { it?.let(::importRules) }
        exportLauncher = registerForActivityResult(ActivityResultContracts.CreateDocument("text/plain")) { it?.let(::exportRules) }
    }

    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?, savedInstanceState: Bundle?): View {
        readable = false
        val ctx = requireContext()
        ui = object : BaseDynamicListUi<VoiceWriting.Rule>(
            ctx,
            Mode.FreeAdd("", converter = { VoiceWriting.Rule("", "") }),
            emptyList(),
        ) {
            override fun updateFAB() {
                if (readable) super.updateFAB() else fab.hide()
            }

            override fun showEntry(x: VoiceWriting.Rule) = "${x.said} → ${x.written}"

            override fun onBindViewHolder(holder: ViewHolder, position: Int) {
                super.onBindViewHolder(holder, position)
                val rule = entries[position]
                holder.nameText.text = if (rule.afterNumber) "${showEntry(rule)}\n${getString(R.string.voice_writing_after_number_shown)}" else showEntry(rule)
                tapRowToEdit(holder.nameText, holder.editButton, multiselect)
            }

            override fun showEditDialog(title: String, entry: VoiceWriting.Rule?, block: (VoiceWriting.Rule) -> Unit) {
                edit(title, entry, block)
            }
        }
        ui.addOnItemChangedListener(this)
        ui.addTouchCallback()
        ui.setViewModel(viewModel)
        val pref = AppPrefs.getInstance().keyboard.voiceUnitSymbols
        units = MaterialSwitch(ctx).apply {
            setText(R.string.voice_unit_symbols)
            tag = SWITCH
            isChecked = pref.getValue()
            setPaddingDp(16, 8, 16, 0)
            setOnCheckedChangeListener { _, on -> pref.setValue(on) }
        }
        val unitsAbout = TextView(ctx).apply {
            setText(R.string.voice_unit_symbols_summary)
            setPaddingDp(16, 0, 16, 8)
        }
        val about = TextView(ctx).apply {
            setText(R.string.voice_writing_about)
            setPaddingDp(16, 8, 16, 4)
        }
        unreadNote = TextView(ctx).apply {
            setPaddingDp(16, 4, 16, 4)
            isVisible = false
        }
        return ctx.verticalLayout {
            add(units, lParams(matchParent, wrapContent))
            add(unitsAbout, lParams(matchParent, wrapContent))
            add(about, lParams(matchParent, wrapContent))
            add(unreadNote, lParams(matchParent, wrapContent))
            add(ui.root, lParams(matchParent, 0) { weight = 1f })
        }
    }

    private fun edit(title: String, entry: VoiceWriting.Rule?, block: (VoiceWriting.Rule) -> Unit) {
        val ctx = requireContext()
        val (saidLayout, saidField) = ctx.materialTextInput { hint = getString(R.string.voice_writing_said) }
        saidField.apply {
            isSingleLine = true
            imeOptions = EditorInfo.IME_ACTION_NEXT
        }
        val (writtenLayout, writtenField) = ctx.materialTextInput { hint = getString(R.string.voice_writing_written) }
        writtenField.isSingleLine = true
        val afterNumber = CheckBox(ctx).apply { setText(R.string.voice_writing_after_number) }
        entry?.let {
            saidField.setText(it.said)
            writtenField.setText(it.written)
            afterNumber.isChecked = it.afterNumber
        }
        val layout = ctx.verticalLayout {
            setPaddingDp(20, 10, 20, 0)
            add(saidLayout, lParams(matchParent))
            add(writtenLayout, lParams(matchParent))
            add(afterNumber, lParams(matchParent) { topMargin = ctx.dp(4) })
        }
        val dialog = AlertDialog.Builder(ctx)
            .setTitle(title)
            .setView(layout)
            .setPositiveButton(android.R.string.ok, null)
            .setNegativeButton(android.R.string.cancel, null)
            .apply {
                if (entry != null) setNeutralButton(R.string.delete) { _, _ ->
                    rowOf(entry).takeIf { it >= 0 }?.let { ui.removeItem(it) }
                }
            }
            .show()
        dialogs.own(dialog, of = entry?.said)
            .onPositiveButtonClick onClick@{
                val said = saidField.str.trim()
                val written = writtenField.str.trim()
                when (val problem = VoiceWriting.problem(said, written)) {
                    null -> {}
                    Problem.NO_SAID, Problem.SAID_TOO_LONG, Problem.MARK_IN_SAID -> {
                        saidField.error = said(problem)
                        return@onClick false
                    }
                    else -> {
                        writtenField.error = said(problem)
                        return@onClick false
                    }
                }
                if (ui.entries.any { it.said == said && it.said != entry?.said }) {
                    saidField.error = getString(R.string.voice_writing_listed)
                    return@onClick false
                }
                if (entry == null && ui.entries.size >= VoiceWriting.MAX_RULES) {
                    saidField.error = getString(R.string.voice_writing_too_many)
                    return@onClick false
                }
                val rule = VoiceWriting.Rule(said, written, afterNumber.isChecked)
                if (entry == null) block(rule) else saveOver(entry, rule)
                true
            }
    }

    private fun rowOf(entry: VoiceWriting.Rule) = ui.entries.indexOfFirst { it.said == entry.said }

    private fun saveOver(entry: VoiceWriting.Rule, rule: VoiceWriting.Rule) {
        val at = rowOf(entry)
        when {
            at < 0 -> ui.addItem(item = rule)
            ui.entries[at] != rule -> ui.updateItem(at, rule)
        }
    }

    private fun said(problem: Problem) = getString(
        when (problem) {
            Problem.NO_SAID -> R.string.voice_writing_no_said
            Problem.SAID_TOO_LONG -> R.string.voice_writing_said_too_long
            Problem.MARK_IN_SAID -> R.string.voice_writing_mark_in_said
            Problem.NO_WRITTEN -> R.string.voice_writing_no_written
            Problem.WRITTEN_TOO_LONG -> R.string.voice_writing_written_too_long
            Problem.TAB_IN_WRITTEN -> R.string.voice_writing_tab
            Problem.BAD_FLAG -> R.string.voice_writing_bad_flag
            Problem.TOO_MANY -> R.string.voice_writing_too_many
            Problem.NEWER -> R.string.common_words_newer_file
        }
    )

    override fun onViewCreated(view: View, savedInstanceState: Bundle?) {
        super.onViewCreated(view, savedInstanceState)
        read = viewLifecycleOwner.lifecycleScope.launch {
            val got = try {
                // the last page's save first, else this one would show what it replaced
                saving?.join()
                // a later version's file is not shown, so as not to be saved over
                withContext(Dispatchers.IO) { load() }.also { if (it.newer) throw IOException(getString(R.string.voice_writing_newer)) }
            } catch (e: IOException) {
                Timber.w(e, "voice writing")
                requireContext().toast(e)
                findNavController().popBackStack()
                return@launch
            }
            // shown, not added: an add offered an undo that deleted the rules read
            ui.showAll(got.rules)
            showUnread(got.unread, got.skipped.size)
            dirty = false
            readable = true
            ui.updateFAB()
            requireActivity().invalidateMenu()
            viewModel.toolbarButton.value = if (ui.entries.isNotEmpty()) ButtonMode.EDIT else ButtonMode.NONE
            SearchHighlight.ready(this@VoiceWritingFragment)
            dialogs.askAgain { of ->
                val entry = ui.entries.firstOrNull { it.said == of }
                edit(getString(if (entry == null) R.string.add else R.string.edit), entry) { ui.addItem(item = it) }
            }
        }
        viewModel.toolbarButton.value = ButtonMode.NONE
        addEditDeleteMenu(viewModel.toolbarButton, ui)
        addOverflowMenu(
            R.string.import_file to { importLauncher.launch("*/*") },
            R.string.export_file to { exportLauncher.launch("youmo-voice-writing-${LocalDate.now()}.txt") },
            R.string.delete_all to { deleteAll() },
            enabled = { readable },
        )
    }

    private fun showUnread(lines: List<String>, skipped: Int) {
        unread = lines
        this.skipped = skipped
        unreadNote.text = if (skipped > 0) getString(R.string.voice_writing_page_unread, skipped) else ""
        unreadNote.isVisible = skipped > 0
    }

    override fun reveal(id: String, found: (View) -> Unit) {
        if (id == SWITCH) found(units)
    }

    @VisibleForTesting
    internal fun deleteAll() {
        if (ui.entries.isEmpty() && unread.isEmpty()) return
        val lines = unread
        val count = skipped
        val dialog = AlertDialog.Builder(requireContext())
            .setMessage(
                if (count > 0) getString(R.string.voice_writing_delete_all_unread, ui.entries.size, count)
                else getString(R.string.voice_writing_delete_all, ui.entries.size),
            )
            .setPositiveButton(R.string.delete_all) { _, _ ->
                // the lines not read go and come back with the rules
                var gone = false
                ui.changeAll(emptyList(), resources.getString(R.string.removed_n_items, ui.entries.size + count)) {
                    gone = !gone
                    if (gone) showUnread(emptyList(), 0) else showUnread(lines, count)
                    dirty = true
                }
            }
            .setNegativeButton(android.R.string.cancel, null)
            .show()
        dialogs.own(dialog)
    }

    @VisibleForTesting
    internal fun importRules(uri: Uri) {
        val ctx = requireContext()
        lifecycleScope.launch {
            read?.join()
            if (!readable) return@launch
            ctx.showingFileErrors("voice writing import") {
                val text = withContext(Dispatchers.IO) {
                    importedText(ctx, ctx.contentResolver.openInputStreamOrThrow(uri).use { it.readImported() })
                }
                val parsed = withContext(Dispatchers.Default) { VoiceWriting.parse(text) }
                confirmImport(parsed, VoiceWriting.importing(ui.entries.toList(), parsed.rules))
            }
        }
    }

    private fun confirmImport(parsed: VoiceWriting.Read, imported: VoiceWriting.Imported) {
        val skipped = parsed.skipped.size + imported.full.size
        val message = buildString {
            append(getString(R.string.voice_writing_import_counts, imported.added, imported.updated, skipped))
            val reasons = parsed.skipped.map { getString(R.string.common_words_import_line, it.line, it.text.take(LINE_SHOWN), said(it.problem)) } +
                imported.full.map { getString(R.string.voice_writing_import_full, it.said) }
            reasons.take(REASONS_SHOWN).forEach { append('\n').append(it) }
            if (reasons.size > REASONS_SHOWN) append("\n…")
        }
        val dialog = AlertDialog.Builder(requireContext())
            .setTitle(R.string.import_file)
            .setMessage(message)
            .setPositiveButton(android.R.string.ok) { _, _ ->
                val now = VoiceWriting.importing(ui.entries.toList(), parsed.rules)
                if (now.added + now.updated == 0) return@setPositiveButton
                ui.changeAll(now.rules, getString(R.string.voice_writing_import_done, now.added, now.updated)) { dirty = true }
            }
            .setNegativeButton(android.R.string.cancel, null)
            .show()
        dialogs.own(dialog)
    }

    @VisibleForTesting
    internal fun exportRules(uri: Uri) {
        val ctx = requireContext()
        lifecycleScope.launch {
            read?.join()
            if (!readable) return@launch
            val rules = ui.entries.toList()
            val lines = unread
            ctx.showingFileErrors("voice writing export") {
                ctx.exportTo(uri) { VoiceWritingManager.export(rules, lines, it) }
            }
        }
    }

    override fun onItemAdded(idx: Int, item: VoiceWriting.Rule) {
        dirty = true
    }

    override fun onItemRemoved(idx: Int, item: VoiceWriting.Rule) {
        dirty = true
    }

    override fun onItemUpdated(idx: Int, old: VoiceWriting.Rule, new: VoiceWriting.Rule) {
        dirty = true
    }

    override fun onItemRemovedBatch(indexed: List<Pair<Int, VoiceWriting.Rule>>) {
        dirty = true
    }

    override fun onItemAddedBatch(indexed: List<Pair<Int, VoiceWriting.Rule>>) {
        dirty = true
    }

    private fun save() {
        if (!readable || !dirty) return
        dirty = false
        val rules = ui.entries.toList()
        val lines = unread
        // after the last save, which could otherwise take the lock last and write the older rules over these
        val before = saving
        // outlives the page, whose scope leaving cancels
        saving = FcitxApplication.getInstance().coroutineScope.launch(Dispatchers.IO) {
            before?.join()
            try {
                write(rules, lines)
            } catch (e: IOException) {
                Timber.w(e, "voice writing")
                withContext(Dispatchers.Main) {
                    if (e is VoiceWritingManager.Newer) {
                        appContext.toast(R.string.voice_writing_newer)
                    } else {
                        // still shown as edited: saved again at the next leave
                        dirty = true
                        appContext.toast(e)
                    }
                }
            }
        }
    }

    override fun onStop() {
        save()
        ui.exitMultiSelect()
        super.onStop()
    }

    override fun onDestroyView() {
        dialogs.dismiss()
        super.onDestroyView()
    }

    override fun onDestroy() {
        ui.removeItemChangedListener()
        super.onDestroy()
    }

    companion object : SearchablePage {
        private const val SWITCH = "view:voicewriting/units"

        override fun searchEntries(context: Context) = listOf(
            PageEntry(context.getString(R.string.voice_unit_symbols), SWITCH, summary = context.getString(R.string.voice_unit_symbols_summary)),
            PageEntry(context.getString(R.string.import_file), "view:voicewriting/import", where = R.string.search_where_menu),
            PageEntry(context.getString(R.string.export_file), "view:voicewriting/export", where = R.string.search_where_menu),
            PageEntry(context.getString(R.string.delete_all), "view:voicewriting/delete_all", where = R.string.search_where_menu),
        )

        private const val REASONS_SHOWN = 8
        private const val LINE_SHOWN = 24

        @Volatile
        private var saving: Job? = null

        @VisibleForTesting
        internal var load: () -> VoiceWriting.Read = { VoiceWritingManager.load() }

        @VisibleForTesting
        internal var write: (List<VoiceWriting.Rule>, List<String>) -> Unit = { rules, unread -> VoiceWritingManager.write(rules, unread) }
    }
}
