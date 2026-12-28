/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2023 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.clipboard

import android.content.Intent
import android.view.View
import android.widget.ListPopupWindow
import androidx.annotation.Keep
import androidx.annotation.VisibleForTesting
import androidx.core.text.bold
import androidx.core.text.buildSpannedString
import androidx.core.text.color
import androidx.core.view.isVisible
import androidx.lifecycle.lifecycleScope
import androidx.paging.CombinedLoadStates
import androidx.paging.LoadState
import androidx.paging.Pager
import androidx.paging.PagingConfig
import androidx.recyclerview.widget.ItemTouchHelper
import androidx.recyclerview.widget.RecyclerView
import androidx.recyclerview.widget.StaggeredGridLayoutManager
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.async
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.core.KeyState
import org.fcitx.fcitx5.android.data.clipboard.ClipShelf
import org.fcitx.fcitx5.android.data.clipboard.ClipboardManager
import org.fcitx.fcitx5.android.data.clipboard.DeletedFolder
import org.fcitx.fcitx5.android.data.clipboard.FolderNamed
import org.fcitx.fcitx5.android.data.clipboard.db.ClipboardEntry
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.prefs.ManagedPreference
import org.fcitx.fcitx5.android.engine.rs.RustClipFolders
import org.fcitx.fcitx5.android.engine.rs.RustClipboardPages
import org.fcitx.fcitx5.android.engine.rs.RustClipboardSearch
import org.fcitx.fcitx5.android.input.FcitxInputMethodService
import org.fcitx.fcitx5.android.input.IconMenu
import org.fcitx.fcitx5.android.input.OpenMenu
import org.fcitx.fcitx5.android.input.broadcast.InputBroadcastReceiver
import org.fcitx.fcitx5.android.input.dependency.fcitx
import org.fcitx.fcitx5.android.input.dependency.imeScope
import org.fcitx.fcitx5.android.input.dependency.inputMethodService
import org.fcitx.fcitx5.android.input.dependency.theme
import org.fcitx.fcitx5.android.input.keyboard.CommonKeyActionListener
import org.fcitx.fcitx5.android.input.keyboard.KeyAction
import org.fcitx.fcitx5.android.input.keyboard.KeyActionListener
import org.fcitx.fcitx5.android.input.keyboard.KeyboardWindow
import org.fcitx.fcitx5.android.input.keyboard.canvas.ScenePanels
import org.fcitx.fcitx5.android.engine.rs.RustSearchQuery
import org.fcitx.fcitx5.android.input.picker.EmojiSearchQuery
import org.fcitx.fcitx5.android.input.picker.EmojiSearchUi
import org.fcitx.fcitx5.android.input.popup.PopupComponent
import org.fcitx.fcitx5.android.input.shortcut.KeyShortcut
import org.fcitx.fcitx5.android.input.wm.InputWindow
import org.fcitx.fcitx5.android.input.wm.InputWindowManager
import org.fcitx.fcitx5.android.utils.AppUtil
import org.fcitx.fcitx5.android.utils.KeyboardPages
import org.fcitx.fcitx5.android.utils.styledColorOrDefault
import org.mechdancer.dependency.manager.must
import timber.log.Timber
import java.lang.ref.WeakReference

/**
 * [backFrom]: the page 切词 was opened from, shown again on the way back, with the filter then [chosen].
 */
class ClipboardWindow(private val backFrom: ClipboardPage? = null, private var chosen: ClipFilter = ClipFilter()) :
    InputWindow.ExtendedInputWindow<ClipboardWindow>(), InputBroadcastReceiver {

    private val service: FcitxInputMethodService by manager.inputMethodService()
    private val windowManager: InputWindowManager by manager.must()
    private val theme by manager.theme()
    private val imeScope by manager.imeScope()
    private val fcitx by manager.fcitx()
    private val commonKeyActionListener: CommonKeyActionListener by manager.must()
    private val popup: PopupComponent by manager.must()

    private val prefs = AppPrefs.getInstance().clipboard
    private val internal = AppPrefs.getInstance().internal

    private val clipboardEnabledPref = prefs.clipboardListening
    private val clipboardReturnAfterPaste by prefs.clipboardReturnAfterPaste
    private val clipboardMaskSensitive by prefs.clipboardMaskSensitive
    private val clipboardMoveUsedFirst by prefs.clipboardMoveUsedFirst

    @Keep
    private val clipboardEnabledListener = ManagedPreference.OnChangeListener<Boolean> { _, _ -> showPage() }

    // the empty pages' hints name a limit of 0
    private val clipboardLimitListener = ManagedPreference.OnChangeListener<Int> { _, _ -> showPage() }

    private var page = ClipboardPage.Recent

    private val empty = mutableMapOf(ClipboardPage.Recent to false, ClipboardPage.Favorites to false)

    private inner class PageList(val page: ClipboardPage) {
        val pager = Pager(PagingConfig(pageSize = 16)) {
            val only = only
            when {
                only != null -> ClipboardManager.entriesOf(only)
                page == ClipboardPage.Recent -> ClipboardManager.recentEntries()
                else -> ClipboardManager.favoriteEntries()
            }
        }

        /** The entries the filter shows; null for all. */
        private var only: List<Int>? = null

        fun filter(ids: List<Int>?, chosenNow: Boolean) {
            if (ids == only) return
            only = ids
            // one kind to another begins at its top, one entry more or less stays where it was
            if (chosenNow) collect() else adapter.refresh()
        }

        fun collect() {
            submitJob?.cancel()
            submitJob = imeScope.launch { pager.flow.collect { adapter.submitData(it) } }
        }

        val adapter = adapter(page)

        val loadStateListener: (CombinedLoadStates) -> Unit = {
            // not while a load is under way: its append is not at the end only because no page is in yet, which taken for
            // a list turned the empty history's hint into the clear button over no rows till Room's query came back
            if (it.refresh !is LoadState.Loading) {
                // none left of a kind is no empty page: the filter falls back to all
                empty[page] = only == null && it.append.endOfPaginationReached && adapter.itemCount < 1
                if (page == this@ClipboardWindow.page) showPage()
            }
        }

        var submitJob: Job? = null
    }

    private val lists by lazy { ClipboardPage.entries.associateWith { PageList(it) } }

    private fun adapter(page: ClipboardPage): ClipboardAdapter {
        val look = ScenePanels.clipboard(context, theme)
        return object : ClipboardAdapter(
            theme,
            look,
            ScenePanels.clipboardRadius(context, look),
            clipboardMaskSensitive,
            page,
        ) {
            override fun isFirst(entry: ClipboardEntry, position: Int) =
                if (chosen == ClipFilter()) position == 0 else kinds.firstOrNull()?.first == entry.id

            override fun onFavorite(id: Int) {
                filed("") { ClipboardManager.favorite(id) }
            }

            override fun onFavoriteTo(view: View, id: Int) {
                offerFolders(view, menu, id, null) { folder -> filed(folder) { ClipboardManager.favoriteTo(id, folder) } }
            }

            override fun onMoveTo(view: View, id: Int) {
                val now = shelf.of[id].orEmpty()
                // where it is already: nothing to do or say
                offerFolders(view, menu, id, now) { folder -> if (folder != now) filed(folder) { ClipboardManager.setFolder(id, folder) } }
            }

            override fun onUnfavorite(id: Int) {
                ifKept(id) {
                    val unfavored = ClipboardManager.unfavorite(id)
                        ?: return@ifKept service.say(R.string.clipboard_not_written)
                    searchAgain()
                    val (_, undo) = unfavorites.deleted(listOf(unfavored))
                    val said = when (RustClipboardPages.unfavorited(unfavored.dropped, moved = unfavored.timestamp != null)) {
                        Unfavorited.Dropped -> R.string.clipboard_unfavorited_dropped
                        Unfavorited.Moved -> R.string.clipboard_unfavorited_moved
                        Unfavorited.Merged -> R.string.clipboard_unfavorited
                    }
                    service.say(context.getString(said), undo)
                }
            }

            override fun onMoveFirst(id: Int) {
                ifKept(id) {
                    ClipboardManager.moveFavoriteFirst(id)
                    searchAgain()
                }
            }

            override fun onEdit(id: Int) {
                ifKept(id) { AppUtil.launchClipboardEdit(context, id) }
            }

            override fun onSaveQuickPhrase(entry: ClipboardEntry) {
                AppUtil.launchQuickPhraseEditor(context, content = entry.text)
            }

            override fun onSplit(entry: ClipboardEntry) {
                windowManager.attachWindow(ClipboardChunksWindow(entry.text, entry.id, this@ClipboardWindow.page, entry.sensitive, chosen))
            }

            override fun onShare(entry: ClipboardEntry) {
                ClipboardManager.sharedSensitive = entry.text.takeIf { entry.sensitive }
                val target = Intent(Intent.ACTION_SEND).apply {
                    type = "text/plain"
                    putExtra(Intent.EXTRA_TEXT, entry.text)
                }
                val chooser = Intent.createChooser(target, null).apply {
                    addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                }
                KeyboardPages.open(own = false) { service.startActivity(chooser) }
            }

            override fun onDelete(id: Int) {
                ifKept(id) {
                    if (!ClipboardManager.delete(id)) return@ifKept service.say(R.string.clipboard_not_written)
                    searchAgain()
                    sayDeleted(id)
                }
            }

            override fun onPaste(entry: ClipboardEntry) = paste(entry)
        }
    }

    private fun filed(folder: String, act: suspend () -> ClipboardManager.Favorited?) {
        service.lifecycleScope.launch {
            val came = act() ?: return@launch service.say(R.string.clipboard_not_written)
            searchAgain()
            service.say(context.saidOf(came, folder))
        }
    }

    /** The second menu, in the first one's place: 收藏's folders for the entry [id], the one it is in [now] ticked if it is a favourite. */
    private fun offerFolders(anchor: View, menu: OpenMenu, id: Int, now: String?, into: (String) -> Unit) {
        val targets = RustClipFolders.targets(shelf.folders, now)
        val rows = targets.map { target ->
            val label = when (target.what) {
                RustClipFolders.Line.Out -> context.getString(R.string.clip_folder_none)
                RustClipFolders.Line.Folder -> target.folder
                RustClipFolders.Line.New -> context.getString(R.string.clip_folder_new)
            }
            IconMenu.Row(label, checked = target.on.takeIf { now != null && target.what != RustClipFolders.Line.New })
        }
        menu.show(IconMenu(anchor, rows) { picked ->
            val target = targets[picked]
            if (target.what != RustClipFolders.Line.New) return@IconMenu into(target.folder)
            ifKept(id) { if (now == null) AppUtil.launchClipFolder(context, keep = id) else AppUtil.launchClipFolder(context, move = id) }
        })
    }

    // a result outlives its entry when the limit cleans up during the search
    private fun ifKept(id: Int, act: suspend () -> Unit) {
        service.lifecycleScope.launch {
            if (!ClipboardManager.isGone(id)) return@launch act()
            searchAgain()
            service.say(R.string.clipboard_entry_gone)
        }
    }

    private fun paste(entry: ClipboardEntry) {
        if (!service.pasteText(entry.text, entry.sensitive)) return
        // moved first when the panel closes: moved now, another entry would be under the finger
        if (clipboardMoveUsedFirst) pasted += entry.id
        if (returnsAfterPaste(clipboardReturnAfterPaste || service.overVoiceBoard)) windowManager.attachWindow(KeyboardWindow)
    }

    private fun showLock() {
        val enter = RustClipboardPages.showsEnter(locked, clipboardReturnAfterPaste)
        // locked or not, so the lock moves nothing
        ui.showLock(clipboardReturnAfterPaste, locked, enter, RustClipboardPages.showsEnter(true, clipboardReturnAfterPaste))
    }

    private val query = RustSearchQuery()

    private var searching = false

    // what a search looks through, read when it opens: the matcher and the entries
    private var searched: Deferred<Searched>? = null

    private class Searched(val matcher: RustClipboardSearch, val entries: List<ClipboardEntry>, val favorites: List<ClipboardEntry>) {
        // as ClipboardManager.favorite tells one kept already
        private val starred = favorites.associateBy { it.text to it.sensitive }

        fun hit(entry: ClipboardEntry, match: IntRange) =
            ClipboardSearchUi.Hit(entry, match, starred[entry.text to entry.sensitive], entry.id == favorites.firstOrNull()?.id)
    }

    private var searchJob: Job? = null

    private val searchKeyActionListener = KeyActionListener { it, source ->
        val outcome = when {
            it is KeyAction.HostKeyAction -> query.type(it.act)
            it is KeyAction.SymAction && it.sym == EmojiSearchUi.BACKSPACE -> query.backspace(it.states.has(KeyState.Repeat))
            it is KeyAction.ShortcutAction -> queryCommand(it.shortcut)
            // the search keys' 返回
            it is KeyAction.EmojiSearchAction -> search(it.on).let { EmojiSearchQuery.Outcome.SWALLOWED }
            else -> EmojiSearchQuery.Outcome.PASSED
        }
        when (outcome) {
            EmojiSearchQuery.Outcome.CHANGED -> searchFor(query.text)
            // ⌫ with no letters left deletes in the field, as in the emoji's search
            EmojiSearchQuery.Outcome.PASSED -> commonKeyActionListener.listener.onKeyAction(it, source)
            EmojiSearchQuery.Outcome.SWALLOWED -> Unit
        }
    }

    // what takes away or puts back does it to the query, not the field
    private fun queryCommand(shortcut: KeyShortcut): EmojiSearchQuery.Outcome =
        (shortcut as? KeyShortcut.Command)?.command?.let(query::command) ?: EmojiSearchQuery.Outcome.PASSED

    private fun search(on: Boolean) {
        if (!on && !searching) return
        searching = on
        query.clear()
        searchJob?.cancel()
        searched?.cancel()
        searched = null
        // made the first time it opens, not with the panel
        val search = if (on) ui.openSearch(::setUpSearch) else ui.search ?: return
        closeMenus()
        if (on) {
            searched = readToSearch()
            search.show("", emptyList())
        }
        search.isVisible = on
        showPage()
    }

    private fun readToSearch(): Deferred<Searched> {
        val from = page
        val listening = clipboardEnabledPref.getValue()
        return service.lifecycleScope.async {
            // awaited in a launch of no handler: a failure thrown on would take the IME down
            try {
                readSearched(from, listening)
            } catch (e: CancellationException) {
                throw e
            } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
                Timber.w(e, "The clipboard's entries unread for its search")
                Searched(RustClipboardSearch(emptyMap()), emptyList(), emptyList())
            }
        }
    }

    /** After one of a result's actions or its undo: the same letters over the entries as they are now. */
    private fun searchAgain() {
        if (!searching) return
        searched?.cancel()
        searched = readToSearch()
        searchFor(query.text)
    }

    private fun closeMenus() = menus.count { it.close() } > 0

    override fun dismissMenu(): Boolean = closeMenus()

    override fun menuTakes(downTime: Long): Boolean = menus.count { it.takes(downTime) } > 0

    @VisibleForTesting
    internal val shownMenu: ListPopupWindow? get() = menus.firstNotNullOfOrNull { it.shown }

    private suspend fun readSearched(from: ClipboardPage, listening: Boolean): Searched {
        // no readings (the engine failed): Latin letters still match
        val matcher = try {
            matcherOf(fcitx.runOnReady { charSyllables() })
        } catch (e: CancellationException) {
            throw e
        } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
            Timber.w(e, "No character readings for the clipboard's search")
            RustClipboardSearch(emptyMap())
        }
        val favorites = ClipboardManager.entries(favorite = true)
        val recent = if (listening) ClipboardManager.entries(favorite = false) else emptyList()
        val entries = RustClipboardPages.searched(from, listening, recent, favorites, masked = { it.sensitive && clipboardMaskSensitive }) { it.text }
        // a favourite is a copy: found first on 最近, it is starred all the same
        return Searched(matcher, entries, favorites)
    }

    private fun setUpSearch(search: ClipboardSearchUi) {
        search.keyboard.popupActionListener = popup.listener
        search.keyboard.keyActionListener = searchKeyActionListener
        search.onPick = ::paste
        // its own page's card's, wherever the search was opened
        search.onMade = { view, hit ->
            val from = if (hit.entry.favorite) ClipboardPage.Favorites else ClipboardPage.Recent
            lists.getValue(from).adapter.offerMenu(view, hit.entry, hit.first, hit.favorite)
        }
    }

    private fun searchFor(typed: String) {
        searchJob?.cancel()
        closeMenus()
        val search = ui.search ?: return
        val source = searched ?: return
        if (RustClipboardSearch.letters(typed).isEmpty()) return search.show(typed, emptyList())
        searchJob = service.lifecycleScope.launch {
            val found = source.await()
            val hits = withContext(Dispatchers.Default) {
                // stopped at the next entry once a newer key cancels it: a long history is not searched for nothing
                found.matcher.search(found.entries, typed, beforeEach = { ensureActive() }) { it.text }.map { (entry, match) -> found.hit(entry, match) }
            }
            // one opened meanwhile hangs on a result about to go
            closeMenus()
            search.show(typed, hits)
        }
    }

    private val ui by lazy {
        ClipboardUi(context, theme, filterActs).apply {
            for ((list, view) in listOf(ClipboardPage.Recent to recentList, ClipboardPage.Favorites to favoritesList)) {
                view.layoutManager = StaggeredGridLayoutManager(2, StaggeredGridLayoutManager.VERTICAL)
                view.adapter = lists.getValue(list).adapter
            }
            // a favourite goes by 取消收藏 only: a scroll gone sideways would lose it
            ItemTouchHelper(object : ItemTouchHelper.Callback() {
                override fun getMovementFlags(
                    recyclerView: RecyclerView,
                    viewHolder: RecyclerView.ViewHolder
                ): Int {
                    return makeMovementFlags(0, ItemTouchHelper.LEFT or ItemTouchHelper.RIGHT)
                }

                override fun onMove(
                    recyclerView: RecyclerView,
                    viewHolder: RecyclerView.ViewHolder,
                    target: RecyclerView.ViewHolder
                ): Boolean {
                    return false
                }

                override fun onSwiped(viewHolder: RecyclerView.ViewHolder, direction: Int) {
                    // NO_POSITION while a page update is pending: getItem(-1) would throw
                    val position = viewHolder.bindingAdapterPosition.takeIf { it != RecyclerView.NO_POSITION } ?: return
                    val entry = lists.getValue(ClipboardPage.Recent).adapter.getEntryAt(position) ?: return
                    service.lifecycleScope.launch {
                        if (ClipboardManager.delete(entry.id)) return@launch sayDeleted(entry.id)
                        // swiped away, though it stays
                        lists.getValue(ClipboardPage.Recent).adapter.run { notifyItemRangeChanged(0, itemCount) }
                        service.say(R.string.clipboard_not_written)
                    }
                }
            }).attachToRecyclerView(recentList)
            enableUi.enableButton.setOnClickListener {
                clipboardEnabledPref.setValue(true)
            }
            deleteAllButton.setOnClickListener { promptDeleteAll() }
            recentTab.setOnClickListener { selectPage(ClipboardPage.Recent) }
            favoritesTab.setOnClickListener { selectPage(ClipboardPage.Favorites) }
            searchButton.setOnClickListener { search(!searching) }
            lockButton.setOnClickListener {
                locked = !locked
                showLock()
            }
            // long-press Return's 换行: a chat's line break, never its send; Return's own in a field of one line
            enterButton.setOnClickListener {
                commonKeyActionListener.listener.onKeyAction(KeyAction.NewlineAction, KeyActionListener.Source.Keyboard)
            }
        }
    }

    override fun onCreateView(): View = ui.root

    private val promptMenu = OpenMenu()

    private val menus get() = lists.values.map { it.adapter.menu } + promptMenu

    private fun promptDeleteAll() {
        val question = buildSpannedString {
            bold {
                color(context.styledColorOrDefault(android.R.attr.colorAccent, theme.genericActiveForegroundColor)) {
                    append(context.getString(if (chosen == ClipFilter()) R.string.delete_all_recent else R.string.delete_all_recent_filtered))
                }
            }
        }
        val rows = listOf(
            IconMenu.Row(question, enabled = false),
            IconMenu.Row(context.getString(android.R.string.cancel)),
            IconMenu.Row(context.getString(android.R.string.ok)),
        )
        promptMenu.show(IconMenu(ui.deleteAllButton, rows) { picked ->
            if (picked == rows.lastIndex) service.lifecycleScope.launch {
                val ids = ClipboardManager.deleteAllRecent() ?: return@launch service.say(R.string.clipboard_not_written)
                sayDeleted(*ids)
            }
        })
    }

    // one per page: an undo on one never brings back what the other took
    private val deleted = DeletedEntries<Int>(
        undoDelete = { ids -> undoing { ClipboardManager.undoDelete(*ids.toIntArray()) } },
        purge = { ids -> service.lifecycleScope.launch { ClipboardManager.purgeMarked(*ids.toIntArray()) } },
    )

    private val unfavorites = DeletedEntries<ClipboardManager.Unfavored>(
        undoDelete = { u -> undoing { ClipboardManager.undoUnfavorite(*u.toTypedArray()) } },
        purge = { u -> service.lifecycleScope.launch { ClipboardManager.purgeUnfavored(*u.toTypedArray()) } },
    )

    // the last deleted back first: each place is among those left by then
    private val deletedFolders = DeletedEntries<DeletedFolder>(
        undoDelete = { all -> undoing { all.asReversed().map { ClipboardManager.undoDeleteFolder(it) }.maxOrNull()?.let { sayFailed(it, R.string.learning_undo_gone) } } },
        purge = {},
    )

    private fun undoing(undo: suspend () -> Unit) {
        service.lifecycleScope.launch {
            undo()
            searchAgain()
        }
    }

    private fun sayDeleted(vararg id: Int) {
        val (count, undo) = deleted.deleted(id.toList())
        service.say(context.resources.getString(R.string.num_items_deleted, count), undo)
    }

    // the page's entries in order, each with the kinds it holds
    private var kinds = emptyList<Pair<Int, Int>>()

    // till the page just turned to is told, the row keeps the other's: it neither goes nor filters by the wrong entries
    private var kindsOf: ClipboardPage? = null

    private var kindsJob: Job? = null

    private val offered get() = kinds.fold(0) { all, (_, k) -> all or k }

    private var shelf = ClipShelf()

    // 最近 has none
    private val folders get() = if (page == ClipboardPage.Favorites) shelf.folders else emptyList()

    private var emptyFolder = false

    private val filterActs = object : ClipboardFilterUi.Acts {
        override fun choose(filter: ClipFilter) {
            chosen = filter
            if (kindsOf == page) filterPage(chosenNow = true)
        }

        override fun newFolder() = AppUtil.launchClipFolder(context)

        override fun folderMenu(anchor: View, name: String) {
            val actions = RustClipFolders.menu(shelf.folders, name)
            val rows = actions.map {
                val (label, icon) = when (it) {
                    RustClipFolders.Action.Rename -> R.string.clip_folder_rename to R.drawable.ic_baseline_edit_24
                    RustClipFolders.Action.Left -> R.string.clip_folder_left to R.drawable.ic_baseline_keyboard_arrow_left_24
                    RustClipFolders.Action.Right -> R.string.clip_folder_right to R.drawable.ic_baseline_keyboard_arrow_right_24
                    RustClipFolders.Action.Delete -> R.string.clip_folder_delete to R.drawable.ic_baseline_delete_24
                }
                IconMenu.Row(context.getString(label), icon)
            }
            promptMenu.show(IconMenu(anchor, rows) { picked ->
                when (actions[picked]) {
                    RustClipFolders.Action.Rename -> AppUtil.launchClipFolder(context, rename = name)
                    RustClipFolders.Action.Left -> moveFolder(name, -1)
                    RustClipFolders.Action.Right -> moveFolder(name, 1)
                    RustClipFolders.Action.Delete -> deleteFolder(name)
                }
            })
        }
    }

    private fun sayFailed(said: FolderNamed.Said, gone: Int) = when (said) {
        FolderNamed.Said.Gone -> service.say(gone)
        FolderNamed.Said.Unwritten -> service.say(R.string.clipboard_not_written)
        else -> Unit
    }

    private fun moveFolder(name: String, by: Int) {
        service.lifecycleScope.launch { sayFailed(ClipboardManager.moveFolder(name, by), R.string.clip_folder_gone) }
    }

    private fun deleteFolder(name: String) {
        service.lifecycleScope.launch {
            val (said, deleted) = ClipboardManager.deleteFolder(name)
            if (deleted == null) return@launch sayFailed(said, R.string.clip_folder_gone)
            service.say(context.getString(R.string.clip_folder_deleted, name), deletedFolders.deleted(listOf(deleted)).second)
        }
    }

    private fun filterPage(chosenNow: Boolean) {
        val (folder, kind) = RustClipFolders.kept(chosen.folder, chosen.kind, folders, offered)
        val kept = ClipFilter(folder, kind)
        val fellBack = kept != chosen
        chosen = kept
        val only = when {
            folder.isNotEmpty() -> kinds.filter { shelf.of[it.first] == folder }
            kind != 0 -> kinds.filter { it.second and kind != 0 }
            else -> null
        }?.map { it.first }
        emptyFolder = folder.isNotEmpty() && only.isNullOrEmpty()
        lists.getValue(page).filter(only, chosenNow || fellBack)
        showPage()
    }

    private fun tellKinds() {
        kindsJob?.cancel()
        val of = page
        kindsJob = imeScope.launch {
            ClipboardManager.changes.collectLatest {
                shelf = ClipboardManager.shelf()
                // the folders at once, before what takes longer: the kinds come after them in the row
                showPage()
                kinds = try {
                    ClipboardManager.kinds(of == ClipboardPage.Favorites, clipboardMaskSensitive)
                } catch (e: CancellationException) {
                    throw e
                } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
                    Timber.w(e, "The clipboard's entries not told by kind")
                    emptyList()
                }
                val turned = kindsOf != of
                kindsOf = of
                filterPage(chosenNow = turned)
            }
        }
    }

    private fun selectPage(to: ClipboardPage) {
        search(false)
        page = to
        tellKinds()
        internal.clipboardPage.setValue(to.name)
        ui.select(to)
        showPage()
    }

    private fun showPage() {
        val inEmptyFolder = emptyFolder && page == ClipboardPage.Favorites
        val listening = clipboardEnabledPref.getValue()
        val limit = prefs.clipboardHistoryLimit.getValue()
        when (page) {
            ClipboardPage.Recent -> ui.emptyUi.setHint(limit)
            ClipboardPage.Favorites -> if (inEmptyFolder) ui.favoritesEmptyUi.setFolderHint() else ui.favoritesEmptyUi.setHint(RustClipboardPages.favoritesEmpty(listening, limit))
        }
        val shows = if (inEmptyFolder) ClipboardShows.Empty else RustClipboardPages.shows(page, listening, empty.getValue(page))
        ui.show(page, shows, searching)
        val chips = when {
            searching -> emptyList()
            shows == ClipboardShows.List -> RustClipFolders.chips(page, folders, offered)
            // an empty 收藏 has its folders still
            else -> RustClipFolders.chips(page, folders, 0)
        }
        ui.showFilter(chips, chosen)
    }

    override fun onAttached() {
        ClipboardManager.sharedSensitive = null
        empty[ClipboardPage.Recent] = ClipboardManager.recentCount == 0
        empty[ClipboardPage.Favorites] = ClipboardManager.favoriteCount == 0
        val remembered = ClipboardPage.entries.firstOrNull { it.name == internal.clipboardPage.getValue() } ?: ClipboardPage.Recent
        selectPage(RustClipboardPages.opening(remembered, copiesAtLeave, ClipboardManager.copies, clipboardEnabledPref.getValue(), backFrom))
        for (list in lists.values) {
            list.adapter.addLoadStateListener(list.loadStateListener)
            list.collect()
        }
        clipboardEnabledPref.registerOnChangeListener(clipboardEnabledListener)
        prefs.clipboardHistoryLimit.registerOnChangeListener(clipboardLimitListener)
        showLock()
        // said once: an upgrade's pins are the favourites now; a new install has none and is told nothing. Not before the
        // file's favourites are counted, or an upgrade's would be taken for none
        if (!internal.clipboardPinsMovedTold.getValue() && ClipboardManager.countedTheFile) {
            internal.clipboardPinsMovedTold.setValue(true)
            if (ClipboardManager.favoriteCount > 0) service.say(R.string.clipboard_pins_moved)
        }
    }

    private val pasted = mutableListOf<Int>()

    private fun movePasted() {
        if (pasted.isEmpty()) return
        val ids = pasted.toList()
        pasted.clear()
        service.lifecycleScope.launch { ClipboardManager.used(ids) }
    }

    // the input view replaced (a rotation, a theme) never detaches its windows, but finishes their input
    override fun onFinishInput() {
        closeMenus()
        movePasted()
    }

    override fun onDetached() {
        search(false)
        movePasted()
        copiesAtLeave = ClipboardManager.copies
        clipboardEnabledPref.unregisterOnChangeListener(clipboardEnabledListener)
        prefs.clipboardHistoryLimit.unregisterOnChangeListener(clipboardLimitListener)
        for (list in lists.values) {
            list.adapter.removeLoadStateListener(list.loadStateListener)
            list.submitJob?.cancel()
        }
        kindsJob?.cancel()
        closeMenus()
    }

    override val title: String by lazy {
        context.getString(R.string.clipboard)
    }

    override val extensionInTitle = true

    override fun onCreateBarExtension(): View = ui.extension

    companion object {
        // in memory: a restarted process has copied nothing since, as its count starts at 0 too
        private var copiesAtLeave = 0L

        // kept across the panel's openings while the keys stay up; a lock found on a field later would surprise
        private var locked = false

        // the engine hands the same readings each time: spelled once, not at each search opened. Held weakly, so an
        // engine made anew lets its old map go
        private var matcher: Pair<WeakReference<Map<Int, IntArray>>, RustClipboardSearch>? = null

        private suspend fun matcherOf(readings: Map<Int, IntArray>): RustClipboardSearch =
            matcher?.takeIf { it.first.get() === readings }?.second
                ?: withContext(Dispatchers.Default) { RustClipboardSearch(readings) }.also { matcher = WeakReference(readings) to it }

        /** Whether a paste from the panel or its 切词 goes back to the keys: the lock and the setting. */
        fun returnsAfterPaste(setting: Boolean) = RustClipboardPages.returnsAfterPaste(locked, setting)

        /** The keys hidden or another field: unlocked. */
        fun inputFinished() {
            locked = false
        }
    }
}
