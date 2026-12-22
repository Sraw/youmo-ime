/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.clipboard

import android.content.ClipData
import android.os.Looper
import androidx.arch.core.executor.ArchTaskExecutor
import androidx.arch.core.executor.DefaultTaskExecutor
import androidx.paging.PagingSource
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.async
import kotlinx.coroutines.asCoroutineDispatcher
import kotlinx.coroutines.job
import kotlinx.coroutines.runBlocking
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.WAIT_MS
import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.data.clipboard.db.ClipboardEntry
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.until
import org.fcitx.fcitx5.android.utils.appContext
import org.fcitx.fcitx5.android.utils.clipboardManager
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import java.time.Duration
import java.util.concurrent.Executor
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger

/**
 * A page read while a change lands is read again. Room's own paging source lets a change go by while its first load
 * runs (2.8.4), and the panel kept listing what was there before till the next change.
 */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class ClipboardPagesTest {

    // Room's queries and its change tracking run here: idle, it has told every page of every change
    private val room = object : DefaultTaskExecutor() {
        val running = AtomicInteger()

        // shut, what is sent waits: a read that ended before its caller suspended would come back with no dispatch
        private val waiting = arrayListOf<Runnable>()
        private var shut = false

        override fun executeOnDiskIO(runnable: Runnable) {
            running.incrementAndGet()
            val counted = Runnable {
                try {
                    runnable.run()
                } finally {
                    running.decrementAndGet()
                }
            }
            val waits = synchronized(waiting) { shut.also { if (it) waiting.add(counted) } }
            if (!waits) super.executeOnDiskIO(counted)
        }

        fun shut() = synchronized(waiting) { shut = true }

        fun open() = synchronized(waiting) {
            shut = false
            waiting.toList().also { waiting.clear() }
        }.forEach { super.executeOnDiskIO(it) }

        fun idle() = until("Room idle", { running.get() }) { running.get() == 0 }
    }

    private val limit = AppPrefs.getInstance().clipboard.clipboardHistoryLimit
    private val limitBefore = limit.getValue()

    @Before
    fun fresh() = runBlocking {
        settle()
        ClipboardManager.resetDuplicateCheck()
        ClipboardManager.nukeTable()
        ArchTaskExecutor.getInstance().setDelegate(room)
    }

    @After
    fun restore() {
        ArchTaskExecutor.getInstance().setDelegate(null)
        limit.setValue(limitBefore)
    }

    private suspend fun settle() = ClipboardManager.coroutineContext.job.children.forEach { it.join() }

    private fun copy(text: String) = runBlocking {
        settle()
        ClipboardManager.resetDuplicateCheck()
        // each at a time of its own: the pages go by time
        shadowOf(Looper.getMainLooper()).idleFor(Duration.ofSeconds(1))
        appContext.clipboardManager.setPrimaryClip(ClipData.newPlainText(null, text))
        settle()
        shadowOf(Looper.getMainLooper()).idleFor(Duration.ofSeconds(1))
    }

    private fun page(favorites: Boolean): List<ClipboardEntry> = runBlocking {
        settle()
        val source = source(favorites)
        (source.load(PagingSource.LoadParams.Refresh(null, 50, false)) as PagingSource.LoadResult.Page).data
    }

    private fun source(favorites: Boolean) = if (favorites) ClipboardManager.favoriteEntries() else ClipboardManager.recentEntries()

    private fun id(text: String, favorites: Boolean = false) = page(favorites).first { it.text == text }.id

    private class Read(val texts: List<String>, val readAgain: Boolean)

    /** [change] made once the page's first load has read the database, and Room has told it before that load ends. */
    private fun firstLoadAcross(favorites: Boolean, change: suspend () -> Unit): Read {
        val source = source(favorites)
        // its watch on the table in place
        room.idle()
        val held = LinkedBlockingQueue<Runnable>()
        val loading = CoroutineScope(Executor(held::put).asCoroutineDispatcher()).async {
            source.load(PagingSource.LoadParams.Refresh(null, 50, false))
        }
        fun next() = held.poll(WAIT_MS, TimeUnit.MILLISECONDS) ?: error("the load never came back")
        // into the load, which goes to Room's thread to read once it has suspended
        room.shut()
        next().run()
        room.open()
        // read: back to this thread, held
        val read = next()
        runBlocking {
            change()
            settle()
        }
        room.idle()
        read.run()
        while (!loading.isCompleted) next().run()
        val texts = (runBlocking { loading.await() } as PagingSource.LoadResult.Page).data.map { it.text }
        return Read(texts, source.invalid)
    }

    @Test
    fun a最近ReadAcrossAChangeIsReadAgain() {
        copy("公园")
        copy("散步")
        val park = id("公园")
        val deleted = firstLoadAcross(favorites = false) { ClipboardManager.delete(park) }
        val undone = firstLoadAcross(favorites = false) { ClipboardManager.undoDelete(park) }
        val cleared = firstLoadAcross(favorites = false) { ClipboardManager.deleteAllRecent() }
        copy("公园")
        copy("散步")
        val used = firstLoadAcross(favorites = false) { ClipboardManager.used(listOf(id("公园"))) }
        val edited = firstLoadAcross(favorites = false) { ClipboardManager.updateText(id("散步"), "散步去") }
        val copied = firstLoadAcross(favorites = false) {
            ClipboardManager.resetDuplicateCheck()
            shadowOf(Looper.getMainLooper()).idleFor(Duration.ofSeconds(1))
            appContext.clipboardManager.setPrimaryClip(ClipData.newPlainText(null, "北京"))
        }
        val copiedAgain = firstLoadAcross(favorites = false) {
            ClipboardManager.resetDuplicateCheck()
            shadowOf(Looper.getMainLooper()).idleFor(Duration.ofSeconds(1))
            appContext.clipboardManager.setPrimaryClip(ClipData.newPlainText(null, "散步去"))
        }
        val trimmed = firstLoadAcross(favorites = false) { limit.setValue(1) }
        // the case Room's own invalidation takes, the first load over before the change: a purge, which does not call
        // listsChanged, takes a marked row from the table
        val marked = id("散步去")
        runBlocking { ClipboardManager.delete(marked) }
        val loadedBefore = source(favorites = false).also {
            runBlocking { it.load(PagingSource.LoadParams.Refresh(null, 50, false)) }
            room.idle()
            runBlocking { ClipboardManager.purgeMarked(marked) }
            room.idle()
        }
        val reads = listOf(deleted, undone, cleared, used, edited, copied, copiedAgain, trimmed)
        assertRows(
            // what each page read was the database before the change: the case each row stands for
            "read before each" to {
                assertEquals(
                    listOf(
                        listOf("散步", "公园"), listOf("散步"), listOf("散步", "公园"), listOf("散步", "公园"),
                        listOf("公园", "散步"), listOf("公园", "散步去"), listOf("北京", "公园", "散步去"),
                        listOf("散步去", "北京", "公园"),
                    ),
                    reads.map { it.texts },
                )
            },
            "a delete" to { assertTrue(deleted.readAgain) },
            "its undo" to { assertTrue(undone.readAgain) },
            "the trash" to { assertTrue(cleared.readAgain) },
            "a paste moving it first" to { assertTrue(used.readAgain) },
            "an edit" to { assertTrue(edited.readAgain) },
            "a copy" to { assertTrue(copied.readAgain) },
            "a copy of one there" to { assertTrue(copiedAgain.readAgain) },
            "a lower limit" to { assertTrue(trimmed.readAgain) },
            "one loaded before" to { assertTrue(loadedBefore.invalid) },
        )
    }

    @Test
    fun a收藏ReadAcrossAChangeIsReadAgain() = runBlocking {
        copy("公园")
        copy("散步")
        val favorited = firstLoadAcross(favorites = true) { ClipboardManager.favorite(id("公园")) }
        ClipboardManager.favorite(id("散步"))
        val moved = firstLoadAcross(favorites = true) { ClipboardManager.moveFavoriteFirst(id("公园", favorites = true)) }
        var u: ClipboardManager.Unfavored? = null
        val unfavorited = firstLoadAcross(favorites = true) { u = ClipboardManager.unfavorite(id("散步", favorites = true)) }
        val undone = firstLoadAcross(favorites = true) { ClipboardManager.undoUnfavorite(u!!) }
        val nuked = firstLoadAcross(favorites = true) { ClipboardManager.nukeTable() }
        val reads = listOf(favorited, moved, unfavorited, undone, nuked)
        assertRows(
            "read before each" to {
                assertEquals(
                    listOf(listOf(), listOf("散步", "公园"), listOf("公园", "散步"), listOf("公园"), listOf("公园", "散步")),
                    reads.map { it.texts },
                )
            },
            "a favourite" to { assertTrue(favorited.readAgain) },
            "moved first" to { assertTrue(moved.readAgain) },
            "unfavourited" to { assertTrue(unfavorited.readAgain) },
            "its undo" to { assertTrue(undone.readAgain) },
            "everything cleared" to { assertTrue(nuked.readAgain) },
        )
    }
}
