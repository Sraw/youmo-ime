/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2023 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings.theme

import android.content.Context
import android.net.Uri
import android.os.Bundle
import android.provider.DocumentsContract
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import android.widget.CheckBox
import android.widget.Toast
import androidx.activity.result.ActivityResultLauncher
import androidx.activity.result.contract.ActivityResultContracts
import androidx.annotation.Keep
import androidx.annotation.VisibleForTesting
import androidx.appcompat.app.AlertDialog
import androidx.fragment.app.Fragment
import androidx.lifecycle.lifecycleScope
import androidx.recyclerview.widget.RecyclerView
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.layout.ThemeLayoutsToList
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.data.theme.ThemeFilesManager
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.engine.rs.RustKeySettings
import org.fcitx.fcitx5.android.input.layout.CustomLayoutFiles
import org.fcitx.fcitx5.android.input.theme.ThemeFileName
import org.fcitx.fcitx5.android.ui.common.PageDialogs
import org.fcitx.fcitx5.android.ui.common.withLoadingDialog
import org.fcitx.fcitx5.android.ui.main.settings.openInputStreamOrThrow
import org.fcitx.fcitx5.android.ui.main.settings.openOutputStreamOrThrow
import org.fcitx.fcitx5.android.utils.applyNavBarInsetsBottomPadding
import org.fcitx.fcitx5.android.utils.importErrorDialog
import org.fcitx.fcitx5.android.utils.queryFileName
import org.fcitx.fcitx5.android.utils.toast
import timber.log.Timber

class ThemeListFragment : Fragment() {

    private lateinit var importLauncher: ActivityResultLauncher<String>

    private lateinit var exportLauncher: ActivityResultLauncher<String>

    private lateinit var themeListAdapter: ThemeListAdapter

    private val dialogs = PageDialogs(this)

    private fun AlertDialog.Builder.owned() = dialogs.own(show())

    private var followSystemDayNightTheme by ThemeManager.prefs.followSystemDayNightTheme

    // its name and whether a pack, which may share a name with an older theme: kept with the page, which may be recreated meanwhile
    private var beingExported: Pair<String, Boolean>? = null

    @Keep
    private val onThemeChangeListener = ThemeManager.OnThemeChangeListener {
        lifecycleScope.launch {
            updateSelectedThemes(it)
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        beingExported = savedInstanceState?.getString(BEING_EXPORTED)?.let { it to savedInstanceState.getBoolean(BEING_EXPORTED_PACK) }

        importLauncher =
            registerForActivityResult(ActivityResultContracts.GetContent()) { uri ->
                if (uri != null) importTheme(uri)
            }
        exportLauncher =
            registerForActivityResult(ActivityResultContracts.CreateDocument("application/octet-stream")) { uri ->
                val (name, pack) = beingExported ?: return@registerForActivityResult
                beingExported = null
                if (uri == null) return@registerForActivityResult
                val ctx = requireContext()
                val exported = ThemeManager.getAllThemes().firstOrNull { it.name == name && (it is Theme.Pack) == pack }
                if (exported == null) {
                    // the saver made it empty
                    lifecycleScope.launch(Dispatchers.IO) { runCatching { DocumentsContract.deleteDocument(ctx.contentResolver, uri) } }
                    ctx.toast(R.string.theme_export_gone)
                    return@registerForActivityResult
                }
                lifecycleScope.withLoadingDialog(requireContext()) {
                    try {
                        withContext(Dispatchers.IO) {
                            val outputStream = ctx.contentResolver.openOutputStreamOrThrow(uri)
                            ThemeFilesManager.exportTheme(exported, outputStream).getOrThrow()
                        }
                    } catch (e: Exception) {
                        ctx.toast(e)
                    }
                }
            }
    }

    /** [fromOutside]: opened from another app, which has said what it is (OpenedFile) and imports nothing unasked. */
    private fun importTheme(uri: Uri, fromOutside: Boolean = false) {
        val ctx = requireContext()
        val cr = ctx.contentResolver
        lifecycleScope.withLoadingDialog(ctx) {
            // .theme has no MIME type, so the picker shows every file: the name decides (none: refused); other IMEs' skins are converted
            val name = if (fromOutside) null else cr.queryFileName(uri)
            val skin = ThemeFileName.isSkinFile(name)
            if (!fromOutside && !skin && !ThemeFileName.isThemeFile(name)) {
                dialogs.own(ctx.importErrorDialog(R.string.exception_theme_filename, name ?: ctx.getString(R.string.theme_file_unnamed)))
                return@withLoadingDialog
            }
            try {
                // read here, where it is changed, not on the importing thread
                val themes = ThemeManager.getAllThemes()
                val opened = ThemeFilesManager.opening {
                    // not over the start's pack listing (ThemeLayoutsToList.atStart): it would see the pack replaced under it
                    ThemeLayoutsToList.awaitStart()
                    val inputStream = cr.openInputStreamOrThrow(uri)
                    if (skin) {
                        ThemeFilesManager.openSkin(inputStream, name!!, themes).getOrThrow()
                    } else {
                        ThemeFilesManager.openTheme(inputStream, themes, asks = fromOutside).getOrThrow()
                    }
                }
                when (opened) {
                    // a theme 4.0 pack: shown, taken only if the user does
                    is ThemeFilesManager.Opened.Pack -> confirmPack(opened)
                    is ThemeFilesManager.Opened.Unasked -> confirmJson(ctx, opened)
                    is ThemeFilesManager.Opened.Json -> listImported(ctx, opened.imported)
                }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                answered()
                dialogs.own(ctx.importErrorDialog(e))
            }
        }
    }

    // the file opened from another app, if that is what this was
    private fun answered() = (parentFragment as? ThemeFragment)?.openedAnswered()

    private fun confirmJson(ctx: Context, theme: ThemeFilesManager.Opened.Unasked) {
        var taken = false
        AlertDialog.Builder(ctx)
            .setTitle(ctx.getString(R.string.theme_pack_import_title, theme.name))
            .setMessage(ThemePackDialogs.confirmText(ctx, theme))
            .setPositiveButton(R.string.theme_pack_import) { _, _ ->
                taken = true
                lifecycleScope.withLoadingDialog(ctx) {
                    try {
                        listImported(ctx, withContext(Dispatchers.IO) { theme.commit().getOrThrow() })
                    } catch (e: CancellationException) {
                        throw e
                    } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
                        dialogs.own(ctx.importErrorDialog(e))
                    }
                }
            }
            .setNegativeButton(android.R.string.cancel, null)
            .setOnDismissListener {
                answered()
                if (!taken) lifecycleScope.launch(Dispatchers.IO) { theme.discard() }
            }
            .owned()
    }

    private fun listImported(ctx: Context, imported: ThemeFilesManager.Imported) {
        val (newCreated, theme, migrated) = imported
        // reimported under its name: new files under old names, the keyboard redrawn if in use
        ThemeManager.filesChanged(theme.name) { ThemeManager.refreshThemes() }
        if (newCreated) {
            themeListAdapter.prependTheme(theme)
        } else {
            themeListAdapter.replaceTheme(theme)
        }
        importedNotice(ctx, migrated, imported.renamedFrom, theme.name)?.let { (text, length) -> ctx.toast(text, length) }
    }

    override fun onViewCreated(view: View, savedInstanceState: Bundle?) {
        super.onViewCreated(view, savedInstanceState)
        (parentFragment as? ThemeFragment)?.takeOpened(layout = false)?.let { importTheme(it, fromOutside = true) }
    }

    override fun onDestroyView() {
        // not over the page that comes after, a second file opened meanwhile
        dialogs.dismiss()
        super.onDestroyView()
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        beingExported?.let { (name, pack) ->
            outState.putString(BEING_EXPORTED, name)
            outState.putBoolean(BEING_EXPORTED_PACK, pack)
        }
    }

    override fun onCreateView(
        inflater: LayoutInflater,
        container: ViewGroup?,
        savedInstanceState: Bundle?
    ): View {
        themeListAdapter = object : ThemeListAdapter() {
            override fun onAddNewTheme() = addTheme()
            override fun onSelectTheme(theme: Theme) = selectTheme(theme)
            override fun onExportTheme(theme: Theme) = exportTheme(theme)
            override fun onDeleteTheme(theme: Theme) = deleteTheme(theme)
            override fun onThemeInfo(theme: Theme) = themeInfo(theme)
        }
        ThemeManager.refreshThemes()
        themeListAdapter.setThemes(ThemeManager.getAllThemes())
        updateSelectedThemes()
        ThemeManager.addOnChangedListener(onThemeChangeListener)
        return ResponsiveThemeListView(requireContext()).apply {
            adapter = themeListAdapter
            applyNavBarInsetsBottomPadding()
        }
    }

    /** Given to [found] once laid out. */
    fun reveal(file: String, found: (View) -> Unit) {
        val list = view as? RecyclerView ?: return
        val at = themeListAdapter.entries.indexOfFirst { it is Theme.Builtin && it.file == file }.takeIf { it >= 0 } ?: return
        val position = at + ThemeListAdapter.OFFSET
        list.scrollToPosition(position)
        list.post {
            val holder = list.findViewHolderForAdapterPosition(position) as? ThemeListAdapter.ViewHolder ?: return@post
            found((holder.ui as? ThemeThumbnailUi)?.card ?: holder.itemView)
        }
    }

    private fun updateSelectedThemes(activeTheme: Theme? = null) {
        val active = activeTheme ?: ThemeManager.activeTheme
        var light: Theme? = null
        var dark: Theme? = null
        if (followSystemDayNightTheme) {
            light = ThemeManager.prefs.lightModeTheme.getValue()
            dark = ThemeManager.prefs.darkModeTheme.getValue()
        }
        themeListAdapter.setSelectedThemes(active, light, dark)
    }

    // the app makes no themes: 新增主题 imports a file, or opens the web theme maker
    private fun addTheme() {
        // themes not settled: an import would go nowhere the next start reads
        if (ThemeManager.refuseIfNotSettled()) return
        ThemeAddMenu.show(requireContext()) { importLauncher.launch("*/*") }
    }

    private fun selectTheme(theme: Theme) {
        // a two-version built-in: each slot its version, as a pack's
        val builtinPair = (theme as? Theme.Builtin)?.let { t ->
            val versions = ThemeManager.BuiltinThemes.filter { it.file == t.file }
            val light = versions.firstOrNull { !it.isDark }
            val dark = versions.firstOrNull { it.isDark }
            if (light != null && dark != null) light to dark else null
        }
        val (light, dark) = ThemeSlots.picked(theme, ThemeManager.packPair(theme) ?: builtinPair, followSystemDayNightTheme) ?: run {
            ThemeManager.setNormalModeTheme(theme)
            return
        }
        ThemeManager.prefs.lightModeTheme.setValue(light)
        ThemeManager.prefs.darkModeTheme.setValue(dark)
        // the normal slot too, so turning following off later shows this pick
        ThemeManager.prefs.normalModeTheme.setValue(theme)
        updateSelectedThemes()
    }

    private fun exportTheme(theme: Theme) {
        beingExported = theme.name to (theme is Theme.Pack)
        exportLauncher.launch(ThemeFileName.of(ThemePackDialogs.title(theme)))
    }

    // taken on 导入, else let go
    @VisibleForTesting
    internal fun confirmPack(pack: ThemeFilesManager.Opened.Pack) {
        val ctx = requireContext()
        val title = ctx.getString(R.string.theme_pack_import_title, pack.staged.name)
        // let go however the dialog closes but by 导入; one left by a destroyed fragment is cleared by a later open
        var taken = false
        // its user-pickable boards put in 外观 → 布局 too; a skin's unticked, so the app's own keys stay unless asked
        val withLayouts = pack.staged.layoutReport.listed.takeIf { it.isNotEmpty() }?.let {
            CheckBox(ctx).apply {
                setText(R.string.theme_pack_layouts_with)
                isChecked = !pack.fromSkin
            }
        }
        ThemePackDialogs.builder(ctx, title, ThemePackDialogs.confirmText(ctx, pack), pack.staged.preview, withLayouts)
            .setPositiveButton(R.string.theme_pack_import) { _, _ ->
                taken = true
                val listLayouts = withLayouts?.isChecked == true
                lifecycleScope.withLoadingDialog(ctx) {
                    try {
                        withContext(Dispatchers.IO) { pack.commit(withLayouts = listLayouts).getOrThrow() }
                        ThemeManager.packPlaced(pack.staged.name)
                        // its versions one card, a pack it replaced gone: the list rebuilt
                        themeListAdapter.resetThemes(ThemeManager.getAllThemes())
                        updateSelectedThemes()
                    } catch (e: Exception) {
                        dialogs.own(ctx.importErrorDialog(e))
                        return@withLoadingDialog
                    }
                    // the theme is in whatever becomes of its layouts: their failure is said as theirs, not the import's
                    if (withLayouts != null) {
                        try {
                            listLayouts(pack.staged.name, listLayouts, pack.staged.layoutReport.listed.size)
                        } catch (e: CancellationException) {
                            throw e
                        } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
                            Timber.w(e, "theme pack %s: layouts not listed", pack.staged.name)
                            context?.toast(R.string.theme_pack_layouts_not_listed, Toast.LENGTH_LONG)
                        }
                    }
                }
            }
            .setNegativeButton(android.R.string.cancel, null)
            .setOnDismissListener {
                answered()
                if (!taken) lifecycleScope.launch(Dispatchers.IO) { pack.discard() }
            }
            .owned()
    }

    // [listed]: put in 外观 → 布局 (none chosen), told where fewer than [expected]; unticked: recorded so a restore does not list them
    private suspend fun listLayouts(name: String, listed: Boolean, expected: Int) {
        val pack = ThemeManager.Packs.firstOrNull { it.file == name } ?: return
        if (!listed) {
            withContext(Dispatchers.IO) {
                runCatching { ThemeLayoutsToList.notListed(pack) }.onFailure { Timber.w(it, "theme pack %s: not recorded unlisted", name) }
            }
            return
        }
        val made = withContext(Dispatchers.IO) {
            runCatching { ThemeLayoutsToList.imported(pack) }.onFailure { Timber.w(it, "theme pack %s: layouts not listed", name) }.getOrNull()
        }
        // on the main thread, where the settings pages change them too
        made?.forEach { ThemeLayoutsToList.copySettings(it.done.renames) }
        // a pack's boards are on for no input method till 用在…, even under an id a backup left on without its file
        val prefs = AppPrefs.getInstance().keyboard
        made?.filter { it.put == CustomLayoutFiles.Put.NEW }?.fold(prefs.offeredLayouts()) { o, l -> o.withoutAnywhere(l.done.id) }?.let(prefs::setOfferedLayouts)
        context?.let { ctx ->
            layoutsNotListedNotice(ctx, made, expected)?.let { ctx.toast(if (RustKeySettings.loaded) it else ctx.getString(R.string.engine_unavailable_here), Toast.LENGTH_LONG) }
        }
    }

    private fun themeInfo(theme: Theme) {
        val ctx = requireContext()
        ThemePackDialogs.builder(ctx, ThemePackDialogs.title(theme), ThemePackDialogs.infoText(ctx, theme), ThemePackDialogs.preview(theme))
            .setPositiveButton(android.R.string.ok, null)
            .owned()
    }

    private fun deleteTheme(theme: Theme) {
        if (ThemeManager.refuseIfNotSettled()) return
        AlertDialog.Builder(requireContext())
            .setTitle(R.string.delete_theme)
            .setMessage(R.string.delete_theme_msg)
            .setPositiveButton(android.R.string.ok) { _, _ ->
                if (ThemeManager.deleteTheme(theme)) themeListAdapter.removeTheme(theme)
            }
            .setNegativeButton(android.R.string.cancel, null)
            .owned()
    }

    override fun onDestroy() {
        ThemeManager.removeOnChangedListener(onThemeChangeListener)
        super.onDestroy()
    }

    companion object {
        private const val BEING_EXPORTED = "being_exported"
        private const val BEING_EXPORTED_PACK = "being_exported_pack"

        /**
         * One toast (a newer one replaces a shown one): [migrated] (older format remade) and [renamedFrom] (clashed with
         * a built-in since 0.6.0, now [name]). Null, nothing to say.
         */
        @VisibleForTesting
        internal fun importedNotice(ctx: Context, migrated: Boolean, renamedFrom: String?, name: String): Pair<String, Int>? {
            val lines = listOfNotNull(
                ctx.getString(R.string.theme_migrated).takeIf { migrated },
                renamedFrom?.let { ctx.getString(R.string.theme_imported_renamed, it, name) },
            )
            if (lines.isEmpty()) return null
            return lines.joinToString("\n") to if (renamedFrom != null) Toast.LENGTH_LONG else Toast.LENGTH_SHORT
        }

        /** Says not all boards went into 外观 → 布局 when [made] (null: listing failed) is below [expected]; null if all did. */
        @VisibleForTesting
        internal fun layoutsNotListedNotice(ctx: Context, made: List<ThemeLayoutsToList.Listed>?, expected: Int): String? =
            ctx.getString(R.string.theme_pack_layouts_not_listed).takeIf { made == null || made.size < expected }
    }
}
