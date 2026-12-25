/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings

import android.content.Context
import android.content.res.Resources
import android.os.Bundle
import android.text.InputType
import android.view.LayoutInflater
import android.view.Menu
import android.view.MenuInflater
import android.view.MenuItem
import android.view.View
import android.view.ViewGroup
import android.view.inputmethod.EditorInfo
import android.widget.CheckBox
import android.widget.TextView
import androidx.activity.OnBackPressedCallback
import androidx.annotation.PluralsRes
import androidx.annotation.StringRes
import androidx.appcompat.app.AlertDialog
import androidx.core.view.MenuProvider
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.updateLayoutParams
import androidx.core.widget.doAfterTextChanged
import androidx.fragment.app.Fragment
import androidx.fragment.app.activityViewModels
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.lifecycleScope
import androidx.recyclerview.widget.DividerItemDecoration
import androidx.recyclerview.widget.LinearLayoutManager
import androidx.recyclerview.widget.RecyclerView
import com.google.android.material.button.MaterialButton
import com.google.android.material.floatingactionbutton.FloatingActionButton
import com.google.android.material.snackbar.Snackbar
import com.google.android.material.textfield.TextInputLayout
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.core.HostApi
import org.fcitx.fcitx5.android.core.InputMethodNames
import org.fcitx.fcitx5.android.core.EngineNotLoaded
import org.fcitx.fcitx5.android.core.EngineNotices
import org.fcitx.fcitx5.android.core.engineMissing
import org.fcitx.fcitx5.android.core.withEngineLibrary
import org.fcitx.fcitx5.android.daemon.HostConnection
import org.fcitx.fcitx5.android.data.pinyin.RareCharsManager
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.learn.control.LearningOp
import org.fcitx.fcitx5.android.engine.learn.control.LearningResult
import org.fcitx.fcitx5.android.engine.learn.control.LexiconView
import org.fcitx.fcitx5.android.engine.runtime.UserWord
import org.fcitx.fcitx5.android.engine.user.ImportedText
import org.fcitx.fcitx5.android.ui.common.withLoadingDialog
import org.fcitx.fcitx5.android.ui.common.HoldsTyped
import org.fcitx.fcitx5.android.ui.common.PageDialogs
import org.fcitx.fcitx5.android.ui.main.MainViewModel
import org.fcitx.fcitx5.android.utils.item
import org.fcitx.fcitx5.android.utils.lazyRoute
import org.fcitx.fcitx5.android.utils.materialTextInput
import org.fcitx.fcitx5.android.utils.navigateWithAnim
import org.fcitx.fcitx5.android.utils.onPositiveButtonClick
import org.fcitx.fcitx5.android.utils.str
import org.fcitx.fcitx5.android.utils.styledColor
import org.fcitx.fcitx5.android.utils.toast
import splitties.dimensions.dp
import splitties.resources.styledDrawable
import splitties.views.backgroundColor
import splitties.views.bottomPadding
import splitties.views.dsl.coordinatorlayout.coordinatorLayout
import splitties.views.dsl.coordinatorlayout.defaultLParams
import splitties.views.dsl.core.add
import splitties.views.dsl.core.horizontalLayout
import splitties.views.dsl.core.lParams
import splitties.views.dsl.core.matchParent
import splitties.views.dsl.core.textView
import splitties.views.dsl.core.verticalLayout
import splitties.views.dsl.core.wrapContent
import splitties.views.gravityBottomEnd
import splitties.views.gravityCenterVertical
import splitties.views.imageDrawable
import splitties.views.setPaddingDp
import timber.log.Timber
import java.io.IOException
import kotlin.math.roundToInt
import com.google.android.material.R as MaterialR

/** Thousands of rows: a search shows the list whole again rather than diffing (a search changes most of it). */
class UserWordListFragment : Fragment(), HoldsTyped {

    private val viewModel: MainViewModel by activityViewModels()

    private val args by lazyRoute<SettingsRoute.UserWordList>()
    private val source: WordSource by lazy {
        if (args.english) EnglishWords else PinyinWords(UserWord.Kind.valueOf(args.kind))
    }

    private var noPredict: TextView? = null
    private var tableBlocks: TextView? = null

    private var all = emptyList<UserWord>()

    // why the words did not load (no engine, no text pack): the count line says it, a search too, not "no words"
    @StringRes
    private var missing: Int? = null
    private var rare = RareCharsManager.NO_MARKS
    private val marksRare get() = (source as? PinyinWords)?.kind?.let { it != UserWord.Kind.BLOCKED } == true
    // a word's 「二笔：打不出，前面几码就上屏了 X」 lines, per table that cannot type it
    private var sameCode = emptyMap<String, String>()
    private var shown = emptyList<UserWord>()
    private var query = ""
    private val selected = LinkedHashSet<UserWord>()
    private var filtering: Job? = null
    private var recentFirst = false
    private var unusedOnly = false

    private val dialogs = PageDialogs(this)

    override val typed get() = dialogs.typed

    private lateinit var countView: TextView
    private var fab: FloatingActionButton? = null
    private val adapter = WordAdapter()

    private val backToList = object : OnBackPressedCallback(false) {
        override fun handleOnBackPressed() {
            selected.clear()
            selectionChanged()
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        dialogs.restore(savedInstanceState)
        savedInstanceState?.run {
            query = getString(QUERY).orEmpty()
            recentFirst = getBoolean(RECENT_FIRST)
            unusedOnly = getBoolean(UNUSED_ONLY)
        }
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        dialogs.save(outState)
        outState.putString(QUERY, query)
        outState.putBoolean(RECENT_FIRST, recentFirst)
        outState.putBoolean(UNUSED_ONLY, unusedOnly)
    }

    override fun onDestroyView() {
        dialogs.dismiss()
        super.onDestroyView()
    }

    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?, savedInstanceState: Bundle?): View {
        val ctx = requireContext()
        val (searchLayout, searchField) = ctx.materialTextInput {
            hint = getString(source.searchHint)
        }
        searchLayout.endIconMode = TextInputLayout.END_ICON_CLEAR_TEXT
        searchField.apply {
            isSingleLine = true
            imeOptions = EditorInfo.IME_ACTION_SEARCH
            setText(query)
            doAfterTextChanged {
                query = it.toString()
                filter(immediately = false)
            }
        }
        countView = ctx.textView {
            setPaddingDp(20, 4, 20, 8)
            setTextColor(ctx.styledColor(android.R.attr.textColorSecondary))
        }
        if (!args.english && args.kind == UserWord.Kind.BLOCKED.name) {
            noPredict = entryRow(ctx, LearningOp.Listed.NO_PREDICT)
            tableBlocks = entryRow(ctx, LearningOp.Listed.TABLE_BLOCKS).apply { visibility = View.GONE }
        }
        val recycler = RecyclerView(ctx).apply {
            layoutManager = LinearLayoutManager(ctx)
            adapter = this@UserWordListFragment.adapter
            addItemDecoration(DividerItemDecoration(ctx, DividerItemDecoration.VERTICAL))
            clipToPadding = false
        }
        val fab = source.addLabel?.let { label ->
            FloatingActionButton(ctx).apply {
                this@UserWordListFragment.fab = this
                imageDrawable = ctx.getDrawable(R.drawable.ic_baseline_plus_24)
                contentDescription = getString(label)
                setOnClickListener { addWord(label) }
            }
        }
        val root = ctx.coordinatorLayout {
            backgroundColor = ctx.styledColor(android.R.attr.colorBackground)
            add(ctx.verticalLayout {
                add(searchLayout, lParams(matchParent) { setMargins(dp(16), dp(8), dp(16), 0) })
                add(countView, lParams(matchParent))
                noPredict?.let { add(it, lParams(matchParent)) }
                tableBlocks?.let { add(it, lParams(matchParent)) }
                add(recycler, lParams(matchParent, 0) { weight = 1f })
            }, defaultLParams(matchParent, matchParent))
            fab?.let {
                add(it, defaultLParams(wrapContent, wrapContent) {
                    gravity = gravityBottomEnd
                    setMargins(dp(16), dp(16), dp(16), dp(16))
                })
            }
        }
        ViewCompat.setOnApplyWindowInsetsListener(root) { _, insets ->
            val bottom = insets.getInsets(WindowInsetsCompat.Type.navigationBars()).bottom
            recycler.bottomPadding = bottom + if (fab != null) ctx.dp(88) else 0
            fab?.updateLayoutParams<ViewGroup.MarginLayoutParams> { bottomMargin = bottom + ctx.dp(16) }
            insets
        }
        return root
    }

    override fun onViewCreated(view: View, savedInstanceState: Bundle?) {
        super.onViewCreated(view, savedInstanceState)
        requireActivity().onBackPressedDispatcher.addCallback(viewLifecycleOwner, backToList)
        requireActivity().addMenuProvider(object : MenuProvider {
            override fun onCreateMenu(menu: Menu, menuInflater: MenuInflater) {
                if (selected.isEmpty()) {
                    if (source.dated) {
                        menu.check(R.string.learning_sort_recent, recentFirst) { recentFirst = it }
                        menu.check(R.string.learning_filter_unused, unusedOnly) { unusedOnly = it }
                    }
                    return
                }
                val tint = requireContext().styledColor(android.R.attr.colorControlNormal)
                menu.item(R.string.select_all, R.drawable.ic_baseline_select_all_24, tint, showAsAction = true) {
                    selected.addAll(shown)
                    selectionChanged()
                }
                menu.item(R.string.delete_selected, R.drawable.ic_baseline_delete_24, tint, showAsAction = true) {
                    confirmRemove(selected.toList())
                }
            }

            override fun onMenuItemSelected(menuItem: MenuItem) = false
        }, viewLifecycleOwner, Lifecycle.State.STARTED)
        load()
    }

    override fun onStart() {
        super.onStart()
        setTitle()
        countEntryRows()
    }

    private fun setTitle() {
        viewModel.setToolbarTitle(
            if (selected.isEmpty()) getString(source.title)
            else getString(R.string.selected_count, selected.size)
        )
    }

    private fun entryRow(ctx: Context, what: LearningOp.Listed) = ctx.textView {
        setPaddingDp(20, 12, 20, 12)
        minHeight = dp(48)
        gravity = gravityCenterVertical
        background = ctx.styledDrawable(android.R.attr.selectableItemBackground)
        setOnClickListener { navigateWithAnim(SettingsRoute.LearnedItems(what.name)) }
    }

    // each time the page shows: back from that page, some may be predicted or shown again
    private fun countEntryRows() {
        val row = noPredict ?: return
        lifecycleScope.launch {
            val overview = onFcitx("Reading the predictions turned off failed") { learning(LearningOp.Overview) }.getOrNull()
            val n = (overview as? LearningResult.Overview)?.noPredict ?: 0
            row.text = getString(R.string.learning_no_predict_entry, n)
            val blocks = tableBlocks ?: return@launch
            val listed = onFcitx("Reading the tables' blocks failed") { learning(LearningOp.ListItems(LearningOp.Listed.TABLE_BLOCKS)) }.getOrNull()
            val m = (listed as? LearningResult.Listed)?.items?.size ?: 0
            blocks.text = getString(R.string.learning_table_blocks_entry, m)
            blocks.visibility = if (m == 0) View.GONE else View.VISIBLE
        }
    }

    private fun load() {
        lifecycleScope.launch {
            // no engine: said where the count goes (no toast as well), not an empty list
            all = onFcitx("Reading user words failed", toastsWhy = false) { source.words(this) }.getOrElse {
                missing = engineMissing(requireContext())?.also { why -> countView.text = getString(why) }
                return@launch
            }
            missing = null
            // off the main thread (runOnReady runs on the caller's)
            if (marksRare) rare = withContext(Dispatchers.IO) { RareCharsManager.marks() }
            // by word and reading: a learned word's count may have changed since it was picked
            val picked = selected.mapTo(HashSet()) { it.text to it.pinyin }
            selected.clear()
            all.filterTo(selected) { (it.text to it.pinyin) in picked }
            filter(immediately = true)
            selectionChanged()
            dialogs.askAgain { of ->
                val word = all.firstOrNull { named(it) == of }
                if (word != null) editWord(word) else source.addLabel?.let(::addWord)
            }
            loadSameCodes()
        }
    }

    // the user's own words only: a blocked word is offered nowhere anyway
    private suspend fun loadSameCodes() {
        if (args.english || args.kind == UserWord.Kind.BLOCKED.name) return
        val texts = all.map { it.text }
        val found = onFcitx("Reading the tables' codes failed") {
            val tables = enabledIme().filter { InputMethodCatalog.hasTableKeys(it.uniqueName) }
            tables to if (tables.isEmpty()) emptyMap() else sameCodes(texts, tables.map { it.uniqueName })
        }.getOrElse { return }
        val ctx = context ?: return
        val names = found.first.associate { it.uniqueName to InputMethodNames.of(ctx, it) }
        val codes = found.second
        sameCode = codes.mapValues { (_, words) ->
            words.joinToString("\n") { (im, word) -> getString(R.string.cut_short_by, names[im] ?: im, word) }
        }
        adapter.notifyDataSetChanged()
    }

    private fun Menu.check(@StringRes title: Int, checked: Boolean, set: (Boolean) -> Unit) {
        add(title).apply {
            isCheckable = true
            isChecked = checked
            setOnMenuItemClickListener {
                set(!checked)
                requireActivity().invalidateMenu()
                filter(immediately = true)
                true
            }
        }
    }

    private fun filter(immediately: Boolean) {
        filtering?.cancel()
        // a load ending after the page is left has nothing to show
        val owner = viewLifecycleOwnerLiveData.value ?: return
        filtering = owner.lifecycleScope.launch {
            if (!immediately) delay(SEARCH_DELAY)
            val q = searchKey(query)
            val words = if (source.dated) LexiconView.arrange(all, recentFirst, unusedOnly) else all
            shown = if (q.isEmpty()) words else withContext(Dispatchers.Default) { searchWords(words, q) }
            adapter.notifyDataSetChanged()
            countView.text = missing?.let { getString(it) } ?: when {
                words.isEmpty() && all.isNotEmpty() -> getString(R.string.learning_filter_unused_none, all.size)
                words.isEmpty() -> getString(R.string.word_list_empty)
                q.isEmpty() -> resources.getQuantityString(R.plurals.word_list_count, words.size, words.size)
                else -> getString(R.string.word_list_found, shown.size, words.size)
            }
        }
    }

    private fun selectionChanged() {
        backToList.isEnabled = selected.isNotEmpty()
        // adding while choosing what to delete would be a muddle
        fab?.let { if (selected.isEmpty()) it.show() else it.hide() }
        requireActivity().invalidateMenu()
        setTitle()
        adapter.notifyDataSetChanged()
    }

    private fun toggle(word: UserWord) {
        if (!selected.remove(word)) selected += word
        selectionChanged()
    }

    private fun confirmRemove(words: List<UserWord>) {
        if (words.isEmpty()) return
        val dialog = AlertDialog.Builder(requireContext())
            .setMessage(resources.getQuantityString(source.confirmRemove, words.size, words.size))
            .setPositiveButton(source.removeLabel) { _, _ -> remove(words) }
            .setNegativeButton(android.R.string.cancel, null)
            .show()
        dialogs.own(dialog)
    }

    private fun remove(words: List<UserWord>) {
        val ctx = requireContext()
        lifecycleScope.withLoadingDialog(ctx) {
            try {
                val undo = viewModel.fcitx.runOnReady { sayIfNotKept(R.string.learning_change_refused) { source.remove(this, words) } }
                selected.removeAll(words.toSet())
                all = words()
                filter(immediately = true)
                selectionChanged()
                if (undo != LearningResult.NO_UNDO) offerUndo(words.size, undo)
            } catch (e: CancellationException) {
                throw e
            } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
                // shown, where uncaught it would close the app
                Timber.w(e, "Removing user words failed")
                ctx.toast(e)
            }
        }
    }

    private suspend fun words() = viewModel.fcitx.runOnReady { source.words(this) }

    // back together, what was learned since kept; offered again where the disk refused it. The engine holds what was
    // removed till the offer is gone
    private fun offerUndo(n: Int, token: Long) {
        val root = view ?: return
        val fcitx = viewModel.fcitx
        // a tap as the bar times out is still dismissed as timed out
        var asked = false
        Snackbar.make(root, resources.getQuantityString(R.plurals.learning_removed, n, n), Snackbar.LENGTH_LONG)
            .setAction(R.string.learning_undo) {
                asked = true
                val app = root.context.applicationContext
                // on the connection's scope: the page may be left as it is tapped
                fcitx.lifecycleScope.launch {
                    val undone = try {
                        fcitx.runOnReady { EngineNotices.saidByPage(R.string.learning_unkept) { learning(LearningOp.Undo(token)) } }
                    } catch (e: CancellationException) {
                        throw e
                    } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
                        Timber.w(e, "Taking a removal back failed")
                        app.toast(e)
                        return@launch
                    }
                    when (undone) {
                        LearningResult.Unavailable -> app.toast(engineMissing(app) ?: R.string.learning_undo_gone)
                        LearningResult.Failed -> app.toast(R.string.learning_undo_failed)
                        else -> {}
                    }
                    if (!isAdded) return@launch
                    load()
                    if (undone == LearningResult.Failed) offerUndo(n, token)
                }
            }
            .addCallback(object : Snackbar.Callback() {
                override fun onDismissed(transientBottomBar: Snackbar?, event: Int) {
                    if (!asked) undoGone(fcitx, token)
                }
            })
            .show()
    }

    private fun undoGone(fcitx: HostConnection, token: Long) {
        fcitx.lifecycleScope.launch {
            try {
                fcitx.runOnReady { learning(LearningOp.UndoGone(token)) }
            } catch (e: CancellationException) {
                throw e
            } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
                Timber.w(e, "Letting a removal go failed")
            }
        }
    }

    private fun restoreCorrection(word: UserWord) {
        lifecycleScope.launch {
            onFcitx(SAVING_FAILED) { sayIfNotKept { learning(LearningOp.RestoreCorrection(listOf(word.text))) } }.getOrElse { return@launch }
            // a failure is shown, not thrown
            load()
        }
    }

    private fun voiceAlwaysOff(word: UserWord) {
        lifecycleScope.launch {
            onFcitx(SAVING_FAILED) { learning(LearningOp.VoiceAlways(word.text, on = false)) }.getOrElse { return@launch }
            load()
        }
    }

    /**
     * Logged and shown where uncaught it would close the app; a [Result] as [block] may itself give null. With no
     * engine or text pack, whatever was thrown (Rust's no-data IOException need not name the pack), why is said:
     * toasted unless [toastsWhy] is false (the caller shows it).
     */
    private suspend fun <T> onFcitx(failed: String, toastsWhy: Boolean = true, block: suspend HostApi.() -> T): Result<T> {
        val ctx = requireContext()
        return try {
            Result.success(viewModel.fcitx.runOnReady(block))
        } catch (e: CancellationException) {
            throw e
        } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
            Timber.w(e, failed)
            val why = engineMissing(ctx)
            if (why == null) ctx.toast(e) else if (toastsWhy) ctx.toast(why)
            Result.failure(e)
        }
    }

    private fun act(word: UserWord) {
        val held = rare(word.text)
        val actions = wordActions(source, word, held)
        val dialog = AlertDialog.Builder(requireContext())
            .setTitle("${word.text}  ${word.pinyin}".trim())
            .setItems(actions.map { if (it == R.string.rare_allow_one) getString(it, held.first()) else getString(it) }.toTypedArray()) { _, which ->
                when (actions[which]) {
                    R.string.rare_allow_one, R.string.rare_allow_these -> allowRare(held) { load() }
                    R.string.edit -> editWord(word)
                    R.string.english_restore_correction -> restoreCorrection(word)
                    R.string.voice_always_cancel -> voiceAlwaysOff(word)
                    else -> remove(listOf(word))
                }
            }
            .show()
        dialogs.own(dialog)
    }

    private fun allowRare(chars: List<String>, then: () -> Unit) {
        val levels = RareCharsManager.levels ?: return
        val ctx = requireContext().applicationContext
        lifecycleScope.launch {
            try {
                withContext(Dispatchers.IO) { RareCharsManager.allow(chars, levels) }
            } catch (e: IOException) {
                Timber.w(e, "rare characters: let through")
                if (e is RareCharsManager.Newer) ctx.toast(R.string.rare_chars_newer) else ctx.toast(e)
                return@launch
            }
            onFcitx("Reloading the engine failed") { reloadEngine() }
            rare = withContext(Dispatchers.IO) { RareCharsManager.marks() }
            then()
        }
    }

    private fun addWord(@StringRes title: Int) = when (val list = source) {
        EnglishWords -> addEnglish(title)
        is PinyinWords -> edit(title, null) { text, pinyin -> list.add(this, text, pinyin) }
    }

    private fun editWord(word: UserWord) = edit(R.string.edit, word) { text, pinyin -> editUserWord(word, text, pinyin) }

    private fun named(word: UserWord) = "${word.text}\n${word.pinyin}"

    private fun addEnglish(@StringRes title: Int) {
        val ctx = requireContext()
        val (layout, field) = ctx.materialTextInput { hint = getString(R.string.word_text) }
        field.apply {
            isSingleLine = true
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS
        }
        val padded = ctx.verticalLayout {
            setPaddingDp(20, 10, 20, 0)
            add(layout, lParams(matchParent))
        }
        val shown = AlertDialog.Builder(ctx)
            .setTitle(title)
            .setView(padded)
            .setPositiveButton(android.R.string.ok, null)
            .setNegativeButton(android.R.string.cancel, null)
            .show()
        dialogs.own(shown)
            .onPositiveButtonClick onClick@{
                val dialog = this
                val text = field.str.trim()
                lifecycleScope.launch {
                    val added = onFcitx(SAVING_FAILED) { addEnglishWord(text) }.getOrElse { return@launch }
                    if (added) {
                        dialog.dismiss()
                        load()
                    } else {
                        field.error = getString(R.string.english_word_invalid)
                    }
                }
                false
            }
    }

    /** Blank pinyin is filled in for the user to check. */
    private fun edit(title: Int, word: UserWord?, save: suspend HostApi.(String, String) -> Boolean) {
        val ctx = requireContext()
        val (textLayout, textField) = ctx.materialTextInput { hint = getString(R.string.word_text) }
        textField.apply {
            isSingleLine = true
            imeOptions = EditorInfo.IME_ACTION_NEXT
        }
        val (pinyinLayout, pinyinField) = ctx.materialTextInput { hint = getString(R.string.word_pinyin) }
        pinyinLayout.helperText = getString(R.string.word_table_code_hint)
        pinyinField.apply {
            isSingleLine = true
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS or InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD
        }
        word?.let {
            textField.setText(it.text)
            pinyinField.setText(it.pinyin)
        }
        // a held character said at once, with a button to let it through; saving not stopped
        val allow = MaterialButton(ctx, null, MaterialR.attr.materialButtonOutlinedStyle).apply { visibility = View.GONE }
        fun sayRare() {
            val held = rare(textField.str)
            textLayout.helperText = held.takeIf { it.isNotEmpty() }?.let { getString(R.string.rare_add_hint, it.joinToString("、")) }
            allow.visibility = if (held.isEmpty()) View.GONE else View.VISIBLE
            allow.setText(if (held.size > 1) R.string.rare_allow_these else R.string.rare_allow_this)
            // the list behind is reread too: its words with the character are no longer marked
            allow.setOnClickListener {
                allowRare(held) {
                    sayRare()
                    load()
                }
            }
        }
        textField.doAfterTextChanged { sayRare() }
        sayRare()
        val layout = ctx.verticalLayout {
            setPaddingDp(20, 10, 20, 0)
            add(textLayout, lParams(matchParent))
            add(allow, lParams(wrapContent))
            add(pinyinLayout, lParams(matchParent))
        }
        val shown = AlertDialog.Builder(ctx)
            .setTitle(title)
            .setView(layout)
            .setPositiveButton(android.R.string.ok, null)
            .setNegativeButton(android.R.string.cancel, null)
            .show()
        dialogs.own(shown, of = word?.let(::named))
            .onPositiveButtonClick onClick@{
                val text = textField.str.trim()
                val pinyin = pinyinField.str
                if (text.isEmpty()) {
                    textField.error = getString(R.string._cannot_be_empty, getString(R.string.word_text))
                    return@onClick false
                }
                val dialog = this
                if (pinyin.isBlank()) {
                    lifecycleScope.launch {
                        val guessed = onFcitx("Reading a word's pinyin failed") { pinyinOf(text) }.getOrElse { return@launch }
                        if (guessed == null) {
                            pinyinField.error = getString(R.string.word_pinyin_unknown)
                        } else {
                            pinyinField.setText(guessed)
                        }
                    }
                    return@onClick false
                }
                val read = try {
                    withEngineLibrary { ImportedText.typedPinyin(text, pinyin) }
                } catch (e: EngineNotLoaded) {
                    Timber.w(e, "a typed word's pinyin")
                    context.toast(e)
                    return@onClick false
                }
                if (read == null) {
                    pinyinField.error = getString(R.string.word_pinyin_invalid)
                    return@onClick false
                }
                if (word != null && word.text.trim() == text && ImportedText.typedPinyin(word.text, word.pinyin) == read) return@onClick true
                lifecycleScope.launch {
                    val saved = onFcitx(SAVING_FAILED) { save(text, pinyin) }.getOrElse { return@launch }
                    if (saved) {
                        dialog.dismiss()
                        load()
                    } else {
                        pinyinField.error = getString(R.string.word_pinyin_invalid)
                    }
                }
                false
            }
    }

    private inner class WordHolder(val root: View, val text: TextView, val detail: TextView, val check: CheckBox) :
        RecyclerView.ViewHolder(root)

    private inner class WordAdapter : RecyclerView.Adapter<WordHolder>() {
        override fun getItemCount() = shown.size

        override fun onCreateViewHolder(parent: ViewGroup, viewType: Int): WordHolder {
            val ctx = parent.context
            val text = ctx.textView { textSize = 18f }
            val detail = ctx.textView { setTextColor(ctx.styledColor(android.R.attr.textColorSecondary)) }
            // the row takes the tap: the box only shows it
            val check = CheckBox(ctx).apply {
                isClickable = false
                isFocusable = false
            }
            val root = ctx.horizontalLayout {
                gravity = gravityCenterVertical
                setPaddingDp(20, 10, 12, 10)
                background = ctx.styledDrawable(android.R.attr.selectableItemBackground)
                add(ctx.verticalLayout {
                    add(text, lParams(matchParent))
                    add(detail, lParams(matchParent))
                }, lParams(0, wrapContent) { weight = 1f })
                add(check, lParams(wrapContent, wrapContent))
                layoutParams = RecyclerView.LayoutParams(matchParent, wrapContent)
            }
            return WordHolder(root, text, detail, check)
        }

        override fun onBindViewHolder(holder: WordHolder, position: Int) {
            val word = shown[position]
            holder.text.text = word.text
            val held = rare(word.text)
            holder.detail.text = listOfNotNull(
                source.detail(resources, word),
                sameCode[word.text],
                held.takeIf { it.isNotEmpty() }?.let { getString(R.string.rare_word_has, it.joinToString("、")) },
            ).joinToString("\n")
            holder.check.visibility = if (selected.isEmpty()) View.GONE else View.VISIBLE
            holder.check.isChecked = word in selected
            holder.root.setOnClickListener { if (selected.isEmpty()) act(word) else toggle(word) }
            holder.root.setOnLongClickListener {
                toggle(word)
                true
            }
        }
    }

    companion object {
        private const val SEARCH_DELAY = 150L
        private const val QUERY = "query"
        private const val RECENT_FIRST = "recent_first"
        private const val UNUSED_ONLY = "unused_only"
        private const val SAVING_FAILED = "Saving a user word failed"
    }
}

internal sealed class WordSource(
    @StringRes val title: Int,
    @StringRes val searchHint: Int,
    @StringRes val addLabel: Int?,
    @StringRes val removeLabel: Int,
    @PluralsRes val confirmRemove: Int,
    val editable: Boolean,
    val dated: Boolean = false,
) {
    abstract suspend fun words(fcitx: HostApi): List<UserWord>

    /** Returns the undo token, or [LearningResult.NO_UNDO]. */
    abstract suspend fun remove(fcitx: HostApi, words: List<UserWord>): Long

    abstract fun detail(res: Resources, word: UserWord): String

    // a table's word is under the code its rules give it: nothing to edit
    fun canEdit(word: UserWord) = editable && word.table.isEmpty()
}

/** A blocked one is unblocked, not edited. */
internal class PinyinWords(val kind: UserWord.Kind) : WordSource(
    title = UserWordsFragment.title(kind),
    searchHint = R.string.search_words_hint,
    addLabel = when (kind) {
        UserWord.Kind.ADDED -> R.string.add_word
        UserWord.Kind.LEARNED -> null
        UserWord.Kind.BLOCKED -> R.string.block_word
    },
    removeLabel = when (kind) {
        UserWord.Kind.ADDED -> R.string.delete
        UserWord.Kind.LEARNED -> R.string.learning_delete
        UserWord.Kind.BLOCKED -> R.string.unblock_word
    },
    confirmRemove = when (kind) {
        UserWord.Kind.ADDED -> R.plurals.confirm_delete_words
        UserWord.Kind.LEARNED -> R.plurals.confirm_delete_words
        UserWord.Kind.BLOCKED -> R.plurals.confirm_unblock_words
    },
    editable = kind != UserWord.Kind.BLOCKED,
    dated = kind != UserWord.Kind.BLOCKED,
) {
    override suspend fun words(fcitx: HostApi) = fcitx.userWords(kind)

    override suspend fun remove(fcitx: HostApi, words: List<UserWord>): Long =
        (fcitx.learning(LearningOp.RemoveWords(words)) as? LearningResult.Done)?.undo ?: LearningResult.NO_UNDO

    suspend fun add(fcitx: HostApi, text: String, pinyin: String) =
        if (kind == UserWord.Kind.BLOCKED) fcitx.blockUserWord(text, pinyin) else fcitx.addUserWord(text, pinyin)

    override fun detail(res: Resources, word: UserWord): String {
        val said = if (word.table.isNotEmpty()) {
            res.getString(R.string.word_table_detail, InputMethodNames.of(res, word.table, word.table), word.pinyin)
        } else if (word.kind == UserWord.Kind.LEARNED) {
            val times = word.count.roundToInt().coerceAtLeast(1)
            res.getQuantityString(R.plurals.word_typed_times, times, word.pinyin, times)
        } else if (word.kind == UserWord.Kind.BLOCKED && word.pinyin.isEmpty()) {
            // all-lower-case matches any case, any other (iPhone) as written
            res.getString(if (word.text == word.text.lowercase()) R.string.english_block_detail else R.string.english_block_detail_exact)
        } else if (word.voiceAlways) {
            res.getString(R.string.voice_always_detail, word.pinyin)
        } else {
            word.pinyin
        }
        if (word.lastUsed == UserWord.NEVER) return said
        // a day, not a time: the record keeps no more
        return res.getString(R.string.learning_last_used, said, formatLocalDay(word.lastUsed))
    }
}

internal object EnglishWords : WordSource(
    title = R.string.english_words,
    searchHint = R.string.search_english_words_hint,
    addLabel = R.string.add_word,
    removeLabel = R.string.forget_word,
    confirmRemove = R.plurals.confirm_forget_words,
    editable = false,
) {
    override suspend fun words(fcitx: HostApi) = fcitx.englishWords()

    override suspend fun remove(fcitx: HostApi, words: List<UserWord>): Long =
        (fcitx.learning(LearningOp.ForgetEnglish(words.map { it.text })) as? LearningResult.Done)?.undo ?: LearningResult.NO_UNDO

    // whether it is still corrected first: an added word may never have been typed
    override fun detail(res: Resources, word: UserWord): String {
        if (word.neverCorrected) return res.getString(R.string.english_word_learned)
        val times = word.count.roundToInt().coerceAtLeast(1)
        return res.getQuantityString(R.plurals.english_word_typed_times, times, times)
    }
}

private val SEARCH_IGNORED = Regex("[\\s']")

/** A row's menu, as string ids in order; [held] the word's characters the rare-character filter holds back. */
internal fun wordActions(source: WordSource, word: UserWord, held: List<String>): List<Int> = buildList {
    if (held.isNotEmpty()) add(if (held.size == 1) R.string.rare_allow_one else R.string.rare_allow_these)
    if (source.canEdit(word)) add(R.string.edit)
    if (source == EnglishWords && word.neverCorrected) add(R.string.english_restore_correction)
    if (word.voiceAlways) add(R.string.voice_always_cancel)
    add(source.removeLabel)
}

internal fun searchKey(query: String): String = query.trim().lowercase().replace(SEARCH_IGNORED, "")

/** Read as a key is (don't as dont, pinyin however spaced); prefix matches first. */
internal fun searchWords(words: List<UserWord>, key: String): List<UserWord> {
    val (starting, within) = words.mapNotNull { word ->
        val text = searchKey(word.text)
        val pinyin = searchKey(word.pinyin)
        when {
            text.startsWith(key) || pinyin.startsWith(key) -> word to true
            key in text || key in pinyin -> word to false
            else -> null
        }
    }.partition { it.second }
    return starting.map { it.first } + within.map { it.first }
}
