/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings

import android.content.Context
import android.net.Uri
import android.os.Bundle
import android.text.InputType
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import android.view.inputmethod.EditorInfo
import androidx.activity.result.ActivityResultLauncher
import androidx.activity.result.contract.ActivityResultContracts
import androidx.annotation.VisibleForTesting
import androidx.appcompat.app.AlertDialog
import androidx.fragment.app.Fragment
import androidx.fragment.app.activityViewModels
import androidx.lifecycle.lifecycleScope
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.core.HostApi
import org.fcitx.fcitx5.android.data.pinyin.CommonWordsManager
import org.fcitx.fcitx5.android.engine.phrase.CommonWords
import org.fcitx.fcitx5.android.engine.phrase.CommonWords.Problem
import org.fcitx.fcitx5.android.ui.common.BaseDynamicListUi
import org.fcitx.fcitx5.android.ui.common.HoldsTyped
import org.fcitx.fcitx5.android.ui.common.PageDialogs
import org.fcitx.fcitx5.android.ui.main.MainViewModel
import org.fcitx.fcitx5.android.ui.main.MainViewModel.ButtonMode
import org.fcitx.fcitx5.android.ui.main.addEditDeleteMenu
import org.fcitx.fcitx5.android.ui.main.addOverflowMenu
import org.fcitx.fcitx5.android.ui.main.settings.search.PageEntry
import org.fcitx.fcitx5.android.ui.main.settings.search.SearchablePage
import org.fcitx.fcitx5.android.utils.appContext
import org.fcitx.fcitx5.android.utils.materialTextInput
import org.fcitx.fcitx5.android.utils.onPositiveButtonClick
import org.fcitx.fcitx5.android.utils.str
import org.fcitx.fcitx5.android.utils.toast
import splitties.views.dsl.core.add
import splitties.views.dsl.core.lParams
import splitties.views.dsl.core.matchParent
import splitties.views.dsl.core.verticalLayout
import splitties.views.setPaddingDp
import timber.log.Timber
import java.io.IOException
import java.time.LocalDate

class CommonWordsFragment : Fragment(), HoldsTyped {

    private val viewModel: MainViewModel by activityViewModels()

    private lateinit var ui: BaseDynamicListUi<CommonWords.Word>

    private val dialogs = PageDialogs(this)

    override val typed get() = dialogs.typed

    private val kept = KeptList(
        this, "common words", { ui },
        // a later version's file is not shown, so as not to be saved over
        load = { load().also { if (it.newer) throw IOException(appContext.getString(R.string.common_words_newer)) } },
        rows = CommonWords::words,
        saveOver = { base, words -> CommonWordsManager.saveOver(base, CommonWords.of(words)) },
        refused = { if (it is CommonWordsManager.Newer) appContext.toast(R.string.common_words_newer) else appContext.toast(it) },
    )

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        dialogs.save(outState)
    }

    private lateinit var importLauncher: ActivityResultLauncher<String>
    private lateinit var exportLauncher: ActivityResultLauncher<String>

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        dialogs.restore(savedInstanceState)
        importLauncher = registerForActivityResult(ActivityResultContracts.GetContent()) { it?.let(::importWords) }
        exportLauncher = registerForActivityResult(ActivityResultContracts.CreateDocument("text/plain")) { it?.let(::exportWords) }
    }

    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?, savedInstanceState: Bundle?): View {
        kept.forget()
        ui = object : BaseDynamicListUi<CommonWords.Word>(
            requireContext(),
            Mode.FreeAdd("", converter = { CommonWords.Word("", IntArray(0), emptyList()) }),
            emptyList(),
        ) {
            override fun updateFAB() {
                if (kept.readable) super.updateFAB() else fab.hide()
            }

            override fun showEntry(x: CommonWords.Word) = "${x.text} → ${x.replacements.joinToString("、")}"

            override fun onBindViewHolder(holder: ViewHolder, position: Int) {
                super.onBindViewHolder(holder, position)
                val word = entries[position]
                // a two-character word's initials on the 26 keys alone
                val keys = CommonWords.keys(word).joinToString(" · ") { (kind, key) ->
                    if (kind == CommonWords.Kind.INITIALS && word.syllables.size == 2) getString(R.string.common_word_keys_full_pinyin_only, key) else key
                }
                holder.nameText.text = "${showEntry(word)}\n$keys"
                tapRowToEdit(holder.nameText, holder.editButton, multiselect)
            }

            override fun showEditDialog(title: String, entry: CommonWords.Word?, block: (CommonWords.Word) -> Unit) {
                edit(title, entry, block)
            }
        }
        ui.addTouchCallback()
        ui.setViewModel(viewModel)
        return ui.root
    }

    /** A blank pinyin is filled in for the user to check. */
    private fun edit(title: String, entry: CommonWords.Word?, block: (CommonWords.Word) -> Unit) {
        val ctx = requireContext()
        val (textLayout, textField) = ctx.materialTextInput { hint = getString(R.string.common_word_text) }
        textField.apply {
            isSingleLine = true
            imeOptions = EditorInfo.IME_ACTION_NEXT
        }
        val (pinyinLayout, pinyinField) = ctx.materialTextInput { hint = getString(R.string.word_pinyin) }
        pinyinField.apply {
            isSingleLine = true
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS or InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD
        }
        val (replacementsLayout, replacementsField) = ctx.materialTextInput { hint = getString(R.string.common_word_replacements) }
        replacementsField.apply {
            isSingleLine = false
            minLines = 2
            maxLines = 9
        }
        entry?.let {
            textField.setText(it.text)
            pinyinField.setText(it.pinyin)
            replacementsField.setText(it.replacements.joinToString("\n"))
        }
        val layout = ctx.verticalLayout {
            setPaddingDp(20, 10, 20, 0)
            add(textLayout, lParams(matchParent))
            add(pinyinLayout, lParams(matchParent))
            add(replacementsLayout, lParams(matchParent))
        }
        val dialog = AlertDialog.Builder(ctx)
            .setTitle(title)
            .setView(layout)
            .setPositiveButton(android.R.string.ok, null)
            .setNegativeButton(android.R.string.cancel, null)
            .apply {
                if (entry != null) setNeutralButton(R.string.delete) { _, _ -> rowOf(entry).takeIf { it >= 0 }?.let { ui.removeItem(it) } }
            }
            .show()
        dialogs.own(dialog, of = entry?.text)
            .onPositiveButtonClick onClick@{
                val text = textField.str.trim()
                val pinyin = pinyinField.str
                val replacements = replacementsField.str.lines()
                if (text.isEmpty()) {
                    textField.error = getString(R.string._cannot_be_empty, getString(R.string.common_word_text))
                    return@onClick false
                }
                if (pinyin.isBlank()) {
                    lifecycleScope.launch {
                        val guessed = onFcitx { pinyinOf(text) } ?: return@launch
                        if (guessed.isEmpty()) pinyinField.error = getString(R.string.word_pinyin_unknown) else pinyinField.setText(guessed)
                    }
                    return@onClick false
                }
                val syllables = CommonWords.syllables(text, pinyin)
                when (val problem = CommonWords.problem(text, syllables, replacements)) {
                    null -> {}
                    Problem.NO_PINYIN, Problem.BAD_PINYIN -> {
                        pinyinField.error = getString(R.string.word_pinyin_invalid)
                        return@onClick false
                    }
                    Problem.TOO_LONG -> {
                        (if (text.codePointCount(0, text.length) > CommonWords.MAX_WORD_CHARS) textField else replacementsField).error = said(problem)
                        return@onClick false
                    }
                    else -> {
                        replacementsField.error = said(problem)
                        return@onClick false
                    }
                }
                val word = CommonWords.Word(text, checkNotNull(syllables), CommonWords.clean(replacements))
                if (ui.entries.any { it.text == text && it.text != entry?.text }) {
                    textField.error = getString(R.string.common_word_listed)
                    return@onClick false
                }
                if (entry == null) block(word) else saveOver(entry, word)
                true
            }
    }

    private fun rowOf(entry: CommonWords.Word) = ui.entries.indexOfFirst { it.text == entry.text }

    /** By its current row: a reread may have replaced the list while the dialog was open. */
    private fun saveOver(entry: CommonWords.Word, word: CommonWords.Word) {
        val at = rowOf(entry)
        when {
            at < 0 -> ui.addItem(item = word)
            ui.entries[at] != word -> ui.updateItem(at, word)
        }
    }

    private fun said(problem: Problem) = getString(
        when (problem) {
            Problem.NO_REPLACEMENT -> R.string.common_word_no_replacement
            Problem.NO_PINYIN -> R.string.word_pinyin_unknown
            Problem.BAD_PINYIN -> R.string.word_pinyin_invalid
            Problem.TOO_LONG -> R.string.common_word_too_long
            Problem.TOO_MANY -> R.string.common_word_too_many
            Problem.BLANK_IN_REPLACEMENT -> R.string.common_word_blank
            Problem.NEWER -> R.string.common_words_newer_file
        }
    )

    // "" for a word of no known pinyin
    private suspend fun onFcitx(block: suspend HostApi.() -> String?): String? = try {
        viewModel.fcitx.runOnReady(block).orEmpty()
    } catch (e: CancellationException) {
        throw e
    } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
        Timber.w(e, "common words: a word's pinyin")
        requireContext().toast(e)
        null
    }

    override fun onViewCreated(view: View, savedInstanceState: Bundle?) {
        super.onViewCreated(view, savedInstanceState)
        kept.read {
            dialogs.askAgain { of ->
                val entry = ui.entries.firstOrNull { it.text == of }
                edit(getString(if (entry == null) R.string.add else R.string.edit), entry) { ui.addItem(item = it) }
            }
        }
        viewModel.toolbarButton.value = ButtonMode.NONE
        addEditDeleteMenu(viewModel.toolbarButton, ui)
        addOverflowMenu(
            R.string.import_file to { importLauncher.launch("*/*") },
            R.string.export_file to { exportLauncher.launch("youmo-common-words-${LocalDate.now()}.txt") },
            R.string.delete_all to { deleteAll() },
            enabled = { kept.readable },
        )
    }

    @VisibleForTesting
    internal fun deleteAll() {
        if (ui.entries.isEmpty()) return
        dialogs.own(
            AlertDialog.Builder(requireContext())
                .setMessage(getString(R.string.common_words_delete_all, ui.entries.size))
                .setPositiveButton(R.string.delete_all) { _, _ -> ui.removeItems(0, ui.entries.size) }
                .setNegativeButton(android.R.string.cancel, null)
                .show(),
        )
    }

    @VisibleForTesting
    internal fun importWords(uri: Uri) = kept.import(uri) { text ->
        val asked = ArrayList<String>()
        withContext(Dispatchers.Default) { CommonWords.parse(text) { asked += it; emptyMap() } }
        val guessed = if (asked.isEmpty()) emptyMap() else try {
            viewModel.fcitx.runOnReady { pinyinsOf(asked) }
        } catch (e: CancellationException) {
            throw e
        } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
            // read without them: those lines said to lack their pinyin
            Timber.w(e, "common words: the import's pinyin")
            emptyMap()
        }
        val parsed = withContext(Dispatchers.Default) { CommonWords.parse(text) { guessed } }
        confirmImport(parsed, CommonWords.of(ui.entries.toList()).importing(parsed.words))
    }

    private fun confirmImport(parsed: CommonWords.Read, imported: CommonWords.Imported) {
        val skipped = parsed.skipped.size + imported.full.size
        val message = buildString {
            append(getString(R.string.common_words_import_counts, imported.added, imported.updated, skipped))
            val reasons = parsed.skipped.map { getString(R.string.common_words_import_line, it.line, it.text.take(LINE_SHOWN), said(it.problem)) } +
                imported.full.map { getString(R.string.common_words_import_full, it.text) }
            reasons.take(REASONS_SHOWN).forEach { append('\n').append(it) }
            if (reasons.size > REASONS_SHOWN) append("\n…")
        }
        val dialog = AlertDialog.Builder(requireContext())
            .setTitle(R.string.import_file)
            .setMessage(message)
            .setPositiveButton(android.R.string.ok) { _, _ ->
                // merged over the list as it is now: a reread while the picker was up is not undone
                requireContext().showingFileErrors("common words import") {
                    val now = CommonWords.of(ui.entries.toList()).importing(parsed.words)
                    if (now.added + now.updated == 0) return@setPositiveButton
                    ui.changeAll(now.words.words, getString(R.string.common_words_import_done, now.added, now.updated)) {}
                }
            }
            .setNegativeButton(android.R.string.cancel, null)
            .show()
        dialogs.own(dialog)
    }

    @VisibleForTesting
    internal fun exportWords(uri: Uri) = kept.export(uri) { base, words, to ->
        // keeps the file's unread lines: an export moved to another phone loses none
        CommonWordsManager.export(CommonWords.merged(base, CommonWords.of(words), base), to)
    }

    override fun onStart() {
        super.onStart()
        kept.readAgain()
    }

    override fun onStop() {
        kept.save { viewModel.fcitx }
        ui.exitMultiSelect()
        super.onStop()
    }

    override fun onDestroyView() {
        dialogs.dismiss()
        super.onDestroyView()
    }

    companion object : SearchablePage {
        // ⋮'s items: no View to point at, said where they are
        override fun searchEntries(context: Context) = listOf(
            PageEntry(context.getString(R.string.import_file), "view:common/import", where = R.string.search_where_menu),
            PageEntry(context.getString(R.string.export_file), "view:common/export", where = R.string.search_where_menu),
            PageEntry(context.getString(R.string.delete_all), "view:common/delete_all", where = R.string.search_where_menu),
        )

        private const val REASONS_SHOWN = 8
        private const val LINE_SHOWN = 24

        @VisibleForTesting
        internal var load: () -> CommonWords = { CommonWordsManager.load() }
    }
}
