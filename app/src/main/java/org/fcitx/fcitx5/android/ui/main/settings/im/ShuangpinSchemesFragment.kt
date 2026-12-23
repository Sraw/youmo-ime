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
import androidx.fragment.app.activityViewModels
import androidx.lifecycle.lifecycleScope
import com.google.android.material.button.MaterialButton
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.core.ShuangpinNames
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.rs.RustSchemes
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.ui.main.MainViewModel
import org.fcitx.fcitx5.android.ui.main.settings.KeyCapsPageFragment
import org.fcitx.fcitx5.android.ui.main.settings.SettingsRoute
import org.fcitx.fcitx5.android.ui.main.settings.openInputStreamOrThrow
import org.fcitx.fcitx5.android.ui.main.settings.openOutputStreamOrThrow
import org.fcitx.fcitx5.android.ui.main.settings.readAtMost
import org.fcitx.fcitx5.android.ui.main.settings.search.PageEntry
import org.fcitx.fcitx5.android.ui.main.settings.search.SearchAnchors
import org.fcitx.fcitx5.android.ui.main.settings.search.SearchHighlight
import org.fcitx.fcitx5.android.ui.main.settings.search.SearchablePage
import org.fcitx.fcitx5.android.ui.main.settings.showingFileErrors
import org.fcitx.fcitx5.android.utils.lazyRoute
import org.fcitx.fcitx5.android.utils.queryFileName
import org.fcitx.fcitx5.android.utils.styledColor
import org.fcitx.fcitx5.android.utils.toast
import splitties.dimensions.dp

/** 我的双拼方案: every scheme with its keys; the user's own are added, renamed, edited, shared and deleted here. */
class ShuangpinSchemesFragment : KeyCapsPageFragment(), SearchAnchors {

    private val viewModel: MainViewModel by activityViewModels()
    private val route by lazyRoute<SettingsRoute.ShuangpinSchemes>()

    private lateinit var importLauncher: ActivityResultLauncher<String>
    private lateinit var saveLauncher: ActivityResultLauncher<String>

    // kept with the page, which may be recreated meanwhile
    private var beingSaved: String? = null
    private var opened = false
    private var listing: Job? = null

    @get:VisibleForTesting
    internal var asking: AlertDialog? = null
        private set

    @get:VisibleForTesting
    internal var rows: List<RustSchemes.Row> = emptyList()
        private set

    private val dir get() = ShuangpinNames.dir(requireContext())

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        beingSaved = savedInstanceState?.getString(BEING_SAVED)
        opened = savedInstanceState?.getBoolean(OPENED) == true
        // .youmosp has no MIME type, so the picker shows every file: the content decides
        importLauncher = registerForActivityResult(ActivityResultContracts.GetContent()) { it?.let(::readFile) }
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
    }

    override fun onViewCreated(view: View, savedInstanceState: Bundle?) {
        super.onViewCreated(view, savedInstanceState)
        val uri = route.uri.takeUnless { opened } ?: return
        opened = true
        readFile(Uri.parse(uri))
    }

    override fun onDestroyView() {
        asking?.dismiss()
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
                add(Act(R.string.scheme_rename) { rename(row) })
                add(Act(R.string.scheme_edit) { edit(row) })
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

    private fun ask(dialog: AlertDialog.Builder) {
        asking?.dismiss()
        asking = dialog.show()
    }

    /** The setting written, again where it is as it was: the engine and the keyboards read its file anew. */
    private suspend fun apply(stored: String) {
        viewModel.fcitx.runOnReady { setImOptions(InputMethodCatalog.SHUANGPIN, mapOf(EngineSettings.SHUANGPIN_PROFILE to stored)) }
        if (view != null) rebuild()
    }

    private fun use(stored: String) {
        lifecycleScope.launch { apply(stored) }
    }

    // [change] on IO; what went wrong said, else [then] with the scheme's id
    private fun changing(change: () -> RustSchemes.Kept, then: suspend (String) -> Unit) {
        lifecycleScope.launch {
            val kept = withContext(Dispatchers.IO) { change() }
            val error = kept.error
            if (error != null) refused(error) else then(kept.id)
        }
    }

    private fun refused(why: String) =
        ask(AlertDialog.Builder(requireContext()).setTitle(R.string.scheme_import_failed).setMessage(why).setPositiveButton(android.R.string.ok, null))

    // one in use changed under it is read anew
    private suspend fun changed(id: String) = if (rows.any { it.stored == id && it.inUse }) apply(id) else rebuild()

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
                changing({ RustSchemes.addReady(dir, ready[i].stored) }) { added(it) }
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

    private fun paste() {
        val ctx = requireContext()
        val text = box(ctx, "", lines = true).apply { setHint(R.string.scheme_paste_hint) }
        ask(
            AlertDialog.Builder(ctx).setTitle(R.string.scheme_add_paste).setView(padded(text))
                .setPositiveButton(android.R.string.ok) { _, _ -> look(text.text.toString().toByteArray(), "") }
                .setNegativeButton(android.R.string.cancel, null),
        )
    }

    private fun readFile(uri: Uri) {
        val ctx = requireContext()
        lifecycleScope.launch {
            ctx.showingFileErrors("cannot read a scheme") {
                val (bytes, name) = withContext(Dispatchers.IO) {
                    // a byte past the most, so the engine says it is too big
                    val bytes = ctx.contentResolver.openInputStreamOrThrow(uri).use { it.readAtMost(MOST_BYTES + 1) }
                    bytes to runCatching { ctx.contentResolver.queryFileName(uri) }.getOrNull().orEmpty()
                }
                look(bytes, name)
            }
        }
    }

    @VisibleForTesting
    internal fun look(bytes: ByteArray, file: String) {
        val dir = dir
        lifecycleScope.launch {
            val look = withContext(Dispatchers.IO) { RustSchemes.look(dir, bytes, file) }
            val error = look.error
            if (error != null) refused(error) else preview(look, bytes)
        }
    }

    private fun preview(look: RustSchemes.Look, bytes: ByteArray) {
        val ctx = requireContext()
        val dir = dir
        val name = box(ctx, look.name, lines = false).apply { setHint(R.string.scheme_name) }
        val page = padded(name).apply {
            addMap(ctx, look.map)
            (listOfNotNull(look.sameAs?.said, look.twin?.said) + look.notes).forEach { addView(note(ctx, it)) }
        }
        fun keep(over: String) {
            val called = name.text.toString()
            changing({ RustSchemes.keep(dir, bytes, called, over) }) { if (over.isEmpty()) added(it) else changed(it) }
        }
        val dialog = AlertDialog.Builder(ctx).setTitle(R.string.scheme_import_title).setView(ScrollView(ctx).apply { addView(page) })
        val (same, twin) = look.sameAs to look.twin
        when {
            twin != null -> dialog.setPositiveButton(R.string.scheme_replace) { _, _ -> keep(twin.stored) }
                .setNeutralButton(R.string.scheme_keep_both) { _, _ -> keep("") }
            same != null -> dialog.setPositiveButton(getString(R.string.scheme_use_own, ShuangpinNames.of(ctx, same.stored))) { _, _ -> use(same.stored) }
                .setNeutralButton(R.string.scheme_import_anyway) { _, _ -> keep("") }
            else -> dialog.setPositiveButton(R.string.scheme_import) { _, _ -> keep("") }
        }
        ask(dialog.setNegativeButton(android.R.string.cancel, null))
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

    private fun rename(row: RustSchemes.Row) {
        val ctx = requireContext()
        val dir = dir
        val name = box(ctx, row.name, lines = false)
        ask(
            AlertDialog.Builder(ctx).setTitle(R.string.scheme_rename).setView(padded(name))
                .setPositiveButton(android.R.string.ok) { _, _ ->
                    val called = name.text.toString()
                    changing({ RustSchemes.rename(dir, row.stored, called) }) { rebuild() }
                }
                .setNegativeButton(android.R.string.cancel, null),
        )
    }

    // a mistake is said over the box, which keeps what was typed
    private fun edit(row: RustSchemes.Row) {
        val ctx = requireContext()
        val dir = dir
        lifecycleScope.launch {
            val now = withContext(Dispatchers.IO) { RustSchemes.text(dir, row.stored) } ?: return@launch rebuild()
            val text = box(ctx, now, lines = true)
            ask(
                AlertDialog.Builder(ctx).setTitle(row.name).setView(padded(text))
                    .setPositiveButton(R.string.scheme_save, null)
                    .setNegativeButton(android.R.string.cancel, null),
            )
            val dialog = asking ?: return@launch
            dialog.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener {
                val typed = text.text.toString().toByteArray()
                lifecycleScope.launch {
                    val kept = withContext(Dispatchers.IO) { RustSchemes.keep(dir, typed, "", row.stored) }
                    val error = kept.error
                    if (error != null) return@launch ctx.toast(error)
                    dialog.dismiss()
                    changed(kept.id)
                }
            }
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
                withContext(Dispatchers.IO) {
                    val text = RustSchemes.text(dir, id) ?: return@withContext
                    ctx.contentResolver.openOutputStreamOrThrow(uri).use { it.write(text.toByteArray()) }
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
                    changing({ RustSchemes.delete(dir, row.stored) }) { if (row.inUse) apply(EngineSettings.XIAOHE) else rebuild() }
                }
                .setNegativeButton(android.R.string.cancel, null),
        )
    }

    companion object : SearchablePage {
        private const val BEING_SAVED = "being_saved"
        private const val OPENED = "opened"
        private const val PASTE_LINES = 12
        private const val TOUCH_DP = 48

        // scheme_file::MOST_BYTES
        private const val MOST_BYTES = 64 shl 10

        private const val ADD = SearchHighlight.VIEW + "ShuangpinSchemes/add"

        override fun searchEntries(context: Context) = listOf(PageEntry(context.getString(R.string.scheme_add), ADD))
    }
}
