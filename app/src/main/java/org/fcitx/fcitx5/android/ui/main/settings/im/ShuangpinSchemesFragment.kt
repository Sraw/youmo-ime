/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings.im

import android.app.AlertDialog
import android.content.Context
import android.content.Intent
import android.graphics.Typeface
import android.net.Uri
import android.os.Bundle
import android.text.InputType
import android.view.Gravity
import android.view.View
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import androidx.activity.result.ActivityResultLauncher
import androidx.activity.result.contract.ActivityResultContracts
import androidx.annotation.StringRes
import androidx.annotation.VisibleForTesting
import androidx.core.os.bundleOf
import androidx.fragment.app.activityViewModels
import androidx.lifecycle.lifecycleScope
import com.google.android.material.button.MaterialButton
import java.io.IOException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.core.ShuangpinNames
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.rs.RustSchemes
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.ui.common.HoldsTyped
import org.fcitx.fcitx5.android.ui.main.MainViewModel
import org.fcitx.fcitx5.android.ui.main.settings.KeyCapsPageFragment
import org.fcitx.fcitx5.android.ui.main.settings.SettingsRoute
import org.fcitx.fcitx5.android.ui.main.settings.exportTo
import org.fcitx.fcitx5.android.ui.main.settings.openInputStreamOrThrow
import org.fcitx.fcitx5.android.ui.main.settings.readAtMost
import org.fcitx.fcitx5.android.ui.main.settings.search.PageEntry
import org.fcitx.fcitx5.android.ui.main.settings.search.SearchAnchors
import org.fcitx.fcitx5.android.ui.main.settings.search.SearchHighlight
import org.fcitx.fcitx5.android.ui.main.settings.search.SearchablePage
import org.fcitx.fcitx5.android.ui.main.settings.showingFileErrors
import org.fcitx.fcitx5.android.utils.lazyRoute
import org.fcitx.fcitx5.android.utils.queryFileName
import org.fcitx.fcitx5.android.utils.styledColor
import splitties.dimensions.dp

/** 我的双拼方案: every scheme with its keys; the user's own are added, renamed, edited, shared and deleted here. */
class ShuangpinSchemesFragment : KeyCapsPageFragment(), SearchAnchors, HoldsTyped {

    private val viewModel: MainViewModel by activityViewModels()
    private val route by lazyRoute<SettingsRoute.ShuangpinSchemes>()

    private lateinit var importLauncher: ActivityResultLauncher<String>
    private lateinit var saveLauncher: ActivityResultLauncher<String>

    // kept with the page, which may be recreated meanwhile
    private var beingSaved: String? = null
    private var opened = false
    private var asked: Asked? = null
    private var askAgain: Bundle? = null
    private var listing: Job? = null

    @get:VisibleForTesting
    internal var asking: AlertDialog? = null
        private set

    /** What went wrong or was left out, over [asking]. */
    @get:VisibleForTesting
    internal var telling: AlertDialog? = null
        private set

    @get:VisibleForTesting
    internal var rows: List<RustSchemes.Row> = emptyList()
        private set

    private val dir get() = ShuangpinNames.dir(requireContext())

    override val typed get() = asked?.let { it.typed.text.toString() != it.was } ?: false

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        beingSaved = savedInstanceState?.getString(BEING_SAVED)
        opened = savedInstanceState?.getBoolean(OPENED) == true
        askAgain = savedInstanceState?.getBundle(ASKED)
        // .youmosp has no MIME type, so the picker shows every file: the content decides
        importLauncher = registerForActivityResult(ActivityResultContracts.GetContent()) { uri ->
            if (uri != null) lifecycleScope.launch { readFile(uri) }
        }
        saveLauncher = registerForActivityResult(ActivityResultContracts.CreateDocument("application/octet-stream")) { uri ->
            val id = beingSaved
            beingSaved = null
            if (uri != null && id != null) saveTo(uri, id)
        }
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putString(BEING_SAVED, beingSaved)
        outState.putBoolean(OPENED, opened)
        outState.putBundle(ASKED, asked?.kept() ?: askAgain)
    }

    override fun onViewCreated(view: View, savedInstanceState: Bundle?) {
        super.onViewCreated(view, savedInstanceState)
        askAgain?.let(::ask)
        askAgain = null
        val uri = route.uri.takeUnless { opened } ?: return
        lifecycleScope.launch {
            readFile(Uri.parse(uri))
            opened = true
        }
    }

    override fun onDestroyView() {
        askAgain = asked?.kept()
        asked = null
        listOfNotNull(telling, asking).forEach { it.dismiss() }
        telling = null
        asking = null
        super.onDestroyView()
    }

    override fun rebuild() {
        listing?.cancel()
        listing = viewLifecycleOwner.lifecycleScope.launch {
            val ctx = requireContext()
            val dir = dir
            val stored = viewModel.fcitx.runOnReady { imOptions(InputMethodCatalog.SHUANGPIN) }?.get(EngineSettings.SHUANGPIN_PROFILE).orEmpty()
            val read = withContext(Dispatchers.IO) { RustSchemes.rows(dir, stored).map { it to RustSchemes.map(dir, it.stored) } }
            rows = read.map { it.first }
            content.removeAllViews()
            content.addView(MaterialButton(ctx).apply {
                setText(R.string.scheme_add)
                tag = ADD
                setOnClickListener { add() }
            }, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT))
            read.forEach { (row, map) -> content.addView(card(ctx, row, map)) }
            SearchHighlight.ready(this@ShuangpinSchemesFragment)
        }
    }

    override fun reveal(id: String, found: (View) -> Unit) {
        content.findViewWithTag<View>(id)?.let(found)
    }

    private fun card(ctx: Context, row: RustSchemes.Row, map: RustSchemes.KeyMap?): View = LinearLayout(ctx).apply {
        orientation = LinearLayout.VERTICAL
        setPadding(0, ctx.dp(20), 0, 0)
        addView(LinearLayout(ctx).apply {
            gravity = Gravity.CENTER_VERTICAL
            addView(TextView(ctx).apply {
                text = shownName(ctx, row)
                textSize = 18f
                typeface = Typeface.DEFAULT_BOLD
            }, LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f))
            if (row.inUse) addView(note(ctx, ctx.getString(R.string.scheme_in_use)).apply { setTextColor(ctx.styledColor(android.R.attr.colorAccent)) })
        })
        if (map != null) addMap(ctx, map) else addView(note(ctx, ctx.getString(R.string.scheme_unread)))
        minimumHeight = ctx.dp(TOUCH_DP)
        isFocusable = true
        setOnClickListener { menu(row) }
    }

    private fun LinearLayout.addMap(ctx: Context, map: RustSchemes.KeyMap) {
        addView(SchemeMapView(ctx, map), LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT)
        if (map.zero.isNotEmpty()) addView(note(ctx, ctx.getString(R.string.scheme_zero, map.zero)))
    }

    private fun note(ctx: Context, said: String) = TextView(ctx).apply {
        text = said
        textSize = 14f
        setTextColor(ctx.styledColor(android.R.attr.textColorSecondary))
        setPadding(0, ctx.dp(4), 0, 0)
    }

    private fun shownName(ctx: Context, row: RustSchemes.Row) = if (row.own) row.name else ShuangpinNames.of(ctx, row.stored) ?: row.name

    private class Act(@StringRes val title: Int, val run: () -> Unit)

    @VisibleForTesting
    internal fun menu(row: RustSchemes.Row) {
        val ctx = requireContext()
        val acts = buildList {
            if (!row.inUse && row.reads) add(Act(R.string.scheme_use) { use(row.stored) })
            if (row.own && row.reads) {
                add(Act(R.string.scheme_rename) { rename(row.stored, row.name) })
                add(Act(R.string.scheme_edit) { edit(row.stored) })
                add(Act(R.string.scheme_share) { share(row) })
                add(Act(R.string.scheme_save_file) { save(row) })
            }
            if (row.own) add(Act(R.string.delete) { delete(row) })
        }
        if (acts.isNotEmpty()) choose(shownName(ctx, row), acts)
    }

    private fun choose(title: String, acts: List<Act>) {
        val ctx = requireContext()
        ask(AlertDialog.Builder(ctx).setTitle(title).setItems(acts.map { ctx.getString(it.title) }.toTypedArray()) { _, i -> acts[i].run() })
    }

    private enum class What { PASTE, RENAME, EDIT, IMPORT }

    /** A dialog the user types in, made again with the page; [of]: a scheme's id, or the name of the file of [bytes]. */
    private class Asked(val what: What, val typed: EditText, val of: String = "", val bytes: ByteArray = ByteArray(0)) {
        /** What the box held before the user typed, before the page was made again too. */
        var was = typed.text.toString()

        fun kept(): Bundle? {
            val text = typed.text.toString()
            // longer than any scheme, and than a saved state has room for
            if (text.length > MOST_BYTES) return null
            return bundleOf(WHAT to what.name, OF to of, BYTES to bytes, TYPED to text, WAS to was)
        }
    }

    private fun ask(again: Bundle) {
        val typed = again.getString(TYPED)
        val of = again.getString(OF).orEmpty()
        when (again.getString(WHAT)?.let(What::valueOf)) {
            What.PASTE -> paste(typed.orEmpty())
            What.RENAME -> rename(of, typed.orEmpty())
            What.EDIT -> edit(of, typed.orEmpty())
            What.IMPORT -> look(again.getByteArray(BYTES) ?: ByteArray(0), of, typed)
            null -> Unit
        }
        again.getString(WAS)?.let { asked?.was = it }
    }

    private fun ask(dialog: AlertDialog.Builder, typing: Asked? = null) {
        asking?.dismiss()
        asked = typing
        asking = dialog.setOnDismissListener { if (it === asking) asked = null }.show()
    }

    private fun tell(@StringRes title: Int, said: String) {
        telling?.dismiss()
        telling = AlertDialog.Builder(requireContext()).setTitle(title).setMessage(said).setPositiveButton(android.R.string.ok, null).show()
    }

    /** The setting written, again where it is as it was: the engine and the keyboards read its file anew. */
    private suspend fun apply(stored: String) {
        choose(stored)
        if (view != null) rebuild()
    }

    private suspend fun choose(stored: String) {
        viewModel.fcitx.runOnReady { setImOptions(InputMethodCatalog.SHUANGPIN, mapOf(EngineSettings.SHUANGPIN_PROFILE to stored)) }
    }

    private fun use(stored: String) {
        lifecycleScope.launch { apply(stored) }
    }

    // [change] on IO; null with what went wrong said, under [failed]
    private suspend fun changed(@StringRes failed: Int, change: () -> RustSchemes.Kept): RustSchemes.Kept? {
        val kept = withContext(Dispatchers.IO) { change() }
        val error = kept.error ?: return kept
        tell(failed, error)
        return null
    }

    // one in use changed under it is read anew
    private suspend fun readAnew(id: String) = if (rows.any { it.stored == id && it.inUse }) apply(id) else rebuild()

    @VisibleForTesting
    internal fun add() = choose(
        getString(R.string.scheme_add),
        listOf(
            Act(R.string.scheme_add_file) { importLauncher.launch("*/*") },
            Act(R.string.scheme_add_paste) { paste() },
            Act(R.string.scheme_add_ready) { readyMade() },
        ),
    )

    private fun readyMade() {
        val dir = dir
        lifecycleScope.launch {
            val ready = withContext(Dispatchers.IO) { RustSchemes.readyMade(dir) }
            val dialog = AlertDialog.Builder(requireContext()).setTitle(R.string.scheme_add_ready)
            if (ready.isEmpty()) return@launch ask(dialog.setMessage(R.string.scheme_ready_none).setPositiveButton(android.R.string.ok, null))
            ask(dialog.setItems(ready.map { it.said }.toTypedArray()) { _, i ->
                lifecycleScope.launch { changed(R.string.scheme_save_failed) { RustSchemes.addReady(dir, ready[i].stored) }?.let { added(it.id) } }
            })
        }
    }

    private fun box(ctx: Context, said: String, lines: Boolean) = EditText(ctx).apply {
        inputType = InputType.TYPE_CLASS_TEXT or if (lines) InputType.TYPE_TEXT_FLAG_MULTI_LINE or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS else 0
        if (lines) {
            typeface = Typeface.MONOSPACE
            gravity = Gravity.TOP
            minLines = PASTE_LINES
            maxLines = PASTE_LINES
        }
        setText(said)
    }

    private fun padded(view: View) = LinearLayout(view.context).apply {
        orientation = LinearLayout.VERTICAL
        setPadding(context.dp(24), context.dp(8), context.dp(24), 0)
        addView(view, LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT)
    }

    // [save] true closes it: a mistake is said over the box, which keeps what was typed
    private fun askTyped(title: String, @StringRes ok: Int, asked: Asked, save: suspend (String) -> Boolean) {
        ask(
            AlertDialog.Builder(requireContext()).setTitle(title).setView(padded(asked.typed))
                .setPositiveButton(ok, null)
                .setNegativeButton(android.R.string.cancel, null),
            asked,
        )
        val dialog = asking ?: return
        dialog.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener {
            lifecycleScope.launch { if (save(asked.typed.text.toString())) dialog.dismiss() }
        }
    }

    private fun paste(start: String = "") {
        val text = box(requireContext(), start, lines = true).apply { setHint(R.string.scheme_paste_hint) }
        askTyped(getString(R.string.scheme_add_paste), android.R.string.ok, Asked(What.PASTE, text)) { lookAt(it.toByteArray(), "") }
    }

    private suspend fun readFile(uri: Uri) {
        val ctx = requireContext()
        ctx.showingFileErrors("cannot read a scheme") {
            val (bytes, name) = withContext(Dispatchers.IO) {
                // a byte past the most, so the engine says it is too big
                val bytes = ctx.contentResolver.openInputStreamOrThrow(uri).use { it.readAtMost(MOST_BYTES + 1) }
                bytes to runCatching { ctx.contentResolver.queryFileName(uri) }.getOrNull().orEmpty()
            }
            lookAt(bytes, name)
        }
    }

    @VisibleForTesting
    internal fun look(bytes: ByteArray, file: String, called: String? = null) {
        lifecycleScope.launch { lookAt(bytes, file, called) }
    }

    // true where it is one, asked about in the place of what was
    private suspend fun lookAt(bytes: ByteArray, file: String, called: String? = null): Boolean {
        val dir = dir
        val look = withContext(Dispatchers.IO) { RustSchemes.look(dir, bytes, file) }
        val error = look.error
        if (error != null) tell(R.string.scheme_import_failed, error) else preview(look, bytes, file, called ?: look.name)
        return error == null
    }

    private fun preview(look: RustSchemes.Look, bytes: ByteArray, file: String, called: String) {
        val ctx = requireContext()
        val dir = dir
        val (same, twin) = look.sameAs to look.twin
        val sameName = same?.let { ShuangpinNames.of(ctx, it.stored) }.orEmpty()
        val twinName = twin?.let { ShuangpinNames.of(ctx, it.stored) }.orEmpty()
        val name = box(ctx, called, lines = false).apply { setHint(R.string.scheme_name) }
        val page = padded(name).apply {
            addMap(ctx, look.map)
            if (same != null) addView(note(ctx, getString(R.string.scheme_same_as, sameName)))
            if (twin != null) addView(note(ctx, getString(if (look.twinSameKeys) R.string.scheme_twin_same else R.string.scheme_twin_other, twinName)))
            look.notes.forEach { addView(note(ctx, it)) }
        }
        fun keep(over: String) {
            val typed = name.text.toString()
            lifecycleScope.launch {
                val kept = changed(R.string.scheme_import_failed) { RustSchemes.keep(dir, bytes, typed, over) } ?: return@launch
                if (over.isEmpty()) added(kept.id) else readAnew(kept.id)
            }
        }
        val dialog = AlertDialog.Builder(ctx).setTitle(R.string.scheme_import_title).setView(ScrollView(ctx).apply { addView(page) })
        when {
            twin != null -> dialog.setPositiveButton(R.string.scheme_replace) { _, _ -> keep(twin.stored) }
                .setNeutralButton(R.string.scheme_keep_both) { _, _ -> keep("") }
            same != null -> dialog.setPositiveButton(getString(R.string.scheme_use_own, sameName)) { _, _ -> use(same.stored) }
                .setNeutralButton(R.string.scheme_import_anyway) { _, _ -> keep("") }
            else -> dialog.setPositiveButton(R.string.scheme_import) { _, _ -> keep("") }
        }
        ask(dialog.setNegativeButton(android.R.string.cancel, null), Asked(What.IMPORT, name, file, bytes))
    }

    private fun added(id: String) {
        rebuild()
        val ctx = requireContext()
        ask(
            AlertDialog.Builder(ctx).setMessage(getString(R.string.scheme_use_now, ShuangpinNames.of(ctx, id).orEmpty()))
                .setPositiveButton(R.string.scheme_use) { _, _ -> use(id) }
                .setNegativeButton(R.string.scheme_later, null),
        )
    }

    private fun rename(id: String, name: String) {
        val dir = dir
        askTyped(getString(R.string.scheme_rename), android.R.string.ok, Asked(What.RENAME, box(requireContext(), name, lines = false), id)) { typed ->
            (changed(R.string.scheme_save_failed) { RustSchemes.rename(dir, id, typed) } != null).also { if (it) rebuild() }
        }
    }

    private fun edit(id: String) {
        val dir = dir
        lifecycleScope.launch {
            val now = withContext(Dispatchers.IO) { RustSchemes.text(dir, id) } ?: return@launch rebuild()
            edit(id, now)
        }
    }

    private fun edit(id: String, start: String) {
        val ctx = requireContext()
        val dir = dir
        askTyped(ShuangpinNames.of(ctx, id).orEmpty(), R.string.scheme_save, Asked(What.EDIT, box(ctx, start, lines = true), id)) { typed ->
            val kept = changed(R.string.scheme_save_failed) { RustSchemes.keep(dir, typed.toByteArray(), "", id) }
            if (kept != null) {
                readAnew(kept.id)
                if (kept.notes.isNotEmpty()) tell(R.string.scheme_saved, kept.notes.joinToString("\n"))
            }
            kept != null
        }
    }

    // as text: a chat takes it, and 粘贴文字 takes it back
    private fun share(row: RustSchemes.Row) {
        val dir = dir
        lifecycleScope.launch {
            val text = withContext(Dispatchers.IO) { RustSchemes.text(dir, row.stored) } ?: return@launch rebuild()
            val send = Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TITLE, row.name).putExtra(Intent.EXTRA_TEXT, text)
            startActivity(Intent.createChooser(send, row.name))
        }
    }

    private fun save(row: RustSchemes.Row) {
        beingSaved = row.stored
        val dir = dir
        lifecycleScope.launch { saveLauncher.launch(withContext(Dispatchers.IO) { RustSchemes.fileName(dir, row.stored) }) }
    }

    private fun saveTo(uri: Uri, id: String) {
        val ctx = requireContext()
        val dir = dir
        lifecycleScope.launch {
            ctx.showingFileErrors("cannot save scheme $id") {
                ctx.exportTo(uri) {
                    val text = RustSchemes.text(dir, id) ?: throw IOException(ctx.getString(R.string.scheme_export_gone))
                    it.write(text.toByteArray())
                }
            }
        }
    }

    private fun delete(row: RustSchemes.Row) {
        val dir = dir
        ask(
            AlertDialog.Builder(requireContext())
                .setMessage(getString(if (row.inUse) R.string.scheme_delete_in_use else R.string.scheme_delete_ask, row.name))
                .setPositiveButton(R.string.delete) { _, _ ->
                    lifecycleScope.launch {
                        // first: the rows add a ready-made one again while it is the setting's
                        if (row.inUse) choose(EngineSettings.XIAOHE)
                        changed(R.string.scheme_save_failed) { RustSchemes.delete(dir, row.stored) }
                        rebuild()
                    }
                }
                .setNegativeButton(android.R.string.cancel, null),
        )
    }

    companion object : SearchablePage {
        private const val BEING_SAVED = "being_saved"
        private const val OPENED = "opened"
        private const val ASKED = "asked"
        private const val WHAT = "what"
        private const val OF = "of"
        private const val BYTES = "bytes"
        private const val TYPED = "typed"
        private const val WAS = "was"
        private const val PASTE_LINES = 12
        private const val TOUCH_DP = 48

        // scheme_file::MOST_BYTES
        private const val MOST_BYTES = 64 shl 10

        private const val ADD = SearchHighlight.VIEW + "ShuangpinSchemes/add"

        override fun searchEntries(context: Context) = listOf(PageEntry(context.getString(R.string.scheme_add), ADD))
    }
}
