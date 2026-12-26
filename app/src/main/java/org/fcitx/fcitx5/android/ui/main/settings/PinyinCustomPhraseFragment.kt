/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2023 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings

import android.content.Context
import android.net.Uri
import android.os.Bundle
import android.text.InputFilter
import android.text.InputType
import android.text.SpannableString
import android.text.Spanned
import android.text.TextUtils
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import android.view.inputmethod.EditorInfo
import android.widget.ScrollView
import androidx.activity.result.ActivityResultLauncher
import androidx.activity.result.contract.ActivityResultContracts
import androidx.annotation.VisibleForTesting
import androidx.appcompat.app.AlertDialog
import androidx.fragment.app.Fragment
import androidx.fragment.app.activityViewModels
import kotlin.math.absoluteValue
import kotlin.math.min
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.pinyin.CustomPhraseManager
import org.fcitx.fcitx5.android.data.pinyin.customphrase.PinyinCustomPhrase
import org.fcitx.fcitx5.android.engine.phrase.CustomPhrases
import org.fcitx.fcitx5.android.engine.rs.RustTextVariables
import org.fcitx.fcitx5.android.ui.common.BaseDynamicListUi
import org.fcitx.fcitx5.android.ui.common.HoldsTyped
import org.fcitx.fcitx5.android.ui.common.PageDialogs
import org.fcitx.fcitx5.android.ui.main.MainViewModel
import org.fcitx.fcitx5.android.ui.main.MainViewModel.ButtonMode
import org.fcitx.fcitx5.android.ui.main.addEditDeleteMenu
import org.fcitx.fcitx5.android.ui.main.addOverflowMenu
import org.fcitx.fcitx5.android.ui.main.settings.search.PageEntry
import org.fcitx.fcitx5.android.ui.main.settings.search.SearchablePage
import org.fcitx.fcitx5.android.utils.materialTextInput
import org.fcitx.fcitx5.android.utils.onPositiveButtonClick
import org.fcitx.fcitx5.android.utils.str
import org.fcitx.fcitx5.android.utils.toast
import splitties.views.dsl.core.add
import splitties.views.dsl.core.lParams
import splitties.views.dsl.core.matchParent
import splitties.views.dsl.core.verticalLayout
import splitties.views.setPaddingDp

class PinyinCustomPhraseFragment : Fragment(), HoldsTyped {

    private val viewModel: MainViewModel by activityViewModels()

    private lateinit var ui: BaseDynamicListUi<PinyinCustomPhrase>

    private val dialogs = PageDialogs(this)

    override val typed get() = dialogs.typed

    private val kept = KeptList(
        this, "custom phrases", { ui }, { load() }, rows = { it }, CustomPhraseManager::saveOver, busy = { dialogs.open },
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
        importLauncher = registerForActivityResult(ActivityResultContracts.GetContent()) { it?.let(::importPhrases) }
        exportLauncher = registerForActivityResult(ActivityResultContracts.CreateDocument("text/plain")) { it?.let(::exportPhrases) }
    }

    private val keyLabel by lazy { getString(R.string.custom_phrase_key) }
    private val orderLabel by lazy { getString(R.string.custom_phrase_order) }
    private val phraseLabel by lazy { getString(R.string.custom_phrase_phrase) }

    override fun onCreateView(
        inflater: LayoutInflater,
        container: ViewGroup?,
        savedInstanceState: Bundle?
    ): View {
        kept.forget()
        ui = object : BaseDynamicListUi<PinyinCustomPhrase>(
            requireContext(),
            Mode.FreeAdd("", converter = { PinyinCustomPhrase("", 1, "") }),
            emptyList(),
            // a phrase's place among the candidates is its 候选位置, not the row's
            enableOrder = false,
            initCheckBox = { entry ->
                isChecked = entry.enabled
                setOnCheckedChangeListener { _, checked ->
                    ui.updateItem(ui.indexItem(entry), entry.copyEnabled(checked))
                }
            }
        ) {
            // nothing added before the read: it would be taken for the file's
            override fun updateFAB() {
                if (kept.readable) super.updateFAB() else fab.hide()
            }

            override fun showEntry(x: PinyinCustomPhrase): String {
                val (text, variables) = RustTextVariables.phraseForm(x.value)
                val s = x.copy(value = text).serialize()
                val firstLF = s.indexOf('\n')
                val endIndex = min(if (firstLF > 0) firstLF else s.length, 20)
                val start = if (endIndex == s.length) s else s.take(endIndex) + "…"
                return if (variables) "$start · ${getString(R.string.text_mark_variables)}" else start
            }

            override fun onBindViewHolder(holder: ViewHolder, position: Int) {
                super.onBindViewHolder(holder, position)
                tapRowToEdit(holder.nameText, holder.editButton, multiselect)
            }

            override fun showEditDialog(
                title: String,
                entry: PinyinCustomPhrase?,
                block: (PinyinCustomPhrase) -> Unit
            ) {
                val (keyLayout, keyField) = materialTextInput {
                    hint = keyLabel
                }
                keyField.apply {
                    isSingleLine = true
                    filters = arrayOf(InputFilter { source, start, end, _, _, _ -> keyTyped(source, start, end) })
                    imeOptions = EditorInfo.IME_ACTION_NEXT
                    inputType =
                        InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_NORMAL or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS
                }
                val (orderLayout, orderField) = materialTextInput {
                    hint = orderLabel
                }
                orderField.apply {
                    isSingleLine = true
                    inputType =
                        InputType.TYPE_CLASS_NUMBER or InputType.TYPE_NUMBER_VARIATION_NORMAL or InputType.TYPE_NUMBER_FLAG_SIGNED
                    imeOptions = EditorInfo.IME_ACTION_NEXT
                }
                val (phraseLayout, phraseField) = materialTextInput {
                    hint = phraseLabel
                }
                phraseField.apply {
                    isSingleLine = false
                    maxLines = 8
                }
                val help = TextVariableHelp(requireContext(), phraseField)
                entry?.apply {
                    keyField.setText(key)
                    orderField.setText(order.absoluteValue.toString(10))
                    val (text, variables) = RustTextVariables.phraseForm(value)
                    phraseField.setText(text)
                    help.tick.isChecked = variables
                }
                val layout = verticalLayout {
                    setPaddingDp(20, 10, 20, 0)
                    add(keyLayout, lParams(matchParent))
                    add(orderLayout, lParams(matchParent))
                    add(phraseLayout, lParams(matchParent))
                    add(help.tick, lParams())
                    add(help.view, lParams(matchParent))
                }
                val dialog = AlertDialog.Builder(requireContext())
                    .setTitle(title)
                    .setView(ScrollView(requireContext()).apply { addView(layout) })
                    .setPositiveButton(android.R.string.ok, null)
                    .setNegativeButton(android.R.string.cancel, null)
                    .apply {
                        if (entry != null) setNeutralButton(R.string.delete) { _, _ ->
                            ui.indexItem(entry).takeIf { it >= 0 }?.let { ui.removeItem(it) }
                        }
                    }
                    .show()
                dialogs.own(dialog, of = entry?.serialize())
                    .onPositiveButtonClick onClick@{
                        val key = keyField.str
                        if (key.isBlank()) {
                            keyField.error = getString(R.string._cannot_be_empty, keyLabel)
                            keyField.requestFocus()
                            return@onClick false
                        } else {
                            keyField.error = null
                        }
                        // a negative order is a phrase turned off; 0 would be neither, and vanish
                        val order = orderField.str.toIntOrNull()?.takeIf { it != 0 } ?: 1
                        val phrase = phraseField.str
                        if (phrase.isEmpty()) {
                            phraseField.error = getString(R.string._cannot_be_empty, phraseLabel)
                            phraseField.requestFocus()
                            return@onClick false
                        } else {
                            phraseField.error = null
                        }
                        val edited = PinyinCustomPhrase(key, order, RustTextVariables.phraseValue(phrase, help.tick.isChecked))
                        // one turned off stays off: the field shows no sign
                        block(if (entry?.enabled == false) edited.copyEnabled(false) else edited)
                        return@onClick true
                    }
                    .setCanceledOnTouchOutside(false)
            }
        }
        ui.addTouchCallback()
        ui.setViewModel(viewModel)
        return ui.root
    }

    // lower case, as the engine matches; null when unchanged, so the IME's composing span is kept
    private fun keyTyped(source: CharSequence, start: Int, end: Int): CharSequence? {
        val typed = source.subSequence(start, end)
        val kept = typed.filter { it.code in 'A'.code..'Z'.code || it.code in 'a'.code..'z'.code }.toString().lowercase()
        return when {
            kept == typed.toString() -> null
            // without the composing span, an IME that composes then appends would type the letters twice
            source is Spanned -> SpannableString(kept).also { TextUtils.copySpansFrom(source, start, start + kept.length, null, it, 0) }
            else -> kept
        }
    }

    override fun onViewCreated(view: View, savedInstanceState: Bundle?) {
        super.onViewCreated(view, savedInstanceState)
        kept.read { dialogs.askAgain(::askAgain) }
        viewModel.toolbarButton.value = ButtonMode.NONE
        addEditDeleteMenu(viewModel.toolbarButton, ui)
        addOverflowMenu(
            R.string.import_file to { importLauncher.launch("*/*") },
            R.string.export_file to { exportLauncher.launch("youmo-phrases.txt") },
            enabled = { kept.readable },
        )
    }

    private fun askAgain(of: String?) {
        val entry = of?.let { ui.entries.firstOrNull { it.serialize() == of } }
        if (entry == null) {
            ui.showEditDialog(getString(R.string.add)) { ui.addItem(item = it) }
        } else {
            ui.showEditDialog(getString(R.string.edit), entry) { if (it != entry) ui.updateItem(ui.indexItem(entry), it) }
        }
    }

    @VisibleForTesting
    internal fun importPhrases(uri: Uri) = kept.import(uri) { text ->
        val have = ui.entries.mapTo(HashSet()) { it.serialize() }
        // thousands of phrases would hold the main thread for seconds
        val phrases = withContext(Dispatchers.Default) {
            CustomPhraseManager.items(CustomPhrases.parse(text)).filter { have.add(it.serialize()) }
        }
        // the whole list is written at each save and read by the engine at each start
        val taken = phrases.take((MAX_PHRASES - ui.entries.size).coerceAtLeast(0))
        val done = getString(R.string.import_phrases_done, taken.size)
        val over = phrases.size - taken.size
        val said = if (over == 0) done else getString(R.string.import_over_limit, done, over, MAX_PHRASES)
        // one bar with the count and this import's undo (a toast went unseen under it)
        if (taken.isEmpty()) requireContext().toast(said) else ui.addItems(taken, said)
    }

    @VisibleForTesting
    internal fun exportPhrases(uri: Uri) = kept.export(uri) { _, items, to -> CustomPhraseManager.export(items, to) }

    override fun onStart() {
        super.onStart()
        kept.readAgain()
    }

    override fun onDestroyView() {
        dialogs.dismiss()
        super.onDestroyView()
    }

    override fun onStop() {
        kept.save { viewModel.fcitx }
        ui.exitMultiSelect()
        super.onStop()
    }

    companion object : SearchablePage {
        // ⋮'s items: no View to point at, said where they are
        override fun searchEntries(context: Context) = listOf(
            PageEntry(context.getString(R.string.import_file), "view:phrases/import", where = R.string.search_where_menu),
            PageEntry(context.getString(R.string.export_file), "view:phrases/export", where = R.string.search_where_menu),
        )

        @VisibleForTesting
        internal var load: () -> List<PinyinCustomPhrase> = { CustomPhraseManager.load() }

        const val MAX_PHRASES = 5000
    }

}

/** The list's own tap only ticked the hidden box. In multi-select it still ticks. */
internal fun tapRowToEdit(row: View, pen: View, multiselect: Boolean) {
    if (!multiselect) row.setOnClickListener { pen.performClick() }
}
