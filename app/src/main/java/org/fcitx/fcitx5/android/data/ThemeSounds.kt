/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data

import android.media.AudioAttributes
import android.media.SoundPool
import android.os.Handler
import android.os.HandlerThread
import android.os.Trace
import androidx.annotation.VisibleForTesting
import org.fcitx.fcitx5.android.BuildConfig
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.scene.Parsed
import org.fcitx.fcitx5.android.scene.theme.SoundFile
import org.fcitx.fcitx5.android.scene.theme.SoundKey
import timber.log.Timber
import java.io.File
import org.fcitx.fcitx5.android.engine.rs.Answer
import org.fcitx.fcitx5.android.engine.rs.SceneFiles

/**
 * Played by a [SoundPool] on [handler]'s thread: Android 10's `SoundPool.play` runs on its caller and may create an
 * AudioTrack there (a binder call). The pool is made, loaded and played on that thread alone; the main thread reads
 * [loaded] and posts. A new pool per [use] change; a load for an outdated pool is dropped. Each file is loaded once and
 * rechecked by [SoundFile] (a restored pack was never imported); one not loaded plays the system click.
 */
class ThemeSounds(private val handler: Handler) {

    /** A theme's files: by class, and those of single keys. */
    class Files(val classes: Map<SoundKey, String>, val own: Set<String> = emptySet())

    /** The theme's identity and its files; null: none wanted. */
    private var wanted: Pair<Any, Files>? = null

    /** Main thread. */
    var given: Set<SoundKey> = emptySet()
        private set

    // counted per [use]/[release] (main thread): a pool built for an earlier ask is not the one wanted now
    @Volatile
    private var asked = 0

    /** Written whole on the sound thread alone. */
    private class Ready(val asked: Int, val ids: Map<String, Int>, files: Files) {
        val classes = files.classes.filterValues { it in ids }
    }

    // read once by each reader: what it reads is one pool's
    @Volatile
    private var ready = Ready(0, emptyMap(), NONE)

    // the sound thread's alone
    private var pool: SoundPool? = null

    @VisibleForTesting
    internal val currentPool: SoundPool? get() = pool
    private val pending = HashMap<Int, String>()

    val loaded: Set<SoundKey> get() = current()?.classes?.keys.orEmpty()

    /** Whether [file], a single key's own, is loaded; null where it is none of the theme's wanted. */
    fun hasOwn(file: String): Boolean? = wanted?.second?.own?.takeIf { file in it }?.let { current()?.ids?.containsKey(file) == true }

    // null where the rebuild for the current ask has not run yet
    private fun current(): Ready? = ready.takeIf { it.asked == asked }

    /** [identity]: a theme's file and stamp, so a reimport differs; null none. The same as before changes nothing. */
    fun use(identity: Any?, files: () -> Files) {
        val now = wanted
        if (identity == null) {
            if (now != null) drop()
            return
        }
        if (now != null && now.first == identity) return
        val sounds = files()
        wanted = identity to sounds
        given = sounds.classes.keys
        ask(sounds)
    }

    /** False where not loaded (the caller plays the system's). */
    fun play(key: SoundKey, volume: Float): Boolean = play(current()?.classes?.get(key), volume)

    /** [file]: one of [Files.own]. */
    fun play(file: String?, volume: Float): Boolean {
        val of = current() ?: return false
        val id = of.ids[file] ?: return false
        handler.post {
            // a pool made or asked for since: its samples are others
            if (ready.asked != of.asked || asked != of.asked) return@post
            if (BuildConfig.DEBUG) Timber.d("theme sound played ${file?.substringAfterLast('/')}")
            Trace.beginSection("SoundPool.play")
            try {
                pool?.play(id, volume, volume, 1, 0, 1f)
            } finally {
                Trace.endSection()
            }
        }
        return true
    }

    /** The service destroyed: the next [use] makes one again. */
    fun release() = drop()

    private fun drop() {
        wanted = null
        given = emptySet()
        ask(NONE)
    }

    // nothing is [loaded] until it is built
    private fun ask(sounds: Files) {
        val n = ++asked
        handler.post { rebuild(n, sounds) }
    }

    private fun rebuild(n: Int, sounds: Files) {
        pool?.release()
        pool = null
        pending.clear()
        ready = Ready(n, emptyMap(), NONE)
        val files = (sounds.classes.values + sounds.own).distinct()
        if (files.isEmpty()) return
        val p = SoundPool.Builder()
            .setMaxStreams(MAX_STREAMS)
            .setAudioAttributes(
                AudioAttributes.Builder()
                    .setUsage(AudioAttributes.USAGE_ASSISTANCE_SONIFICATION)
                    .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
                    .build(),
            )
            .build()
        pool = p
        // runs on this thread: the pool was made on its looper
        p.setOnLoadCompleteListener { from, id, status ->
            if (from !== pool) return@setOnLoadCompleteListener
            val file = pending.remove(id) ?: return@setOnLoadCompleteListener
            if (BuildConfig.DEBUG) {
                val whose = sounds.classes.filterValues { it == file }.keys.map { it.word } + listOfNotNull("own".takeIf { file in sounds.own })
                Timber.d("theme sound ${whose.joinToString("+")} ${file.substringAfterLast('.')} status=$status ${file.substringAfterLast('/')}")
            }
            if (status == 0) ready = Ready(n, ready.ids + (file to id), sounds) else Timber.w("Theme sound $file did not load: status $status")
        }
        val taken = ArrayList<SoundFile.Info>()
        for (path in files) {
            val info = checked(path) ?: continue
            val over = SoundFile.over(taken + info)
            if (over == null) {
                taken += info
                pending[p.load(path, 1)] = path
            } else Timber.w("Theme sound $path not loaded: $over")
        }
    }

    // present, within a sound's size limit (checked before reading), and a sound
    private fun checked(path: String): SoundFile.Info? {
        val f = File(path)
        val read = when {
            !f.isFile -> Parsed.Failed(0, "missing")
            f.length() > SoundFile.MAX_BYTES -> Parsed.Failed(0, "over ${SoundFile.MAX_BYTES} bytes")
            // gone or replaced since (theme deleted or reimported): unreadable, not a crash
            else -> runCatching { f.readBytes() }.fold({ bytes ->
                when (val a = SceneFiles.soundRead(f.name, bytes)) {
                    is Answer.Of -> a.value
                    is Answer.Broken -> Parsed.Failed(0, a.why)
                    Answer.NoLibrary -> Parsed.Failed(0, "the engine library is not loaded")
                }
            }, { Parsed.Failed(0, "unreadable: ${it.message}") })
        }
        if (read is Parsed.Failed) Timber.w("Theme sound $path not loaded: ${read.problems.firstOrNull()?.message}")
        return (read as? Parsed.Ok)?.value
    }

    companion object {
        private const val MAX_STREAMS = 4
        private val NONE = Files(emptyMap())

        /** Its thread lives as long as the process. */
        val shared: ThemeSounds by lazy {
            val thread = HandlerThread("theme-sounds").apply { start() }
            ThemeSounds(Handler(thread.looper))
        }

        /** Wants the selected theme's sounds where 按键音音色 follows the theme; cheap when unchanged, called per press. */
        fun sync(wanted: Boolean) {
            val pack = (ThemeManager.activeTheme as? Theme.Pack)?.takeIf { wanted }
            shared.use(pack?.let { Triple(it.file, it.dir, it.stamp) }) {
                pack?.drawn?.let { d -> Files(d.sounds, d.keySounds.mapTo(LinkedHashSet()) { it.file }) } ?: NONE
            }
        }
    }
}
