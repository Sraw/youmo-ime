/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.engine.rs.ffi.BackupBuiltIn
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupCaps
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupFailure
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupFavorite
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupKind
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupLacks
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupLocal
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupOwn
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupPending
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupPlatform
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupRoom
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupRoot
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupRoots
import org.fcitx.fcitx5.android.engine.rs.ffi.Backups
import org.fcitx.fcitx5.android.engine.rs.ffi.use
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File

/** The turn of `lib/engine-rs/ffi-ohos/tests/backup.rs` and `ios/tools/backup-test.swift`, through Kotlin's binding. */
class RustBackupsTest {

    @get:Rule
    val dir = TemporaryFolder()

    private val sample = File(System.getProperty("backup.sample")!!)
    private val empty = """{"v":1,"values":{}}"""
    private val ims = """{"v":1,"enabled":[],"offered":["pinyin","en"]}"""

    /** The same turn by the backup crate's own calls: what this binding is held to. */
    private fun again(platform: String, phone: File, out: File) {
        val p = ProcessBuilder(System.getProperty("backup.cli"), "again", platform, sample.path, phone.path, out.path)
            .redirectErrorStream(true).start()
        val said = p.inputStream.bufferedReader().readText()
        assertEquals(said, 0, p.waitFor())
    }

    private fun roots(phone: File): BackupRoots {
        fun root(name: String) = BackupRoot(File(phone, name).apply { mkdirs() }.path, 0u)
        return BackupRoots(root("engine"), root("host-data"), root("host-config"), root("themes"), root("layouts"),
            emptyList(), listOf(phone.path))
    }

    private fun caps(platform: BackupPlatform, phone: File): BackupCaps {
        val android = platform == BackupPlatform.ANDROID
        val owns = listOf(BackupKind.CUSTOM_PHRASE, BackupKind.COMMON_WORDS, BackupKind.RARE_CHARS, BackupKind.VOICE_WRITING,
            BackupKind.QUICK_PHRASE, BackupKind.FCITX_CONFIG).filter { it != BackupKind.VOICE_WRITING || platform != BackupPlatform.IOS }
        val restores = BackupKind.entries.filter {
            when (it) {
                BackupKind.FAVORITES, BackupKind.ANDROID -> android
                else -> true
            }
        }
        fun builtIn(id: String, light: Boolean = true) = BackupBuiltIn(id, id, light, true)
        val themes = listOf(builtIn("pixel"), builtIn("material"), builtIn("amoled-black", false)) +
            if (android) listOf(builtIn("monet")) else emptyList()
        return BackupCaps(platform, "0.7.2", restores, owns, themes, listOf("pinyin", "en"),
            listOf(BackupRoom(phone.path, 1L shl 40, 0u)))
    }

    /** The platform's steps done; its settings and input methods after them. */
    private fun finish(backups: Backups, committed: BackupPending, before: BackupLocal): BackupLocal {
        var pending = committed
        var now = before
        while (pending.steps.isNotEmpty()) {
            val step = pending.steps.first()
            assertTrue(step, backups.platformStepBegins(pending.turn, step))
            when (step) {
                "settings" -> now = now.copy(settingsJson = pending.settingsJson!!)
                "input-methods" -> now = now.copy(inputMethodsJson = pending.inputMethodsJson!!)
            }
            pending = backups.platformStepDone(pending.turn, step)
        }
        assertFalse("$pending", pending.stillPending)
        return now
    }

    @Test
    fun `killed before the platform's steps a restore is done at the next start and written again`() {
        for (platform in BackupPlatform.entries) {
            val name = if (platform == BackupPlatform.MAC) "macos" else platform.name.lowercase()
            val here = dir.newFolder(name)
            val phone = File(here, "phone")
            val theirs = File(here, "theirs.zip")
            val ours = File(here, "ours.zip")
            again(name, File(here, "their-phone"), theirs)
            val before = BackupLocal(empty, ims)

            Backups(roots(phone), "first").use { first ->
                val preview = first.inspect(sample.path, caps(platform, phone), "owner")
                assertEquals(Triple("android", 7L, false), Triple(preview.platform, preview.created, preview.androidSame))
                val staged = File(first.tokenDirs("owner").single()!!, "staging/clipboard/favorites.json")
                assertEquals(platform == BackupPlatform.ANDROID, staged.exists())
                first.heartbeat("owner")
                first.prepare("owner", before, emptyList())
                // killed here: what it answers is lost
                first.commit("owner")
            }

            Backups(roots(phone), "second").use { backups ->
                val pending = backups.recover()
                assertTrue("$pending", pending.stillPending)
                assertEquals(listOf("settings", "input-methods"), pending.steps)
                val now = finish(backups, pending, before)

                // what the engine would merge into none of its own
                val engine = File(phone, "engine")
                val stashes = File(engine, "learn.restore")
                val stash = stashes.listFiles()!!.single()
                val learning = File(stash, "learning.fxlb").readBytes()
                assertTrue(File(stash, "words.en.blocked").renameTo(File(engine, "words.en.blocked")))
                stashes.deleteRecursively()
                val favorites = if (platform == BackupPlatform.ANDROID) listOf(BackupFavorite("收藏", 1, false, "")) else emptyList()
                val own = BackupOwn(1, null, 7, now.settingsJson, now.inputMethodsJson, favorites, emptyList(), emptyList(), emptyList())
                assertEquals(emptyList<BackupLacks>(), backups.export(caps(platform, phone), own, learning, ours.path).lacks)
                assertArrayEquals(name, theirs.readBytes(), ours.readBytes())

                assertNotNull(backups.undoInfo())
                assertEquals(empty, finish(backups, backups.undo("undo", now), now).settingsJson)
                assertNull(backups.undoInfo())
                assertFalse(File(phone, "host-data/pinyin/customphrase").exists())
            }
        }
    }

    @Test
    fun `a refusal is told by its name`() {
        val phone = dir.newFolder("phone")
        val bad = dir.newFile("bad.zip").apply { writeText("no backup") }
        val caps = caps(BackupPlatform.ANDROID, phone)
        Backups(roots(phone), "launch").use { app ->
            assertThrows(BackupFailure.NotABackup::class.java) { app.inspect(bad.path, caps, "owner") }
        }
        Backups(roots(phone), null).use { keyboard ->
            assertThrows(BackupFailure.Invalid::class.java) { keyboard.inspect(bad.path, caps, "owner") }
            assertFalse(keyboard.recover().stillPending)
        }
    }
}
