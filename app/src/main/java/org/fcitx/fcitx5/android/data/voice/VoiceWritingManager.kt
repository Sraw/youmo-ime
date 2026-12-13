/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.voice

import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.core.EngineNotices
import org.fcitx.fcitx5.android.core.HostConfigDir
import org.fcitx.fcitx5.android.engine.platform.jvm.replaceFile
import org.fcitx.fcitx5.android.host.ConfigHome
import org.fcitx.fcitx5.android.input.voice.VoiceWriting
import org.fcitx.fcitx5.android.utils.appContext
import timber.log.Timber
import java.io.File
import java.io.IOException

/** 语音写法's own rules in fcitx's data, beside 常用词' (so a backup has them); the settings page alone writes them. */
object VoiceWritingManager {

    const val FILE = "voice/writing.txt"

    class Newer : IOException("voice writing: written by a later version, not saved over")

    private fun file() = File(HostConfigDir.inUse(ConfigHome.DATA).dir, FILE)

    // none while fcitx's data is not settled: what was saved then would be lost at the next start
    private fun fileToSave(): File {
        val home = HostConfigDir.inUse(ConfigHome.DATA)
        if (!home.writable) throw IOException(appContext.getString(R.string.user_data_not_settled))
        return File(home.dir, FILE)
    }

    private val NONE = VoiceWriting.Read(emptyList())

    /** Waits for a [write] under way. */
    @Synchronized
    fun load(from: File = file()): VoiceWriting.Read = if (from.isFile) VoiceWriting.parse(from.readText()) else NONE

    /** Whole or not at all; [unread] after the rules, as the file had them. */
    @Synchronized
    fun write(rules: List<VoiceWriting.Rule>, unread: List<String> = emptyList(), to: File? = null) {
        val target = to ?: fileToSave()
        // this build reads none of it, and would write it all away
        if (load(target).newer) throw Newer()
        target.parentFile?.mkdirs()
        // on both sides of the rename: a read between the two is read again after it, the file's time alone may not tell
        writes++
        replaceFile(target, File(target.path + ".new")) { it.writeText(VoiceWriting.format(rules, unread)) }
        writes++
    }

    // two saves within the file time's grain, of one length, would look unchanged by the file alone
    @Volatile
    private var writes = 0

    private data class Stamp(val writes: Int, val modified: Long, val length: Long)

    private class Read(val stamp: Stamp?, val rules: List<VoiceWriting.Rule>)

    @Volatile
    private var last: Read? = null

    /** A talk's: [units] (单位写成符号) and the rules as the file has them now, reread only once it changed. */
    fun writing(units: Boolean): VoiceWriting {
        val rules = rules()
        return if (!units && rules.isEmpty()) VoiceWriting.NONE else VoiceWriting(units, rules)
    }

    /** The user's rules as the file has them now (a voice talk's, which writes with them in Rust). */
    fun rules(): List<VoiceWriting.Rule> = try {
        own()
    } catch (e: IOException) {
        Timber.w(e, "voice writing")
        EngineNotices.failedOnce(R.string.voice_writing_unreadable)
        emptyList()
    }

    private fun own(): List<VoiceWriting.Rule> {
        val file = file()
        val stamp = if (file.isFile) Stamp(writes, file.lastModified(), file.length()) else null
        last?.takeIf { it.stamp == stamp }?.let { return it.rules }
        val read = if (stamp == null) NONE else load(file)
        // the rest of the file still goes; said once a process, as it stays so till the page is opened
        when {
            read.newer -> EngineNotices.failedOnce(R.string.voice_writing_newer)
            read.skipped.isNotEmpty() -> {
                Timber.w("voice writing: %d lines do not read", read.skipped.size)
                EngineNotices.failedOnce(R.string.voice_writing_unread, read.skipped.size)
            }
        }
        last = Read(stamp, read.rules)
        return read.rules
    }
}
