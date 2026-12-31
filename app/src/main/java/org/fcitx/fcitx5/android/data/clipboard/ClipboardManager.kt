/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2023 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.clipboard

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.database.Cursor
import android.database.sqlite.SQLiteAccessPermException
import android.database.sqlite.SQLiteDatabase
import android.database.sqlite.SQLiteCantOpenDatabaseException
import android.database.sqlite.SQLiteDatabaseLockedException
import android.database.sqlite.SQLiteDiskIOException
import android.database.sqlite.SQLiteException
import android.database.sqlite.SQLiteFullException
import android.database.sqlite.SQLiteOutOfMemoryException
import android.database.sqlite.SQLiteReadOnlyDatabaseException
import android.database.sqlite.SQLiteTableLockedException
import androidx.annotation.Keep
import androidx.annotation.VisibleForTesting
import androidx.paging.PagingSource
import androidx.paging.PagingState
import androidx.room.Room
import androidx.room.withTransaction
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import org.fcitx.fcitx5.android.backup.RestorePlan
import org.fcitx.fcitx5.android.data.Restores
import org.fcitx.fcitx5.android.BuildConfig
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.clipboard.ClipboardManager.Kept
import org.fcitx.fcitx5.android.data.clipboard.db.ClipFolderDao
import org.fcitx.fcitx5.android.data.clipboard.db.ClipboardDao
import org.fcitx.fcitx5.android.data.clipboard.db.ClipboardDatabase
import org.fcitx.fcitx5.android.data.clipboard.db.ClipboardEntry
import org.fcitx.fcitx5.android.engine.rs.RustClipFolders
import org.fcitx.fcitx5.android.engine.rs.RustClipboardPages
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.prefs.ManagedPreference
import org.fcitx.fcitx5.android.utils.WeakHashSet
import org.fcitx.fcitx5.android.utils.appContext
import org.fcitx.fcitx5.android.utils.clipboardManager
import org.fcitx.fcitx5.android.utils.snapshot
import timber.log.Timber
import java.io.File
import java.io.IOException

object ClipboardManager : ClipboardManager.OnPrimaryClipChangedListener,
    CoroutineScope by CoroutineScope(SupervisorJob() + Dispatchers.Default) {
    // replaced under the mutex on any thread, read without it
    @Volatile
    private lateinit var clbDb: ClipboardDatabase
    @Volatile
    private lateinit var clbDao: ClipboardDao
    @Volatile
    private lateinit var clipFolders: ClipFolders
    // what clbDb leaves beside it for the next start, for nukeTable
    @Volatile
    private var kept = Kept.NOTHING

    internal enum class Kept {
        // clbDb the file, or in-memory beside a file holding none of the user's clips
        NOTHING,
        // in-memory beside a file failing with what will not pass, or holding undeletable clips
        UNOPENABLE,
        // in-memory beside the user's file that failed with what may pass: its clips back once it opens
        MAY_OPEN
    }

    fun interface OnClipboardUpdateListener {
        fun onUpdate(entry: ClipboardEntry)
    }

    private val clipboardManager = appContext.clipboardManager

    private val mutex = Mutex()

    // written on Room's and the default threads, read on main
    @Volatile
    var recentCount: Int = 0
        private set

    @Volatile
    var favoriteCount: Int = 0
        private set

    /** Whether [favoriteCount] is the file's: not till a start's open has counted it, nor in memory, which holds none of it. */
    @Volatile
    var countedTheFile = false
        private set

    // one count at a time, or one read before a clearing and set after its own would stay; always the last lock taken
    private val counting = Mutex()

    // off the main thread: one there waiting for the lock would keep its holder from going on.
    // The flag after the counts: whoever reads it true reads them as counted
    private suspend fun updateItemCount() = withContext(Dispatchers.Default) {
        counting.withLock {
            recentCount = clbDao.recentCount()
            favoriteCount = clbDao.favoriteCount()
            countedTheFile = clbDb.openHelper.databaseName != null
        }
    }

    /** Clips taken this run, a copy of the same text again too: the panel opens on 最近 after one. */
    @Volatile
    var copies = 0L
        private set

    private val onUpdateListeners = WeakHashSet<OnClipboardUpdateListener>()

    private val clearUrlsPref = AppPrefs.getInstance().clipboard.clipboardClearUrls

    // compiling ~200 providers' regexes takes a while
    private val clearUrls by lazy {
        runCatching {
            val rules = appContext.resources.openRawResource(R.raw.clearurls_rules)
                .bufferedReader().use { it.readText() }
            ClearURLs(rules)
        }.onFailure { Timber.w(it, "Failed to load ClearURLs rules") }.getOrNull()
    }

    private fun transform(text: String): String =
        if (clearUrlsPref.getValue()) cleanClipboardText(text, clearUrls?.let { it::transform }) else text

    // told from a copy outside the lock: a ConcurrentModificationException there would kill the process (no handler)
    fun addOnUpdateListener(listener: OnClipboardUpdateListener) {
        synchronized(onUpdateListeners) { onUpdateListeners.add(listener) }
    }

    fun removeOnUpdateListener(listener: OnClipboardUpdateListener) {
        synchronized(onUpdateListeners) { onUpdateListeners.remove(listener) }
    }

    private val enabledPref = AppPrefs.getInstance().clipboard.clipboardListening

    @Keep
    private val enabledListener = ManagedPreference.OnChangeListener<Boolean> { _, value ->
        if (value) {
            clipboardManager.addPrimaryClipChangedListener(this)
        } else {
            clipboardManager.removePrimaryClipChangedListener(this)
        }
    }

    private val limitPref = AppPrefs.getInstance().clipboard.clipboardHistoryLimit

    @Keep
    private val limitListener = ManagedPreference.OnChangeListener<Int> { _, _ ->
        launch {
            orNeutral(Unit) {
                written { removeOutdated() }
                updateItemCount()
            }
        }
    }

    @Volatile
    var lastEntry: ClipboardEntry? = null

    // listeners first: whoever sees [lastEntry] knows what they posted to main is queued already
    @VisibleForTesting
    internal fun updateLastEntry(entry: ClipboardEntry) {
        synchronized(onUpdateListeners) { onUpdateListeners.snapshot() }.forEach { it.onUpdate(entry) }
        lastEntry = entry
    }

    fun init(context: Context) {
        Restores.beforeClipboard(context)
        open(context)
        enabledListener.onChange(enabledPref.key, enabledPref.getValue())
        enabledPref.registerOnChangeListener(enabledListener)
        limitPref.registerOnChangeListener(limitListener)
        launch {
            mutex.withLock {
                startUp { openDatabase(context) }
                tidyUp()
            }
        }
    }

    private suspend fun tidyUp() {
        startUp {
            // marked by a process that died with its undo offer up: nothing can undo them now
            clbDao.purgeAllMarked()
            clipFolders.tidy()
            // after the open, not by a limitListener launch that could run before it
            removeOutdated()
        }
        // after a failed purge too: else the panel would open as if empty, and the open's merged favorites unseen
        startUp { written { updateItemCount() } }
    }

    // nothing handles init's launch's exceptions: a persistent one would crash every start
    private suspend fun startUp(step: suspend () -> Unit) {
        runCatching { step() }.onFailure {
            if (it is CancellationException || it !is Exception) throw it
            Timber.w(it, "Failed to start the clipboard database")
        }
    }

    private fun open(context: Context) {
        switchTo(clipboardDatabase(context, CLIPBOARD_DATABASE), Kept.NOTHING)
    }

    /** Until the next start retries the kept files: this run's clips cannot move into the file mid-run. */
    private fun openInMemory(context: Context, kept: Kept) {
        clbDb.close()
        switchTo(Room.inMemoryDatabaseBuilder(context, ClipboardDatabase::class.java).addCallback(ClipFolderDao.MADE_AT_OPEN).build(), kept)
    }

    private fun switchTo(db: ClipboardDatabase, kept: Kept) {
        clbDb = db
        clbDao = db.clipboardDao()
        clipFolders = ClipFolders(db.clipFolderDao())
        this.kept = kept
        countedTheFile = false
    }

    // returns what it could not delete: a clip-holding file the user's clearing tries to delete again
    private fun startOver(context: Context, path: File): List<File> {
        clbDb.close()
        val left = deleteWithJournals(context, path)
        if (left.isNotEmpty()) {
            Timber.w("Clipboard database could not be deleted to start it over: %s left", left.joinToString { it.name })
        }
        open(context)
        return left
    }

    // directories too, which deleteDatabase leaves: a journal would else be played over the new database
    private fun deleteWithJournals(context: Context, path: File): List<File> {
        withJournals(path).forEach { it.deleteRecursively() }
        context.deleteDatabase(CLIPBOARD_DATABASE)
        return withJournals(path).filter { it.exists() }
    }

    // a failing open sleeps 500 ms before it retries
    private suspend fun openDatabase(context: Context) {
        withContext(Dispatchers.IO) {
            val path = context.getDatabasePath(CLIPBOARD_DATABASE)
            // a successful import exits the app before anything opens the file
            val marker = importedClipboardMarker(path.parentFile)
            // read before the open, which creates a missing file
            val heldClips = path.isFile && path.length() > 0
            var startedOver = false
            var leftClips = false
            var inMemoryForWhatMayPass = false
            openOrFallBack(
                path,
                marker.exists(),
                open = { clbDb.openHelper.writableDatabase },
                startOver = {
                    startedOver = true
                    leftClips = path in startOver(context, path) && path.isFile && path.length() > 0
                },
                openInMemory = {
                    inMemoryForWhatMayPass = it
                    openInMemory(context, keptInMemory(it, startedOver, heldClips, leftClips))
                }
            )
            // kept for what may pass, the file is still the backup's; else the next start takes it for the user's and keeps it forever
            if (startedOver || !inMemoryForWhatMayPass) marker.deleteRecursively()
            // in memory, they would be lost with this run: kept for the file's next open
            if (clbDb.openHelper.databaseName != null) {
                try {
                    mergeKeptFavorites(clbDb, path.parentFile!!)
                } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
                    if (e is CancellationException) throw e
                    Timber.w(e, "Favourites kept at a restore not merged: tried again at the next open")
                }
            }
        }
    }

    // Room's isOpen turns true again once a statement reaches the closed database, which then only throws
    @Volatile
    private var closedForImport = false

    // around an import: an open connection would keep writing to the old files, losing clips
    suspend fun closeDatabase() {
        mutex.withLock {
            clbDb.close()
            closedForImport = true
            // the import replaces the file now: nukeTable must not delete it, nor warn of its clips
            kept = Kept.NOTHING
        }
    }

    /** The backup's file if the marker is beside it, else the user's, kept as at a start. */
    suspend fun reopenDatabase() = mutex.withLock {
        if (closedForImport || !clbDb.isOpen) open(appContext)
        closedForImport = false
        written { openDatabase(appContext) }
        updateItemCount()
    }

    suspend fun get(id: Int): ClipboardEntry? = orNeutral(null) { clbDao.get(id) }

    /** false too when it cannot be read: not known to be deleted. */
    suspend fun isGone(id: Int): Boolean = orNeutral(false) { clbDao.get(id) == null }

    // Room's paging source lets by a change landing while its first load runs, and the page then listed what was there
    // before till the next change: each one handed out is invalidated after every write here
    private val pages = WeakHashSet<PagingSource<Int, ClipboardEntry>>()

    private fun paged(source: PagingSource<Int, ClipboardEntry>) = source.also {
        synchronized(pages) { pages.add(it) }
        it.registerInvalidatedCallback { synchronized(pages) { pages.remove(it) } }
    }

    private fun listsChanged() {
        synchronized(pages) { pages.snapshot() }.forEach { it.invalidate() }
        changes.update { it + 1 }
    }

    /** Counts the writes a page could show. */
    val changes = MutableStateFlow(0L)

    // every write a page could show goes through it; a purge alone does not: it takes only marked rows, which no page lists
    private inline fun <T> written(write: () -> T): T = write().also { listsChanged() }

    fun recentEntries() = paged(clbDao.recentEntries())

    fun favoriteEntries() = paged(clbDao.favoriteEntries())

    /** Those of [ids] still there, in that order: a page filtered. */
    fun entriesOf(ids: List<Int>): PagingSource<Int, ClipboardEntry> = paged(EntriesOf(ids))

    private class EntriesOf(private val ids: List<Int>) : PagingSource<Int, ClipboardEntry>() {
        override fun getRefreshKey(state: PagingState<Int, ClipboardEntry>): Int? =
            state.anchorPosition?.let { (it - state.config.initialLoadSize / 2).coerceAtLeast(0) }

        override suspend fun load(params: LoadParams<Int>): LoadResult<Int, ClipboardEntry> {
            val key = (params.key ?: 0).coerceIn(0, ids.size)
            val from = if (params is LoadParams.Prepend) (key - params.loadSize).coerceAtLeast(0) else key
            val to = if (params is LoadParams.Prepend) key else (key + params.loadSize).coerceAtMost(ids.size)
            // thrown, it would end the keyboard: the panel's launch has no handler
            val found = orNeutral(null) { clbDao.entriesOf(ids.subList(from, to)) }?.associateBy { it.id }
                ?: return LoadResult.Error(IOException("clipboard entries not read"))
            return LoadResult.Page(
                ids.subList(from, to).mapNotNull(found::get),
                from.takeIf { it > 0 },
                to.takeIf { it < ids.size },
                // the list holds its place by them over a refresh
                itemsBefore = from,
                itemsAfter = ids.size - to,
            )
        }
    }

    /** Each entry of a page in its order with the kinds it holds; none of one [masked], or the filter would tell what the dots hide. */
    suspend fun kinds(favorite: Boolean, masked: Boolean): List<Pair<Int, Int>> = orNeutral(emptyList()) {
        withContext(Dispatchers.Default) {
            clbDao.idsInOrder(favorite).chunked(KINDS_AT_ONCE).flatMap { ids ->
                val some = clbDao.starts(ids, KINDS_CHARS).associateBy { it.id }
                ids.mapNotNull(some::get).map { it.id to if (it.sensitive && masked) 0 else RustClipboardPages.kinds(it.text) }
            }
        }
    }

    // as much as the rules look at
    private const val KINDS_CHARS = 5000
    private const val KINDS_AT_ONCE = 64

    /** A page's entries in its order, read whole: what a search looks through. */
    suspend fun entries(favorite: Boolean): List<ClipboardEntry> = orNeutral(emptyList()) { clbDao.entries(favorite) }

    /** For a backup: the file's, though this run is on a database in memory; null where they cannot be read, which is not none. */
    internal suspend fun favoritesToBackUp(): KeptFavorites? = withContext(Dispatchers.IO) {
        val file = appContext.getDatabasePath(CLIPBOARD_DATABASE)
        try {
            if (!countedTheFile) return@withContext favoritesOf(file)
            clbDb.withTransaction {
                val shelf = clipFolders.shelf()
                KeptFavorites(shelf.folders, clbDao.entries(true).map { KeptFavorite(it.text, it.type, it.sensitive, it.timestamp, shelf.of[it.id].orEmpty()) })
            }
        } catch (e: SQLiteException) {
            Timber.w("favourites not read for a backup: %s", e.javaClass.name)
            null
        } catch (e: CancellationException) {
            ensureActive()
            Timber.w("favourites not read for a backup: %s", e.javaClass.name)
            null
        } catch (e: IllegalStateException) {
            Timber.w("favourites not read for a backup: %s", e.javaClass.name)
            null
        }
    }

    /**
     * [Already]: in the folder asked for too; [Moved], [Out]: a favourite already, now in another folder or in none;
     * [NoFolder]: renamed or deleted as its menu was open, nothing done.
     */
    enum class Favorited { Added, AddedSensitive, Already, Moved, Out, Gone, NoFolder }

    /** A copy of the entry, first among the favourites; the entry stays in 最近. Null if it could not be written. */
    suspend fun favorite(id: Int, now: Long = System.currentTimeMillis()): Favorited? = favoriteTo(id, "", now)

    /** [favorite] into [folder]; one that is a favourite already moves there. */
    suspend fun favoriteTo(id: Int, folder: String, now: Long = System.currentTimeMillis()): Favorited? = orNeutral(null) {
        filing { favoriteWithin(id, folder, now) }.also { recount() }
    }

    private suspend fun favoriteWithin(id: Int, folder: String, now: Long): Favorited {
        // swiped away or outdated between the long press and the pick
        val entry = clbDao.get(id) ?: return Favorited.Gone
        if (folder.isNotEmpty() && !clipFolders.has(folder)) return Favorited.NoFolder
        clbDao.findFavorite(entry.text, entry.sensitive)?.let {
            return if (folder.isNotEmpty() && clipFolders.put(it.id, folder)) Favorited.Moved else Favorited.Already
        }
        val made = clbDao.insert(entry.copy(id = 0, favorite = true, timestamp = firstFavoriteTime(now)))
        clipFolders.put(made.toInt(), folder)
        return if (entry.sensitive) Favorited.AddedSensitive else Favorited.Added
    }

    // one transaction under the copy's lock, the lists told: no paging source hears of the folders' tables
    private suspend fun <T> filing(change: suspend () -> T): T = written { mutex.withLock { clbDb.withTransaction { change() } } }

    /** Empty where it cannot be read. */
    suspend fun shelf(): ClipShelf = orNeutral(ClipShelf()) { clbDb.withTransaction { clipFolders.shelf() } }

    /** The favourite [id], or of its text, into [folder], "" for none; its place among them stays. Null if it could not be written. */
    suspend fun setFolder(id: Int, folder: String): Favorited? = orNeutral(null) {
        filing { setFolderWithin(id, folder) }
    }

    private suspend fun setFolderWithin(id: Int, folder: String): Favorited {
        val favorite = favoriteOf(id)
        return when {
            favorite == null -> Favorited.Gone
            folder.isNotEmpty() && !clipFolders.has(folder) -> Favorited.NoFolder
            !clipFolders.put(favorite.id, folder) -> Favorited.Already
            folder.isEmpty() -> Favorited.Out
            else -> Favorited.Moved
        }
    }

    private suspend fun favoriteOf(id: Int) = clbDao.get(id)?.let { if (it.favorite) it else clbDao.findFavorite(it.text, it.sensitive) }

    /**
     * A folder, the last; in the same act the entry [keep] goes in it as [favoriteTo], the favourite [move] as [setFolder]:
     * one unfavourited meanwhile is not kept again. Neither where none is made.
     */
    suspend fun newFolder(raw: String, keep: Int? = null, move: Int? = null, now: Long = System.currentTimeMillis()): FolderNamed = named(raw) { name ->
        if (!clipFolders.make(name, now)) return@named FolderNamed(name, FolderNamed.Said.There)
        FolderNamed(name, FolderNamed.Said.Done, keep?.let { favoriteWithin(it, name, now) } ?: move?.let { setFolderWithin(it, name) })
    }

    suspend fun renameFolder(old: String, raw: String): FolderNamed = named(raw) { FolderNamed(it, clipFolders.rename(old, it)) }

    private suspend fun named(raw: String, change: suspend (String) -> FolderNamed): FolderNamed {
        val (name, wrong) = RustClipFolders.name(raw)
        if (name == null) return FolderNamed(raw, if (wrong == "reserved") FolderNamed.Said.Reserved else FolderNamed.Said.Invalid)
        return orNeutral(FolderNamed(name, FolderNamed.Said.Unwritten)) { filing { change(name) }.also { recount() } }
    }

    /** [Done][FolderNamed.Said.Done] too where it is at that end already. */
    suspend fun moveFolder(name: String, by: Int): FolderNamed.Said = orNeutral(FolderNamed.Said.Unwritten) {
        filing {
            if (!clipFolders.has(name)) return@filing FolderNamed.Said.Gone
            clipFolders.move(name, by)
            FolderNamed.Said.Done
        }
    }

    /** Its favourites stay, in none. What undoes it, where it is done. */
    suspend fun deleteFolder(name: String): Pair<FolderNamed.Said, DeletedFolder?> = orNeutral(FolderNamed.Said.Unwritten to null) {
        val deleted = filing { clipFolders.delete(name, clearings) }
        (if (deleted == null) FolderNamed.Said.Gone else FolderNamed.Said.Done) to deleted
    }

    /** [Gone][FolderNamed.Said.Gone] after a clearing: nothing is put back. */
    suspend fun undoDeleteFolder(deleted: DeletedFolder): FolderNamed.Said = orNeutral(FolderNamed.Said.Unwritten) {
        filing {
            if (deleted.cleared != clearings) return@filing FolderNamed.Said.Gone
            clipFolders.undo(deleted) { clbDao.get(it)?.favorite == true }
            FolderNamed.Said.Done
        }
    }

    // changed under the mutex
    @Volatile
    private var clearings = 0

    /**
     * What an undo puts back: [timestamp] its place, when it was moved to 最近 rather than marked deleted, at [movedAt];
     * [dropped]: marked with no copy in 最近, which keeps none.
     */
    class Unfavored(val id: Int, val timestamp: Long?, val dropped: Boolean = false, val movedAt: Long? = null)

    /**
     * Marked deleted when 最近 has its text; else moved there first: an upgrade's pins have no other
     * copy, and taken out they would be gone. With the history off or its limit 0, 最近 would hide it, then
     * trim it: marked deleted too, and said so. Moved, it is not trimmed till the next copy: 最近 may show one over its
     * limit, as a trim would take what the undo puts back.
     */
    suspend fun unfavorite(id: Int, now: Long = System.currentTimeMillis()): Unfavored? = orNeutral(null) {
        // a copy of the same text between the look in 最近 and the move would make a second
        written {
            mutex.withLock {
                clbDb.withTransaction {
                    val entry = favoriteOf(id) ?: return@withTransaction null
                    val keeps = enabledPref.getValue() && limitPref.getValue() > 0
                    when {
                        clbDao.findRecent(entry.text, entry.sensitive) != null -> Unfavored(entry.id, null).also { clbDao.markAsDeleted(entry.id) }
                        !keeps -> Unfavored(entry.id, null, dropped = true).also { clbDao.markAsDeleted(entry.id) }
                        else -> firstRecentTime(now).let { at ->
                            Unfavored(entry.id, entry.timestamp, movedAt = at).also { clbDao.setFavorite(entry.id, false, at) }
                        }
                    }
                }
            }
        }.also { recount() }
    }

    // a favourite of the same text made since is kept alone: two would show. One moved and copied or pasted since is
    // 最近's newest now: it stays, a favourite of it put back beside it
    suspend fun undoUnfavorite(vararg undone: Unfavored) = orNeutral(Unit) {
        // under the copy's lock, as unfavorite: a copy between the look at its time and the move back would be lost from 最近
        written {
            mutex.withLock {
                clbDb.withTransaction {
                    for (u in undone) {
                        val entry = clbDao.getEvenMarked(u.id) ?: continue
                        val again = clbDao.findFavorite(entry.text, entry.sensitive) != null
                        when {
                            u.timestamp == null && again -> clbDao.purgeMarked(u.id)
                            u.timestamp == null -> clbDao.undoDelete(u.id)
                            again -> Unit
                            entry.timestamp != u.movedAt -> {
                                val folder = clipFolders.folderOf(u.id)
                                val back = clbDao.insert(entry.copy(id = 0, favorite = true, timestamp = u.timestamp, deleted = false))
                                clipFolders.put(back.toInt(), folder)
                            }
                            else -> clbDao.setFavorite(u.id, true, u.timestamp)
                        }
                    }
                }
            }
        }
        recount()
    }

    suspend fun purgeUnfavored(vararg unfavored: Unfavored) =
        purgeMarked(*unfavored.filter { it.timestamp == null }.map { it.id }.toIntArray())

    // a card's action may come after its entry was unfavourited: not made a favourite again
    suspend fun moveFavoriteFirst(id: Int, now: Long = System.currentTimeMillis()) = orNeutral(Unit) {
        written {
            clbDb.withTransaction {
                if (clbDao.get(id)?.favorite == true) clbDao.setFavorite(id, true, firstFavoriteTime(now))
            }
        }
    }

    // above the newest even when the clock went back: the time is only their order
    private suspend fun firstFavoriteTime(now: Long) = maxOf(now, (clbDao.newestFavoriteTimestamp() ?: Long.MIN_VALUE) + 1)

    // as [firstFavoriteTime], a marked one too; else a full history would also drop what was just copied
    private suspend fun firstRecentTime(now: Long) = maxOf(now, (clbDao.newestRecentTimestamp() ?: Long.MIN_VALUE) + 1)

    /** As a copy would be; the last pasted first. */
    suspend fun used(ids: List<Int>, now: Long = System.currentTimeMillis()) = orNeutral(Unit) {
        written {
            clbDb.withTransaction {
                val first = firstRecentTime(now)
                ids.forEachIndexed { i, id -> clbDao.updateTimeIfRecent(id, first + i) }
            }
        }
    }

    enum class Edited { Saved, Blank, Gone, NotWritten }

    /** Another on its page with the same text goes: once each text. */
    suspend fun updateText(id: Int, text: String): Edited = orNeutral(Edited.NotWritten) {
        if (text.isBlank()) return@orNeutral Edited.Blank
        written {
            // under the copy's lock: a copy of the same text meanwhile would show twice
            mutex.withLock {
                clbDb.withTransaction {
                    val entry = clbDao.get(id) ?: return@withTransaction Edited.Gone
                    clbDao.updateText(id, text)
                    if (entry.favorite) clipFolders.takeOver(id, text, entry.sensitive)
                    clbDao.deleteOthersOf(id, text, entry.sensitive, entry.favorite)
                    Edited.Saved
                }.also { edited -> lastEntry?.takeIf { it.id == id && edited == Edited.Saved }?.let { updateLastEntry(it.copy(text = text)) } }
            }
        }.also { recount() }
    }

    // what was written is so though the count is not read after it
    private suspend fun recount() = orNeutral(Unit) { updateItemCount() }

    // what the bar offers to paste goes with its entry; under the copy's lock, or a copy meanwhile would lose its offer
    private fun forgetLast(ids: IntArray) {
        val last = lastEntry?.takeIf { it.id in ids } ?: return
        // an empty text is none for the bar
        updateLastEntry(last.copy(text = ""))
        lastEntry = null
    }

    /** False: it could not be marked, and stays. */
    suspend fun delete(id: Int): Boolean = orNeutral(false) {
        mutex.withLock {
            written { clbDao.markAsDeleted(id) }
            forgetLast(intArrayOf(id))
        }
        recount()
        true
    }

    /** Null if they could not be marked, and stay. */
    suspend fun deleteAllRecent(): IntArray? = orNeutral(null) {
        val ids = mutex.withLock {
            clbDao.findRecentIds().also { ids ->
                written { inBatches(ids) { clbDao.markAsDeleted(*it) } }
                forgetLast(ids)
            }
        }
        recount()
        orNeutral(Unit) { Restores.clipboardCleared(appContext, all = false) }
        ids
    }

    suspend fun undoDelete(vararg ids: Int) = orNeutral(Unit) {
        // under the copy's lock: one copied again since stays alone
        written {
            mutex.withLock {
                inBatches(ids) {
                    clbDao.purgeCopiedAgain(*it)
                    clbDao.undoDelete(*it)
                }
            }
        }
        recount()
    }

    suspend fun purgeMarked(vararg ids: Int) = orNeutral(Unit) {
        inBatches(ids) { clbDao.purgeMarked(*it) }
    }

    // Android 10 and 11's SQLite takes 999 variables at most, and 「无上限」 can clear thousands
    private suspend fun inBatches(ids: IntArray, statement: suspend (IntArray) -> Unit) {
        val batches = idBatches(ids)
        if (batches.size <= 1) return statement(ids)
        clbDb.withTransaction { for (batch in batches) statement(batch) }
    }

    suspend fun outdatedBy(limit: Int): Int = orNeutral(0) {
        val last = lastKept(limit, ALL_BEFORE) { clbDao.recentTimestampAt(it) } ?: return@orNeutral 0
        clbDao.countRecentEarlierThan(last)
    }

    /** False when some may be left: in an unopenable file, one kept for what may pass, or tables not cleared. */
    suspend fun nukeTable(): Boolean = withContext(coroutineContext) {
        // else a restore's favourites would come back at the next open
        dropFavoritesToMerge(appContext)
        val deleted = deleteAFileKeptUnopenable(appContext)
        val cleared = written {
            mutex.withLock {
                clearings++
                // before the VACUUM, which their names go with
                val folders = orNeutral(false) {
                    clbDb.withTransaction { clipFolders.clear() }
                    true
                }
                clearTables() && folders
            }
        }
        orNeutral(Unit) { updateItemCount() }
        Restores.clipboardCleared(appContext, all = true)
        val mayOpen = kept == Kept.MAY_OPEN
        if (mayOpen) Timber.w("Clipboard database kept for what may pass left at the user's clearing: its clips back once it opens")
        deleted && cleared && !mayOpen
    }

    internal fun dropFavoritesToMerge(context: Context) {
        val toMerge = favoritesToMerge(context.getDatabasePath(CLIPBOARD_DATABASE).parentFile!!)
        toMerge.delete()
        File(toMerge.parentFile, "${toMerge.name}.tmp").delete()
    }

    /** Everything from before [all] and 最近's from before [recent] cleared again. */
    internal suspend fun clearBefore(all: Long, recent: Long) = withContext(coroutineContext) {
        if (all > 0) deleteAFileKeptUnopenable(appContext)
        orNeutral(Unit) {
            written {
                mutex.withLock {
                    clearings++
                    clbDb.withTransaction {
                        clbDao.deleteEarlierThan(all, recent)
                        clipFolders.clearMadeBefore(all)
                    }
                }
                // its VACUUM too
                if (clbDao.countAll() == 0) clearTables()
            }
            updateItemCount()
        }
    }

    // cleared even if it threw after its DELETE: Room's clearAllTables then VACUUMs, which a full disk fails
    private suspend fun clearTables(): Boolean = clearedTables(
        clear = { clbDb.clearAllTables() },
        isEmpty = { clbDao.countAll() == 0 },
        // the pages are read again by nukeTable's listsChanged, though Room tells its observers only after the VACUUM
        onClearedThoughFailed = { Timber.w("Clipboard database cleared though its clearing failed: no row left") }
    )

    // clearing gives up the unopenable file too, else only clearing app data ends an in-memory clipboard; deleted for the
    // next start, as the panel may be using this run's database
    private suspend fun deleteAFileKeptUnopenable(context: Context): Boolean {
        if (kept != Kept.UNOPENABLE) return true
        return mutex.withLock {
            // another caller may have deleted it meanwhile
            if (kept != Kept.UNOPENABLE) return@withLock true
            val left = withContext(Dispatchers.IO) {
                deleteWithJournals(context, context.getDatabasePath(CLIPBOARD_DATABASE))
            }
            if (left.isEmpty()) {
                kept = Kept.NOTHING
                Timber.w("Clipboard database that would not open deleted at the user's clearing: a new one at the next start")
            } else {
                // the next clearing tries again
                Timber.w(
                    "Clipboard database that would not open could not be deleted at the user's clearing: %s left",
                    left.joinToString { it.name }
                )
            }
            left.isEmpty()
        }
    }

    /** What was last shared, of an entry shown as dots: the chooser's own copy puts it without the mark. */
    internal var sharedSensitive: String? = null

    private fun ClipData.isMarked() = description.extras?.getBoolean(ClipboardEntry.IS_SENSITIVE) == true

    @VisibleForTesting
    internal var lastClipTimestamp = -1L

    // a test's restarted app has its clock started over, while this object keeps the last start's
    @VisibleForTesting
    internal fun resetDuplicateCheck() {
        lastClipTimestamp = -1L
    }

    override fun onPrimaryClipChanged() {
        val clip = clipboardManager.primaryClip ?: return
        /**
         * skip duplicate ClipData
         * https://developer.android.com/reference/android/content/ClipboardManager.OnPrimaryClipChangedListener#onPrimaryClipChanged()
         */
        val timestamp = clip.description.timestamp
        if (timestamp == lastClipTimestamp) return
        // for the next copy alone: a system that keeps no mark would be told of its own for ever
        val shared = sharedSensitive
        sharedSensitive = null
        if (shared != null && !clip.isMarked() && clip.getItemAt(0)?.text?.toString() == shared) {
            return clipboardManager.setPrimaryClip(ClipboardEntry.clipOf(shared, true))
        }
        lastClipTimestamp = timestamp
        launch {
            mutex.withLock {
                // any app's clip: one it cannot read is not kept, the rest still are
                val entry = try {
                    ClipboardEntry.fromClipData(clip, ::transform)
                } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
                    Timber.w("Clip not read: %s", e.javaClass.name)
                    null
                } ?: return@withLock
                if (entry.text.isBlank()) return@withLock
                copies++
                try {
                    clbDao.findRecent(entry.text, entry.sensitive)?.let {
                        updateLastEntry(it.copy(timestamp = entry.timestamp))
                        written { clbDb.withTransaction { clbDao.updateTime(it.id, firstRecentTime(entry.timestamp)) } }
                        return@withLock
                    }
                    val insertedEntry = written {
                        clbDb.withTransaction {
                            val rowId = clbDao.insert(entry.copy(timestamp = firstRecentTime(entry.timestamp)))
                            removeOutdated()
                            // new entry can be deleted immediately if clipboard limit == 0
                            clbDao.get(rowId) ?: entry
                        }
                    }
                    // the bar offers it by when it was copied, not by its place
                    updateLastEntry(insertedEntry.copy(timestamp = entry.timestamp))
                    updateItemCount()
                } catch (exception: Exception) {
                    Timber.w("Failed to update clipboard database: $exception")
                    updateLastEntry(entry)
                }
            }
        }
    }

    private suspend fun removeOutdated() {
        val last = lastKept(limitPref.getValue(), ALL_BEFORE) { clbDao.recentTimestampAt(it) } ?: return
        // outright: no undo offers them back, and a purge takes only what its hint showed
        clbDao.deleteRecentEarlierThan(last)
    }

}

// a failing statement (a full disk) costs its call, not the IME: the callers' launches have no handler. On the
// database an import closed, Room throws IllegalStateException, or its own cancelled scope's CancellationException
// (neutral unless ours is cancelled)
private suspend inline fun <T> orNeutral(neutral: T, statement: () -> T): T =
    try {
        statement()
    } catch (e: SQLiteException) {
        Timber.w(e, "Clipboard database statement failed")
        neutral
    } catch (e: CancellationException) {
        currentCoroutineContext().ensureActive()
        Timber.w(e, "Clipboard database statement on a closed database")
        neutral
    } catch (e: IllegalStateException) {
        Timber.w(e, "Clipboard database statement on a closed database")
        neutral
    }

/** On failure, whether [isEmpty] finds no row (a clear that threw after its DELETE). */
internal suspend fun clearedTables(
    clear: suspend () -> Unit,
    isEmpty: suspend () -> Boolean,
    onClearedThoughFailed: () -> Unit
): Boolean {
    val clearedAll = orNeutral(false) {
        clear()
        true
    }
    if (clearedAll) return true
    if (!orNeutral(false) { isEmpty() }) return false
    onClearedThoughFailed()
    return true
}

/** Null below [limit] or for [CLIPBOARD_UNLIMITED] (OFFSET 2147483646 would sort the whole table); [now] with no room. */
internal suspend fun lastKept(limit: Int, now: Long, recentAt: suspend (Int) -> Long?): Long? = when {
    limit == CLIPBOARD_UNLIMITED -> null
    // not OFFSET -1, which SQLite takes as 0, keeping the newest
    limit > 0 -> recentAt(limit - 1)
    else -> now
}

/**
 * No start may crash on the database or delete the user's clips: a failure keeps every file and runs [openInMemory].
 * Only what cannot be the user's history is started over: a directory at the database or a journal, and when
 * [imported] a backup failing with what will not pass.
 */
internal fun openOrFallBack(
    path: File,
    imported: Boolean,
    open: () -> Unit,
    startOver: () -> Unit,
    openInMemory: (mayPass: Boolean) -> Unit
) {
    val failure = openFailure(open) ?: return
    if (!startsOver(failure, path, imported)) {
        Timber.e(failure, "Clipboard database cannot be opened: kept for the next start, this run's clips in memory")
        openInMemory(mayPass(failure, path))
        return
    }
    Timber.w(failure, "Clipboard database cannot be opened, starting it over")
    val again = openFailure {
        startOver()
        open()
    } ?: return
    Timber.w(again, "Clipboard database cannot be opened even started over: this run's clips in memory")
    openInMemory(mayPass(again, path))
}

// of any kind: what Room throws of a rejected schema is no SQLiteException
private fun openFailure(open: () -> Unit): Exception? =
    try {
        open()
        null
    } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
        e
    }

private fun startsOver(e: Exception, path: File, imported: Boolean) =
    withJournals(path).any { it.isDirectory } || (imported && !mayPass(e, path))

private fun mayPass(e: Exception, path: File) = when (e) {
    // with the file there: EMFILE, a permission or SELinux denial, a journal on a full disk
    is SQLiteCantOpenDatabaseException -> path.isFile
    is SQLiteFullException, is SQLiteDiskIOException, is SQLiteDatabaseLockedException, is SQLiteTableLockedException,
    is SQLiteOutOfMemoryException, is SQLiteAccessPermException, is SQLiteReadOnlyDatabaseException -> true
    else -> false
}

/** Clips return only from a file that held them and was not started over; an undeletable clip holder is unopenable. */
internal fun keptInMemory(mayPass: Boolean, startedOver: Boolean, heldClips: Boolean, leftClips: Boolean) = when {
    !mayPass -> Kept.UNOPENABLE
    startedOver -> if (leftClips) Kept.UNOPENABLE else Kept.NOTHING
    heldClips -> Kept.MAY_OPEN
    else -> Kept.NOTHING
}

// internal for ClipboardDatabaseMigrationTest
internal fun clipboardDatabase(context: Context, name: String): ClipboardDatabase = Room
    .databaseBuilder(context, ClipboardDatabase::class.java, name)
    // allow wipe the database instead of crashing when downgrade
    .fallbackToDestructiveMigrationOnDowngrade(dropAllTables = true)
    .addCallback(ClipFolderDao.MADE_AT_OPEN)
    .build()

// an import copies whatever the backup holds, so any of these may be a directory
private fun withJournals(path: File) = listOf("", "-journal", "-wal", "-shm").map { File(path.path + it) }

// UserDataManager's export and import know it by this name too
internal const val CLIPBOARD_DATABASE = "clbdb"

// below SQLite's 999 variables before 3.32 (SQLITE_MAX_VARIABLE_NUMBER)
internal const val ID_BATCH = 900

internal fun idBatches(ids: IntArray): List<IntArray> =
    (ids.indices step ID_BATCH).map { ids.copyOfRange(it, minOf(ids.size, it + ID_BATCH)) }

const val CLIPBOARD_UNLIMITED = Int.MAX_VALUE

// not now: the clock set back leaves entries after it
private const val ALL_BEFORE = Long.MAX_VALUE

/** The app exits after a successful import, so the next open takes the file as imported. */
internal fun importedClipboardMarker(databases: File) = File(databases, CLIPBOARD_DATABASE + RestorePlan.IMPORTED)

/** Not named after the database: it would be taken for one of its journals, and exported (it holds the sensitive ones). */
internal fun favoritesToMerge(databases: File) = File(databases, RestorePlan.FAVORITES)

@Serializable
internal data class KeptFavorite(val text: String, val type: String, val sensitive: Boolean, val timestamp: Long, val folder: String = "")

/**
 * 收藏's [folders] in their order, the empty ones too, and what is in it, [KeptFavorite.folder] "" for one in none.
 * [own]: the first so many folders are the phone's, which no restore leaves out; a backup's have a most ([RustClipFolders.merged]).
 */
@Serializable
internal class KeptFavorites(val folders: List<String> = emptyList(), val items: List<KeptFavorite> = emptyList(), val own: Int = 0) {

    /** Each text once, in the folder it has here, or else in [other]. */
    operator fun plus(other: KeptFavorites): KeptFavorites {
        val filed = (items + other.items).filter { it.folder.isNotEmpty() }.reversed().associate { (it.text to it.sensitive) to it.folder }
        val phones = (folders.take(own) + other.folders.take(other.own)).distinct()
        return KeptFavorites(
            RustClipFolders.merged((phones + folders).distinct(), other.folders),
            (items + other.items).distinctBy { it.text to it.sensitive }.map { it.copy(folder = filed[it.text to it.sensitive].orEmpty()) },
            phones.size,
        )
    }

    fun isEmpty() = folders.isEmpty() && items.isEmpty()
}

private val keptJson = Json { ignoreUnknownKeys = true }

private fun readKept(file: File): KeptFavorites {
    if (!file.isFile) return KeptFavorites()
    val json = keptJson.parseToJsonElement(file.readText())
    val items = json as? JsonArray ?: json.jsonObject["items"]?.jsonArray ?: JsonArray(emptyList())
    return runCatching {
        if (json is JsonObject) keptJson.decodeFromJsonElement(KeptFavorites.serializer(), json) else KeptFavorites(items = keptJson.decodeFromJsonElement(items))
    }.getOrElse {
        // folders that do not read cost no favourite
        KeptFavorites(items = keptJson.decodeFromJsonElement(JsonArray(items.map { JsonObject(it.jsonObject - "folder") })))
    }
}

/**
 * Before a restore replaces the phone's database: its favourites, the sensitive ones the backup lacks too, for the
 * next open to merge back. With those of a restore not yet opened, whose database this one replaces.
 * @param to the directory they are written in, if any: the restore's, put in place with the rest
 */
internal fun keepFavoritesToMerge(databases: File, to: File = databases) {
    val db = File(databases, CLIPBOARD_DATABASE)
    val phone = runCatching { if (db.isFile) phonesFavorites(db) else KeptFavorites() }.getOrElse {
        // one that may open later still holds favourites in no backup: the restore fails; one that never will holds none to save
        if (it is Exception && mayPass(it, db)) throw it
        Timber.w(it, "Clipboard favourites unreadable: the backup's alone restored")
        KeptFavorites()
    }
    val file = favoritesToMerge(databases)
    // one never readable is dropped at the next open anyway
    val all = phone + runCatching { readKept(file) }.getOrElse { KeptFavorites() }
    if (!all.isEmpty()) writeKept(all, to)
}

// half written, the next open could not read it and the phone's sensitive ones, in no backup, would be gone
private fun writeKept(all: KeptFavorites, to: File) {
    val file = favoritesToMerge(to.apply { mkdirs() })
    val tmp = File(to, "${file.name}.tmp")
    try {
        // the list alone where there are no folders: 0.8.0, put back before the next open, drops the other form unread
        tmp.writeText(if (all.folders.isEmpty()) keptJson.encodeToString(all.items) else keptJson.encodeToString(KeptFavorites.serializer(), all))
        if (!tmp.renameTo(file)) throw IOException("cannot rename ${tmp.name}")
    } finally {
        tmp.delete()
    }
}

/** [backup]'s, with those of a restore not yet opened: the next open merges them into the phone's. */
internal fun keepFavoritesToMerge(databases: File, backup: KeptFavorites, to: File) {
    val all = runCatching { readKept(favoritesToMerge(databases)) }.getOrElse { KeptFavorites() } + backup
    if (!all.isEmpty()) writeKept(all, to)
}

// read-write: a read-only open cannot rebuild the WAL index a connection not closed left, and would miss its rows
/** Of a database this run is not on, with those of a restore that wait for it to open; their newest first, as a list has them. */
internal fun favoritesOf(db: File): KeptFavorites {
    val pending = runCatching { readKept(favoritesToMerge(db.parentFile!!)) }.getOrElse { KeptFavorites() }
    val all = (if (db.isFile) phonesFavorites(db) else KeptFavorites()) + pending
    return KeptFavorites(all.folders, all.items.sortedByDescending { it.timestamp })
}

private fun phonesFavorites(db: File) = SQLiteDatabase.openDatabase(db.path, null, SQLiteDatabase.OPEN_READWRITE).use {
    fun <T> rows(sql: String, row: (Cursor) -> T) = it.rawQuery(sql, null).use { c -> buildList { while (c.moveToNext()) add(row(c)) } }
    // none in a file 0.8.0 or before wrote
    val foldered = rows("SELECT name FROM sqlite_master WHERE name IN ('${ClipFolderDao.FOLDERS}', '${ClipFolderDao.FILED}')") { }.size == 2
    val folder = if (foldered) "(SELECT folder FROM ${ClipFolderDao.FILED} f WHERE f.id=c.id)" else "NULL"
    val folders = if (foldered) rows("SELECT name FROM ${ClipFolderDao.FOLDERS} ORDER BY place") { c -> c.getString(0) } else emptyList()
    KeptFavorites(
        folders,
        rows("SELECT text, type, sensitive, timestamp, $folder FROM ${ClipboardEntry.TABLE_NAME} c WHERE pinned=1 AND deleted=0") { c ->
            KeptFavorite(c.getString(0), c.getString(1), c.getInt(2) != 0, c.getLong(3), c.getString(4).orEmpty())
        },
        own = folders.size,
    )
}

/**
 * The phone's first, in their order, the folders' too; one already there is skipped, so a merge cut short and run again adds
 * none, and goes into the kept's folder only from none.
 */
internal suspend fun mergeKeptFavorites(db: ClipboardDatabase, databases: File) {
    val file = favoritesToMerge(databases)
    if (!file.exists()) return
    val kept = try {
        readKept(file)
    } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
        // never readable: kept, it would be tried at every start
        Timber.w(e, "Favourites kept at a restore unreadable: dropped")
        file.delete()
        return
    }
    val dao = db.clipboardDao()
    val folders = ClipFolders(db.clipFolderDao())
    val now = System.currentTimeMillis()
    db.withTransaction {
        val base = dao.newestFavoriteTimestamp() ?: 0L
        kept.folders.take(kept.own).forEach { folders.make(it, now) }
        // an item's own too: a folder left out of the list costs neither
        folders.merge(kept.folders + kept.items.map { it.folder }.filter { it.isNotEmpty() }.distinct(), now)
        val made = folders.shelf().folders.toSet()
        kept.items.sortedBy { it.timestamp }.forEachIndexed { i, k ->
            val there = dao.findFavorite(k.text, k.sensitive)?.id
            val id = there
                ?: dao.insert(ClipboardEntry(text = k.text, favorite = true, timestamp = base + 1 + i, type = k.type, sensitive = k.sensitive)).toInt()
            // of one left out (RustClipFolders.merged has a most), in none
            if (k.folder in made && (there == null || folders.folderOf(id).isEmpty())) folders.put(id, k.folder)
        }
    }
    file.delete()
}

/** A throwing cleaner must not cost the entry: the original text is kept. */
internal fun cleanClipboardText(text: String, clearUrls: ((String) -> String)?): String =
    cleanClipboardText(text, BuildConfig.DEBUG, clearUrls)

// [debug] is a parameter so one test run covers both builds' logging
internal fun cleanClipboardText(text: String, debug: Boolean, clearUrls: ((String) -> String)?): String =
    clearUrls?.let {
        runCatching { it(text) }.onFailure { e ->
            // its message may quote the clip: release builds log only its class
            if (debug) {
                Timber.w(e, "Failed to clear URLs")
            } else {
                Timber.w("Failed to clear URLs: ${e.javaClass.name}")
            }
        }.getOrNull()
    } ?: text
