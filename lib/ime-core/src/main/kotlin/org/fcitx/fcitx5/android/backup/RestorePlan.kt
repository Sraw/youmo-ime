/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 */
package org.fcitx.fcitx5.android.backup

import org.fcitx.fcitx5.android.engine.english.EnglishBlocks
import org.fcitx.fcitx5.android.engine.learn.LearnLog
import org.fcitx.fcitx5.android.engine.learn.backup.Backups
import org.fcitx.fcitx5.android.engine.learn.backup.RestoreStash
import org.fcitx.fcitx5.android.engine.runtime.Engines
import org.fcitx.fcitx5.android.engine.store.RecordStore
import org.fcitx.fcitx5.android.engine.user.WordLists

/**
 * What a restore by Android's rules, 0.7.1's, does to the phone's files, as steps for youmo-backup's journal. Paths are
 * `/`-separated. [clipboard]: the clipboard database's name; [followed]: the user's own texts under data/;
 * [punctuation]: how an edited punctuation table's path under data/ begins.
 */
class RestorePlan(private val clipboard: String, private val followed: List<String>, private val punctuation: String) {

    /** [src] put at [rel] under the phone's [root]; null: what is there taken away. */
    data class Step(val src: String?, val root: String, val rel: String)

    /**
     * A backup by its paths in a 0.7.1 one. [files]: each with where it now is; [dirs]: its directories, without which a
     * file it lacks is not one the user deleted; [packs]: each theme pack's name with its directory, none of their files
     * in [files].
     */
    class Contents(val files: Map<String, String>, val dirs: Set<String>, val packs: Map<String, String>) {
        fun has(path: String) = path in files || path in dirs

        /** Of [root], by their paths under it; a root within another has its own. */
        fun under(root: String): Map<String, String> = files.filterKeys { rootOf(it) == root }.mapKeys { it.key.removePrefix("$root/") }
    }

    /** @param phone the files there now under a root */
    fun steps(backup: Contents, phone: (root: String) -> Collection<String>): List<Step> = buildList {
        for (root in listOf(PREFS, EXTERNAL, CONFIG, THEME, RECENTLY_USED)) putAll(root, backup.under(root))
        databases(backup, phone(DATABASES))
        // a pack is whole: the backup's replaces the phone's of its name, never merged
        backup.packs.forEach { (name, src) -> add(Step(src, PACKS, name)) }
        putAll(DATA, backup.under(DATA).filterKeys { !it.startsWith(punctuation) })
        phone(DATA).filter { it.startsWith(punctuation) && '/' !in it.removePrefix(punctuation) }.forEach { add(Step(null, DATA, it)) }
        absent(backup, phone)
        engine(backup, phone(ENGINE))
    }.distinctBy { it.root to it.rel }.let(::outermost)

    // a file of the backup's where the phone has a directory takes all of it away
    private fun outermost(steps: List<Step>): List<Step> {
        val put = steps.filter { it.src != null }.map { it.root to it.rel }.toSet()
        fun within(s: Step) = generateSequence(s.rel.substringBeforeLast('/', "")) { it.substringBeforeLast('/', "") }
            .takeWhile { it.isNotEmpty() }.any { s.root to it in put }
        return steps.filter { it.src != null || !within(it) }
    }

    private fun MutableList<Step>.putAll(root: String, files: Map<String, String>) = files.forEach { (rel, src) -> add(Step(src, root, rel)) }

    private fun MutableList<Step>.databases(backup: Contents, phone: Collection<String>) {
        val files = backup.under(DATABASES).filterKeys { it.substringBefore('/') !in ownDatabaseFiles }
        putAll(DATABASES, files)
        // a replaced database's journal would be played over the new one
        val replaced = files.keys.map { it.substringBefore('/') }.toSet()
        phone.filter { it !in files && JOURNALS.any { end -> it.endsWith(end) && it.removeSuffix(end) in replaced } }
            .forEach { add(Step(null, DATABASES, it)) }
    }

    // only this restore's: a favourites file or a marker the backup brings is not
    private val ownDatabaseFiles = setOf(FAVORITES, "$FAVORITES.tmp", clipboard + IMPORTED)

    /**
     * Settings and the user's texts follow the backup, so what it lacks is taken away; collections merge. fcitx writes only
     * what is set: a config the backup lacks was at its defaults.
     */
    private fun MutableList<Step>.absent(backup: Contents, phone: (String) -> Collection<String>) {
        if (CONFIG !in backup.dirs) return
        fun lacks(root: String, rel: String) = rel.split('/').none { it.startsWith(".") } && !backup.has("$root/$rel")
        phone(CONFIG).filter { lacks(CONFIG, it) }.forEach { add(Step(null, CONFIG, it)) }
        phone(DATA).filter { rel -> followed.any { rel == it || rel.startsWith("$it/") } && lacks(DATA, rel) }.forEach { add(Step(null, DATA, it)) }
    }

    private fun MutableList<Step>.engine(backup: Contents, phone: Collection<String>) {
        putAll(ENGINE, backup.under(ENGINE).filterKeys { path -> !isPhones(path) && !isStashed(path) })
        // half-written by a compaction stopped with fcitx
        phone.filter { it.endsWith(".compacting") && it.substringBefore('/') !in OWN_DIRS }.forEach { add(Step(null, ENGINE, it)) }
    }

    /** What the engine merges at its next start, by name with where it is. */
    fun stash(backup: Contents): Map<String, String> =
        backup.under(ENGINE).filterKeys(::isStashed) + listOfNotNull(backup.files[RestoreStash.BACKUP]?.let { RestoreStash.BACKUP to it })

    companion object {
        const val PREFS = "shared_prefs"
        const val DATABASES = "databases"
        const val RECENTLY_USED = "recently_used"
        const val ENGINE = "engine"
        const val LAYOUTS = "layouts"
        const val EXTERNAL = "external"
        const val CONFIG = "external/config"
        const val DATA = "external/data"
        const val THEME = "external/theme"

        /** youmo-backup's name for the theme packs' directory; the phone's alone. */
        const val PACKS = "themes"

        const val FAVORITES = "favorites-to-merge.json"

        /** After a database's name: the file is a backup's. */
        const val IMPORTED = ".imported"

        val JOURNALS = listOf("-journal", "-wal", "-shm")

        private val ROOTS = listOf(CONFIG, DATA, THEME, EXTERNAL, PREFS, DATABASES, RECENTLY_USED, ENGINE, LAYOUTS)

        private fun rootOf(path: String) = ROOTS.firstOrNull { path.startsWith("$it/") }

        /** Includes 0.4's mark beside a table's. */
        fun isOldLog(path: String) = '/' !in path && (path.endsWith(".user") || path.endsWith(".user.told"))

        /** .unreadable, .unreadable.1... (the engine's rule). */
        fun isKeptAside(path: String) = '/' !in path && RecordStore.isAside(LearnLog.FILE, path)

        const val OLD_MARKER = "learn.converted"
        const val OLD_PINS_MOVED = "learn.pins-moved"

        // kept over a backup's, which is merged into them
        private val PHONES = setOf(
            LearnLog.FILE, OLD_MARKER, "$OLD_MARKER.new",
            OLD_PINS_MOVED, WordLists.ADDED, WordLists.BLOCKED, WordLists.ALWAYS, EnglishBlocks.FILE, "pinyin.user", Engines.TABLE_LOGS_READ,
        )

        // with the mark that its old logs are read
        private val STASHED = setOf(LearnLog.FILE, WordLists.ADDED, WordLists.BLOCKED, WordLists.ALWAYS, EnglishBlocks.FILE, Engines.TABLE_LOGS_READ)

        /** The phone's alone, neither exported nor restored. */
        val OWN_DIRS = setOf(Backups.DIR, RestoreStash.DIR, RestoreStash.UNREADABLE)

        private fun isStashed(path: String) = path in STASHED || isOldLog(path)

        private fun isPhones(path: String) = path.substringBefore('/').let { it in PHONES || it in OWN_DIRS || isKeptAside(it) }
    }
}
