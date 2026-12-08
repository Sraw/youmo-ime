/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 */
package org.fcitx.fcitx5.android.backup

import org.junit.Assert.assertEquals
import org.junit.Test

/** The old restore's rules by their numbers in the backup's design; those not here (1-5, 10's copy aside, 11, 13) are UserDataManager's. */
class RestorePlanTest {

    private val plan = RestorePlan("clbdb", listOf("pinyin/customphrase", "data/quickphrase.d"), "punctuation/punc.mb.")

    private fun backup(vararg files: String, dirs: Set<String> = emptySet(), packs: Map<String, String> = emptyMap()) =
        RestorePlan.Contents(files.associateWith { "old/$it" }, dirs, packs)

    /** `+` put, `-` taken away. */
    private fun steps(backup: RestorePlan.Contents, vararg phone: Pair<String, List<String>>) =
        plan.steps(backup) { phone.toMap()[it].orEmpty() }.map { (if (it.src == null) "-" else "+") + "${it.root}:${it.rel}" }.toSet()

    @Test
    fun rule3And7OnlyTheRestoresOwnFavouritesAndMarkerAreTheClipboards() = assertEquals(
        setOf("+databases:other"),
        steps(backup("databases/favorites-to-merge.json", "databases/favorites-to-merge.json.tmp", "databases/clbdb.imported", "databases/other")),
    )

    @Test
    fun rule6SettingsAndDatabasesAreLaidOverThePhones() = assertEquals(
        setOf("+shared_prefs:a.xml", "+databases:b", "+recently_used:symbol", "+external:x/y"),
        steps(
            backup("shared_prefs/a.xml", "databases/b", "recently_used/symbol", "external/x/y", "metadata.json"),
            "shared_prefs" to listOf("a.xml", "mine.xml"), "databases" to listOf("b", "mine"), "external" to listOf("z"),
        ),
    )

    @Test
    fun rule7AReplacedDatabasesJournalsGoUnlessTheBackupBringsThem() = assertEquals(
        setOf("+databases:clbdb", "+databases:clbdb-wal", "-databases:clbdb-journal", "-databases:clbdb-shm"),
        steps(
            backup("databases/clbdb", "databases/clbdb-wal"),
            "databases" to listOf("clbdb", "clbdb-wal", "clbdb-shm", "clbdb-journal", "mine-wal"),
        ),
    )

    @Test
    fun rule8APackIsReplacedWhole() = assertEquals(
        setOf("+themes:mint", "+external/theme:made.json"),
        steps(backup("external/theme/made.json", packs = mapOf("mint" to "old/mint")), "external/theme" to listOf("v4/mint/a.png", "v4/mine/theme.xml")),
    )

    @Test
    fun rule9WhatTheBackupLacksOfConfigsAndTheUsersTextsGoes() {
        val phone = arrayOf(
            "external/config" to listOf("conf/a.conf", "conf/b.conf", ".hidden/c"),
            "external/data" to listOf("pinyin/customphrase", "data/quickphrase.d/x.mb", "pinyin/dictionaries/d.txt", "punctuation/punc.mb.zh_CN"),
        )
        val punctuation = "-external/data:punctuation/punc.mb.zh_CN"
        assertEquals(
            setOf("+external/config:conf/a.conf", "-external/config:conf/b.conf", "-external/data:pinyin/customphrase", "-external/data:data/quickphrase.d/x.mb", punctuation),
            steps(backup("external/config/conf/a.conf", "external/data/punctuation/punc.mb.zh_TW", dirs = setOf("external/config")), *phone),
        )
        assertEquals("no configs in it: nothing emptied", setOf(punctuation), steps(backup(), *phone))
    }

    @Test
    fun rule12TheLearningIsMergedThePhonesOwnKeptHalfWrittenFilesDropped() {
        val backup = backup(
            "learning.fxlb", "engine/learn.log", "engine/words.en.blocked", "engine/pinyin.user", "engine/learn.converted", "engine/backups/1.fxlb",
            "engine/learn.restore/1/x", "engine/learn.log.unreadable", "engine/notes",
        )
        assertEquals(setOf("+engine:notes", "-engine:learn.log.compacting"), steps(backup, "engine" to listOf("learn.log", "learn.log.compacting", "mine")))
        assertEquals(setOf("learning.fxlb", "learn.log", "words.en.blocked", "pinyin.user"), plan.stash(backup).keys)
    }

    // the step that puts the file moves the directory away whole: one within it could not be told done from not
    @Test
    fun aFileOfTheBackupsTakesAPhonesDirectoryWhole() = assertEquals(
        setOf("+external/config:conf"),
        steps(backup("external/config/conf", dirs = setOf("external/config")), "external/config" to listOf("conf/a.conf", "conf/d/b.conf")),
    )
}
