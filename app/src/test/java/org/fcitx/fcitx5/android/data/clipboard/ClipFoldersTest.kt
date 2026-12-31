/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.clipboard

import android.content.ClipData
import android.database.sqlite.SQLiteDatabase
import android.database.sqlite.SQLiteFullException
import android.os.Looper
import androidx.room.Room
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.job
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.data.clipboard.ClipboardManager.Favorited
import org.fcitx.fcitx5.android.data.clipboard.FolderNamed.Said
import org.fcitx.fcitx5.android.data.clipboard.db.ClipFolderDao
import org.fcitx.fcitx5.android.data.clipboard.db.ClipboardDao
import org.fcitx.fcitx5.android.data.clipboard.db.ClipboardDatabase
import org.fcitx.fcitx5.android.data.clipboard.db.ClipboardEntry
import org.fcitx.fcitx5.android.utils.appContext
import org.fcitx.fcitx5.android.utils.clipboardManager
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import java.io.File
import java.lang.reflect.InvocationTargetException
import java.lang.reflect.Proxy
import java.time.Duration
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/** 收藏's folders as they are kept: every act of one, and the clipboard's own that touch them. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class ClipFoldersTest {

    @get:Rule
    val folder = TemporaryFolder()

    @Before
    fun fresh() = runBlocking {
        settle()
        ClipboardManager.resetDuplicateCheck()
        ClipboardManager.nukeTable()
        Unit
    }

    private suspend fun settle() = ClipboardManager.coroutineContext.job.children.forEach { it.join() }

    private suspend fun copy(text: String): Int {
        settle()
        ClipboardManager.resetDuplicateCheck()
        shadowOf(Looper.getMainLooper()).idleFor(Duration.ofSeconds(1))
        appContext.clipboardManager.setPrimaryClip(ClipData.newPlainText(null, text))
        settle()
        shadowOf(Looper.getMainLooper()).idleFor(Duration.ofSeconds(1))
        return ClipboardManager.entries(favorite = false).first { it.text == text }.id
    }

    private suspend fun favorites() = ClipboardManager.entries(favorite = true)

    private suspend fun favoriteId(text: String) = favorites().first { it.text == text }.id

    private suspend fun folders() = ClipboardManager.shelf().folders

    /** Each favourite and its folder. */
    private suspend fun filed() = ClipboardManager.shelf().of.let { of -> favorites().associate { it.text to of[it.id].orEmpty() } }

    private suspend fun made(vararg names: String) = names.forEach { assertEquals(Said.Done, ClipboardManager.newFolder(it).said) }

    @Test
    @Uat("TB-435", "TB-437")
    fun oneIsKeptIntoAFolderMovesAndLeavesInItsPlace() = runBlocking {
        val a = copy("甲")
        val b = copy("乙")
        made("工作", "家")
        val into = ClipboardManager.favoriteTo(a, "工作")
        ClipboardManager.favorite(b)
        val again = ClipboardManager.favoriteTo(a, "工作")
        val plain = ClipboardManager.favorite(a)
        val moved = ClipboardManager.favoriteTo(a, "家")
        val inHome = filed()
        val stayed = ClipboardManager.setFolder(favoriteId("甲"), "家")
        val out = ClipboardManager.setFolder(favoriteId("甲"), "")
        assertRows(
            "kept into it" to { assertEquals(Favorited.Added, into) },
            "again" to { assertEquals(Favorited.Already, again) },
            "一点就收藏 of one in a folder leaves it there" to { assertEquals(Favorited.Already, plain) },
            "a favourite already moves" to { assertEquals(Favorited.Moved, moved) },
            "none more, 乙 in none" to { assertEquals(mapOf("乙" to "", "甲" to "家"), inHome) },
            "where it is already" to { assertEquals(Favorited.Already, stayed) },
            "out of it" to { assertEquals(Favorited.Out to mapOf("乙" to "", "甲" to ""), out to runBlocking { filed() }) },
            "their order as before" to { assertEquals(listOf("乙", "甲"), runBlocking { favorites().map { it.text } }) },
        )
    }

    @Test
    fun aFolderGoneAsItsMenuWasOpenIsNotMadeAgainNorAnythingKept() = runBlocking {
        val a = copy("甲")
        val b = copy("乙")
        made("工作")
        ClipboardManager.favorite(b)
        ClipboardManager.renameFolder("工作", "上班")
        val kept = ClipboardManager.favoriteTo(a, "工作")
        val moved = ClipboardManager.setFolder(favoriteId("乙"), "工作")
        assertEquals(Favorited.NoFolder to Favorited.NoFolder, kept to moved)
        assertEquals(listOf("上班") to mapOf("乙" to ""), folders() to filed())
    }

    // its menu opened on 收藏, 新建分类 picked, and the only copy put back in 最近 as the name was typed
    @Test
    fun oneUnfavouritedMeanwhileIsNotKeptAgainByAnOldMenu() = runBlocking {
        ClipboardManager.favorite(copy("甲"))
        ClipboardManager.deleteAllRecent()
        val id = favoriteId("甲")
        made("工作")
        ClipboardManager.unfavorite(id)
        val moved = ClipboardManager.setFolder(id, "工作")
        val named = ClipboardManager.newFolder("家", move = id)
        assertEquals(Favorited.Gone to Favorited.Gone, moved to named.kept)
        assertEquals(listOf("工作", "家") to emptyMap<String, String>(), folders() to filed())
    }

    @Test
    @Uat("TB-436")
    fun aNewFolderTakesTheEntryInTheSameActAndANameNotAllowedNothing() = runBlocking {
        val a = copy("甲")
        val made = ClipboardManager.newFolder("  工作 ", keep = a)
        val b = copy("乙")
        val there = ClipboardManager.newFolder("工作", keep = b)
        val reserved = ClipboardManager.newFolder("链接", keep = b)
        val empty = ClipboardManager.newFolder("  ")
        val long = ClipboardManager.newFolder("长".repeat(21))
        // two UTF-16 units each
        val twenty = ClipboardManager.newFolder("😀".repeat(20))
        val gone = ClipboardManager.newFolder("家", keep = Int.MAX_VALUE)
        assertRows(
            "made, no spaces around it, the entry in it" to {
                assertEquals(Triple("工作", Said.Done, Favorited.Added), Triple(made.name, made.said, made.kept))
            },
            "the same name" to { assertEquals(Said.There to null, there.said to there.kept) },
            "one of the row's own" to { assertEquals(Said.Reserved, reserved.said) },
            "nothing, too long" to { assertEquals(Said.Invalid to Said.Invalid, empty.said to long.said) },
            "twenty characters, not units" to { assertEquals(Said.Done, twenty.said) },
            "the entry gone meanwhile: the folder all the same" to { assertEquals(Said.Done to Favorited.Gone, gone.said to gone.kept) },
            "乙 in 收藏 by none of them" to { assertEquals(mapOf("甲" to "工作"), runBlocking { filed() }) },
            "each the last" to { assertEquals(listOf("工作", "😀".repeat(20), "家"), runBlocking { folders() }) },
        )
    }

    @Test
    @Uat("TB-438")
    fun renamedMovedDeletedAndUndoneWithWhatIsInIt() = runBlocking {
        made("一", "二", "三")
        for (text in listOf("甲", "乙")) ClipboardManager.favoriteTo(copy(text), "二")
        val moves = listOf("二", "二", "没有").map { ClipboardManager.moveFolder(it, -1) }
        val first = folders()
        repeat(2) { ClipboardManager.moveFolder("二", 1) }
        val last = folders()
        ClipboardManager.moveFolder("二", -1)
        val renamed = ClipboardManager.renameFolder("二", " 第二")
        val taken = ClipboardManager.renameFolder("第二", "三")
        val itself = ClipboardManager.renameFolder("第二", "第二")
        val missing = ClipboardManager.renameFolder("二", "四")
        val inIt = filed()
        val deleted = ClipboardManager.deleteFolder("第二").second!!
        val without = folders() to filed()
        ClipboardManager.setFolder(favoriteId("甲"), "一")
        val undone = ClipboardManager.undoDeleteFolder(deleted)
        assertRows(
            "moved, at the end already, no such folder" to { assertEquals(listOf(Said.Done, Said.Done, Said.Gone), moves) },
            "undone" to { assertEquals(Said.Done, undone) },
            "no further than the ends" to { assertEquals(listOf("二", "一", "三") to listOf("一", "三", "二"), first to last) },
            "renamed" to { assertEquals("第二" to Said.Done, renamed.name to renamed.said) },
            "to another's name" to { assertEquals(Said.There, taken.said) },
            "to its own" to { assertEquals(Said.Done, itself.said) },
            "one gone" to { assertEquals(Said.Gone, missing.said) },
            "what was in it still is" to { assertEquals(mapOf("乙" to "第二", "甲" to "第二"), inIt) },
            "deleted, its favourites in none" to { assertEquals(listOf("一", "三") to mapOf("乙" to "", "甲" to ""), without) },
            "back in its place, one moved meanwhile stays where it went" to {
                assertEquals(listOf("一", "第二", "三") to mapOf("乙" to "第二", "甲" to "一"), runBlocking { folders() to filed() })
            },
            "no such folder" to { assertEquals(Said.Gone to null, runBlocking { ClipboardManager.deleteFolder("没有") }) },
        )
    }

    @Test
    fun clearedTheyAllGoAndNoUndoBringsOneBack() = runBlocking {
        made("一", "二")
        ClipboardManager.favoriteTo(copy("甲"), "一")
        val deleted = ClipboardManager.deleteFolder("二").second!!
        assertTrue(ClipboardManager.nukeTable())
        assertEquals(Said.Gone, ClipboardManager.undoDeleteFolder(deleted))
        assertEquals(emptyList<String>() to emptyMap<String, String>(), folders() to filed())
    }

    private inline fun <reified T> kept(field: String) =
        ClipboardManager::class.java.getDeclaredField(field).apply { isAccessible = true }.get(ClipboardManager) as T

    @Test
    fun aWriteThatFailsIsNotAFolderGone() = runBlocking {
        made("一", "二")
        val deleted = ClipboardManager.deleteFolder("二").second!!
        ClipboardManager.undoDeleteFolder(deleted)
        val store = kept<ClipboardDatabase>("clbDb").openHelper.writableDatabase
        for (on in listOf("UPDATE", "INSERT", "DELETE")) {
            store.execSQL("CREATE TRIGGER full_$on BEFORE $on ON ${ClipFolderDao.FOLDERS} BEGIN SELECT RAISE(ABORT, 'full'); END")
        }
        val failed = listOf(ClipboardManager.moveFolder("一", 1), ClipboardManager.deleteFolder("二").first)
        store.execSQL("DROP TRIGGER full_DELETE")
        ClipboardManager.deleteFolder("二")
        val undone = ClipboardManager.undoDeleteFolder(deleted)
        for (on in listOf("UPDATE", "INSERT")) store.execSQL("DROP TRIGGER full_$on")
        assertEquals(List(3) { Said.Unwritten }, failed + undone)
        assertEquals(listOf("一"), folders())
    }

    /** [act] with the favourites counted by [count], which has the store's own. */
    private suspend fun <T> counted(count: (suspend () -> Int) -> Int, act: suspend () -> T): T {
        val real = kept<ClipboardDao>("clbDao")
        val field = ClipboardManager::class.java.getDeclaredField("clbDao").apply { isAccessible = true }
        field.set(ClipboardManager, Proxy.newProxyInstance(javaClass.classLoader, arrayOf(ClipboardDao::class.java)) { _, m, args ->
            if (m.name == "favoriteCount") return@newProxyInstance count(real::favoriteCount)
            try {
                m.invoke(real, *args.orEmpty())
            } catch (e: InvocationTargetException) {
                throw e.targetException
            }
        })
        return try {
            act()
        } finally {
            field.set(ClipboardManager, real)
        }
    }

    @Test
    fun aCountReadBeforeAClearingIsNotSetAfterItsOwn() = runBlocking {
        val a = copy("甲")
        val read = CompletableDeferred<Int>()
        val cleared = CountDownLatch(1)
        counted({ own ->
            // the first is slow: it has read, and the clearing goes on if it can
            runBlocking { own() }.also { if (read.complete(it)) cleared.await(500, TimeUnit.MILLISECONDS) }
        }) {
            coroutineScope {
                launch(Dispatchers.Default) { ClipboardManager.favorite(a) }
                assertEquals(1, read.await())
                launch(Dispatchers.Default) {
                    ClipboardManager.nukeTable()
                    cleared.countDown()
                }
            }
        }
        assertEquals(0, ClipboardManager.favoriteCount)
    }

    // the write is done by then: said to have failed, it would be tried again
    @Test
    fun aCountThatDoesNotReadDoesNotSayTheWriteFailed() = runBlocking {
        val a = copy("甲")
        val came = counted({ throw SQLiteFullException() }) {
            val filed = ClipboardManager.newFolder("工作").said to ClipboardManager.favoriteTo(a, "工作")
            // its undo is all that keeps one marked deleted
            val u = ClipboardManager.unfavorite(favoriteId("甲"))
            assertNotNull(u)
            ClipboardManager.undoUnfavorite(u!!)
            filed
        }
        assertEquals(Said.Done to Favorited.Added, came)
        assertEquals(mapOf("甲" to "工作"), filed())
    }

    @Test
    fun clearedAgainAfterARestoreOnlyThoseMadeBeforeTheClearing() = runBlocking {
        ClipboardManager.newFolder("以前", now = 1000)
        ClipboardManager.newFolder("以后", now = 3000)
        ClipboardManager.clearBefore(2000, 2000)
        assertEquals(listOf("以后"), folders())
    }

    @Test
    @Uat("TB-437")
    fun unfavouritedAndUndoneItIsInItsFolderAgain() = runBlocking {
        made("工作")
        ClipboardManager.favoriteTo(copy("甲"), "工作")
        // the original still in 最近, and gone from it
        val u = ClipboardManager.unfavorite(favoriteId("甲"))!!
        val without = filed()
        ClipboardManager.undoUnfavorite(u)
        val back = filed()
        ClipboardManager.deleteAllRecent()
        val moved = ClipboardManager.unfavorite(favoriteId("甲"))!!
        ClipboardManager.undoUnfavorite(moved)
        assertEquals(emptyMap<String, String>() to mapOf("甲" to "工作"), without to back)
        assertEquals(mapOf("甲" to "工作"), filed())
    }

    // its only copy moved to 最近, then the same text copied again: that one stays there, a favourite put back beside it
    @Test
    @Uat("TB-437")
    fun oneCopiedAgainBeforeItsUndoIsInItsFolderAndStaysIn最近() = runBlocking {
        made("工作")
        ClipboardManager.favoriteTo(copy("甲"), "工作")
        ClipboardManager.deleteAllRecent()
        val moved = ClipboardManager.unfavorite(favoriteId("甲"))!!
        val again = copy("甲")
        assertEquals("moved, not marked", again, moved.id)
        ClipboardManager.undoUnfavorite(moved)
        assertEquals(mapOf("甲" to "工作"), filed())
        assertEquals(listOf(again), ClipboardManager.entries(favorite = false).map { it.id })
        assertTrue("a favourite of its own", favoriteId("甲") != again)
    }

    @Test
    @Uat("TB-437")
    fun twoEditedIntoOneAreInTheFolderEitherHad() = runBlocking {
        made("家", "工作")
        ClipboardManager.favoriteTo(copy("在家"), "家")
        ClipboardManager.favorite(copy("没有"))
        ClipboardManager.updateText(favoriteId("没有"), "在家")
        val one = filed()
        ClipboardManager.favoriteTo(copy("工作的"), "工作")
        ClipboardManager.updateText(favoriteId("工作的"), "在家")
        assertEquals(mapOf("在家" to "家"), one)
        assertEquals("the edited one's own first", mapOf("在家" to "工作"), filed())
    }

    private fun build(callback: Boolean, file: File) = if (callback) clipboardDatabase(appContext, file.path) else
        Room.databaseBuilder(appContext, ClipboardDatabase::class.java, file.path).build()

    // Room as 0.8.0 had it: the same entity and version, no word of the two tables
    @Test
    fun a080FileOpensAndOneWithFoldersOpensIn080WithEveryFavourite() = runBlocking {
        val file = File(folder.root, CLIPBOARD_DATABASE)
        suspend fun ClipboardDatabase.texts() = clipboardDao().entries(true).map { it.text }
        fun ClipboardDatabase.version() = openHelper.writableDatabase.version
        build(false, file).run {
            for (text in listOf("甲", "乙")) clipboardDao().insert(ClipboardEntry(text = text, favorite = true, timestamp = 1))
            close()
        }
        build(true, file).run {
            assertEquals(setOf("甲", "乙") to 4, texts().toSet() to version())
            val shelf = ClipFolders(clipFolderDao())
            shelf.make("工作", 5)
            shelf.put(clipboardDao().entries(true).first { it.text == "甲" }.id, "工作")
            close()
        }
        build(false, file).run {
            assertEquals(setOf("甲", "乙") to 4, texts().toSet() to version())
            clipboardDao().insert(ClipboardEntry(text = "丙", favorite = true, timestamp = 9))
            close()
        }
        val back = favoritesOf(file)
        assertEquals("the folders still there, back in this version", listOf("工作"), back.folders)
        assertEquals(mapOf("甲" to "工作", "乙" to "", "丙" to ""), back.items.associate { it.text to it.folder })
    }

    @Test
    fun aFavouriteGoneIsForgottenAtTheNextStart() = runBlocking {
        made("工作")
        for (text in listOf("甲", "乙")) ClipboardManager.favoriteTo(copy(text), "工作")
        val (gone, there) = favoriteId("甲") to favoriteId("乙")
        ClipboardManager.closeDatabase()
        val file = appContext.getDatabasePath(CLIPBOARD_DATABASE).path
        fun <T> opened(act: (SQLiteDatabase) -> T) = SQLiteDatabase.openDatabase(file, null, SQLiteDatabase.OPEN_READWRITE).use(act)
        fun ids() = opened { db ->
            db.rawQuery("SELECT id FROM ${ClipFolderDao.FILED}", null).use { c -> buildSet { while (c.moveToNext()) add(c.getInt(0)) } }
        }
        opened { it.execSQL("DELETE FROM ${ClipboardEntry.TABLE_NAME} WHERE id=$gone") }
        assertEquals(setOf(gone, there), ids())
        ClipboardManager.init(appContext)
        settle()
        assertEquals(setOf(there), ids())
    }

    @Test
    fun whatWaitsForARestoreIsReadInBothFormsAndAsBeforeWithNoFolders() {
        val dir = folder.newFolder("databases")
        val file = favoritesToMerge(dir)
        file.writeText("""[{"text":"甲","type":"text/plain","sensitive":true,"timestamp":5}]""")
        val old = favoritesOf(File(dir, CLIPBOARD_DATABASE))
        keepFavoritesToMerge(dir)
        val plain = file.readText()
        keepFavoritesToMerge(dir, KeptFavorites(listOf("工作"), listOf(KeptFavorite("甲", "text/plain", true, 1, "工作"))), dir)
        val foldered = favoritesOf(File(dir, CLIPBOARD_DATABASE))
        val whole = file.readText()
        // the list no list, an item's own no name
        val broken = listOf(whole.replace("[\"工作\"]", "{\"工作\":1}"), whole.replace("\"folder\":\"工作\"", "\"folder\":[\"工作\"]")).map {
            assertTrue(it != whole)
            file.writeText(it)
            favoritesOf(File(dir, CLIPBOARD_DATABASE)).items.map { k -> k.text to k.folder }
        }
        assertRows(
            "0.8.0's list" to { assertEquals(listOf("甲" to ""), old.items.map { it.text to it.folder }) },
            "no folders: the list 0.8.0 reads" to { assertTrue(plain, plain.startsWith("[")) },
            "one of the same text in no folder is in the later one's" to {
                assertEquals(listOf("工作") to listOf(Triple("甲", "工作", 5L)), foldered.folders to foldered.items.map { Triple(it.text, it.folder, it.timestamp) })
            },
            "folders unreadable: no favourite lost" to { assertEquals(List(2) { listOf("甲" to "") }, broken) },
        )
        assertFalse(File(dir, "${file.name}.tmp").exists())
    }

    @Test
    fun aRestoreBringsAThousandFoldersAtMostAndWhatWasInTheRestIsInNone() = runBlocking {
        val dir = folder.newFolder("databases")
        val db = build(true, File(dir, CLIPBOARD_DATABASE))
        ClipFolders(db.clipFolderDao()).make("手机的", 1)
        val items = listOf("在" to "f0", "外" to "f1400").map { (text, of) -> KeptFavorite(text, "text/plain", false, 1, of) }
        keepFavoritesToMerge(dir, KeptFavorites(List(1500) { "f$it" }, items), dir)
        mergeKeptFavorites(db, dir)
        val kept = db.clipFolderDao().run { names() to filed().map { it.folder } }
        val texts = db.clipboardDao().entries(true).map { it.text }.toSet()
        db.close()
        assertEquals(Triple(1000, "手机的", "f998"), Triple(kept.first.size, kept.first.first(), kept.first.last()))
        assertEquals(listOf("f0"), kept.second)
        assertEquals(setOf("在", "外"), texts)
    }

    // a 0.7.1 zip takes the database's place: the phone's folders come back out of the file a backup's do
    @Test
    fun thePhonesOwnFoldersAreNotCutWhenItsDatabaseIsReplaced() = runBlocking {
        val dir = folder.newFolder("databases")
        val file = File(dir, CLIPBOARD_DATABASE)
        build(true, file).run {
            val shelf = ClipFolders(clipFolderDao())
            repeat(1200) { shelf.make("手机$it", 1) }
            shelf.put(clipboardDao().insert(ClipboardEntry(text = "甲", favorite = true, timestamp = 1)).toInt(), "手机1150")
            close()
        }
        // a restore not opened yet: a backup's, and the phone's of another before it
        keepFavoritesToMerge(dir, KeptFavorites(listOf("更早的", "备份的"), own = 1), dir)
        keepFavoritesToMerge(dir)
        keepFavoritesToMerge(dir, KeptFavorites(listOf("后来的")), dir)
        appContext.deleteDatabase(file.path)
        val db = build(true, file)
        mergeKeptFavorites(db, dir)
        val names = db.clipFolderDao().names()
        val filed = db.clipFolderDao().filed().map { it.folder }
        db.close()
        assertEquals("the phone's all, none a backup would add over the most", List(1200) { "手机$it" } + "更早的", names)
        assertEquals(listOf("手机1150"), filed)
    }

    @Test
    fun foldersAloneAreKeptForTheNextOpen() {
        val dir = folder.newFolder("databases")
        keepFavoritesToMerge(dir, KeptFavorites(listOf("工作")), dir)
        assertEquals(listOf("工作"), favoritesOf(File(dir, CLIPBOARD_DATABASE)).folders)
    }
}
