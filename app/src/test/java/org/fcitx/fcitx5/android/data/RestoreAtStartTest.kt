/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 */
package org.fcitx.fcitx5.android.data

import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.core.phoneStorage
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupKind
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupOwn
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupPending
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupPlatform
import org.fcitx.fcitx5.android.host.EngineOptions
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.io.File

@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class RestoreAtStartTest {

    private val app get() = FcitxApplication.getInstance()
    private val files get() = app.filesDir
    private val external get() = app.getExternalFilesDir(null)!!
    private val real = RestoreAtStart.recover
    private var recovered = 0

    // the trash's own thread may be at it
    private fun clear() = listOf(files, external).forEach { v -> v.listFiles { f -> f.name.startsWith(".youmo-") }?.forEach { runCatching { it.deleteRecursively() } } }

    @Before
    fun counted() {
        phoneStorage()
        clear()
        RestoreAtStart.recover = { context, card ->
            recovered++
            real(context, card)
        }
    }

    @After
    fun asItWas() {
        RestoreAtStart.recover = real
        RestoreAtStart.pending = null
        File(files, "host-config").deleteRecursively()
        clear()
    }

    private fun put(volume: File, path: String, text: String = "x") = File(volume, path).apply { parentFile!!.mkdirs() }.writeText(text)

    private fun snapshot(expires: Long) {
        put(files, ".youmo-undo/CURRENT", """{"v":1,"id":"a","expires":$expires}""")
        listOf(files, external).forEach { v -> listOf("a", "b").forEach { put(v, ".youmo-undo/$it/0") } }
    }

    private fun snapshots() = listOf(files, external).map { File(it, ".youmo-undo").list()?.sorted() }

    @Test
    fun aSnapshotIsKeptItsWeekWithoutTheLibrary() {
        val soon = System.currentTimeMillis() + 60_000
        snapshot(soon)
        RestoreAtStart.run(app)
        assertEquals("only the current one's", listOf(listOf("CURRENT", "a"), listOf("a")), snapshots())
        snapshot(1)
        RestoreAtStart.run(app)
        assertEquals("expired", listOf(null, null), snapshots())
        snapshot(soon)
        put(files, ".youmo-undo/DROP")
        RestoreAtStart.run(app)
        assertEquals("dropped", listOf(null, null), snapshots())
        snapshot(soon)
        File(files, ".youmo-undo/CURRENT").delete()
        RestoreAtStart.run(app)
        assertEquals("killed as it was let go of", listOf(null, null), snapshots())
        assertEquals(0, recovered)
    }

    @Test
    fun aCardsStagingAloneIsNobodysButForOneGivenUpUnread() {
        put(external, ".youmo-restore/t/undo/0")
        RestoreAtStart.run(app)
        assertEquals(false to 0, File(external, ".youmo-restore").exists() to recovered)
        put(external, ".youmo-restore/t/undo/0", "the user's")
        put(files, ".youmo-kept/t/journal-copy.json")
        RestoreAtStart.run(app)
        assertEquals(1, recovered)
        assertEquals("the user's", File(external, ".youmo-kept/t/undo/0").readText())
        assertEquals(2, RestoreAtStart.keptAside(app).size)
    }

    @Test
    fun aBackupTheAppWasKilledOverIsDeleted() {
        val left = File(backupsBeingWritten(app), "x").apply { mkdirs() }
        File(left, "backup").writeText("x")
        RestoreAtStart.run(app, external)
        val until = System.currentTimeMillis() + 10_000
        while (left.exists() && System.currentTimeMillis() < until) Thread.sleep(10)
        assertFalse(left.exists())
    }

    @Test
    fun withoutTheLibraryTheAppStartsAndTheJournalWaits() {
        put(files, ".youmo-restore/t/COMMITTED.json")
        RestoreAtStart.recover = { _, _ -> throw UnsatisfiedLinkError("none") }
        RestoreAtStart.run(app)
        assertTrue(RestoreAtStart.committed(app))
        assertNull(RestoreAtStart.pending)
    }

    @Test
    fun aRestoreNotDoneIsDoneAtTheStart() {
        val dirs = UserDataManager.appDirs
        val backup = File(app.cacheDir, "b.youmobackup")
        PhoneBackup(dirs).backups.export(
            UserDataManager.phoneCaps(dirs).let { it.copy(platform = BackupPlatform.IOS, owns = emptyList(), restores = it.restores - BackupKind.ANDROID) },
            BackupOwn(1, null, 1000, """{"v":1,"values":{"PageSize":9}}""", """{"v":1,"enabled":[],"offered":[]}""", emptyList(), emptyList(), emptyList(), emptyList()),
            null, backup.path,
        )
        val conf = File(dirs.config, EngineOptions.PATH)
        conf.deleteRecursively()
        File(conf, "x").mkdirs()
        val pending: BackupPending = UserDataManager.read(backup.inputStream(), dirs).restore()
        assertTrue(pending.stillPending)
        RestoreAtStart.run(app)
        assertEquals("still not written", true, RestoreAtStart.pending?.stillPending)
        conf.deleteRecursively()
        RestoreAtStart.run(app)
        assertNull(RestoreAtStart.pending)
        assertFalse(RestoreAtStart.committed(app))
        assertEquals("9", EngineOptions().apply { load(conf.readText()) }["PageSize"])
    }

    // its places are the next start's though the card is out
    @Test
    fun theHomesAreRemembered() {
        val dirs = RestoreAtStart.dirs(app, external).let {
            UserDataManager.Dirs(it.sharedPrefs, it.dataBases, it.external, it.recentlyUsed, it.engine, File(external, "config"), File(files, "data"), it.theme, layouts = it.layouts, volumes = it.volumes)
        }
        RestoreAtStart.remember(app, dirs)
        val away = RestoreAtStart.dirs(app, null)
        assertEquals(listOf(File(away.external, "config"), File(files, "data"), dirs.theme), listOf(away.config, away.data, away.theme))
        assertEquals(listOf(files, null), away.volumes)
        File(app.noBackupFilesDir, "restore-places").delete()
        assertEquals(File(files, "host-config"), RestoreAtStart.dirs(app, null).config)
        // a home on no volume: the last restore's places are not taken for this one's
        RestoreAtStart.remember(app, dirs)
        RestoreAtStart.remember(app, UserDataManager.Dirs(dirs.sharedPrefs, dirs.dataBases, dirs.external, dirs.recentlyUsed, dirs.engine,
            File(app.cacheDir, "config"), dirs.data, dirs.theme, layouts = dirs.layouts, volumes = dirs.volumes))
        assertEquals(File(files, "host-config"), RestoreAtStart.dirs(app, external).config)
    }
}
