/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2023 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.theme

import android.os.Parcel
import kotlinx.parcelize.Parceler
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.engine.rs.Answer
import org.fcitx.fcitx5.android.engine.rs.LookBytes
import org.fcitx.fcitx5.android.engine.rs.LookRaised
import org.fcitx.fcitx5.android.engine.rs.SceneFiles
import org.fcitx.fcitx5.android.scene.look.ThemeLook
import org.fcitx.fcitx5.android.scene.look.ThemeLookFile
import org.fcitx.fcitx5.android.utils.appContext
import timber.log.Timber
import java.io.IOException
import org.fcitx.fcitx5.android.core.EngineNotLoaded

/** A user theme's json, written as 3.0 and read of any version by the scene engine ([SceneFiles]). */
object CustomThemeSerializer {

    fun write(theme: Theme.Custom): String = when (val a = SceneFiles.lookSaved(ThemeLookFile(theme.name, theme.isDark, theme.look))) {
        is Answer.Of -> a.value
        is Answer.Broken -> throw IOException("theme ${theme.name} not written: ${a.why}")
        Answer.NoLibrary -> throw EngineNotLoaded()
    }

    /** And whether it was of an older version. An import's limits refuse too many keys of their own (ThemeAssetLimits), in the user's words. */
    fun read(text: String): Pair<Theme.Custom, Boolean> = when (val a = SceneFiles.lookRaised(text)) {
        is Answer.Of -> when (val raised = a.value) {
            is LookRaised.Done -> raised.file.let { Theme.Custom(it.name, it.dark, it.look) } to raised.older
            is LookRaised.UnknownVersion -> throw UnknownVersion(raised.version, knownVersions)
            // no line: what was read is the file rewritten on one line
            is LookRaised.Not -> throw Unreadable(raised.problems.joinToString("; "))
            LookRaised.NotJson -> throw Unreadable("not JSON")
        }
        is Answer.Broken -> throw Unreadable(a.why)
        Answer.NoLibrary -> throw EngineNotLoaded()
    }

    /** [detail] is English, for the log: the user is told only that the file is none that reads. */
    class Unreadable(detail: String) : IllegalStateException(detail) {
        init {
            Timber.w("theme json not read: $detail")
        }

        override fun getLocalizedMessage(): String = runCatching { appContext.getString(R.string.exception_theme_unreadable) }.getOrDefault(message.orEmpty())
    }

    /** The localized message is read only on demand, so a JVM test needs no app. */
    class UnknownVersion(val version: String, known: List<String>) :
        IllegalStateException("$version is not in known versions: $known") {
        override fun getLocalizedMessage(): String =
            runCatching { appContext.getString(R.string.exception_theme_version, version) }.getOrDefault(message.orEmpty())
    }

    internal const val CURRENT_VERSION = "3.0"

    internal val knownVersions = listOf(CURRENT_VERSION, "2.1", "2.0", "1.0")
}

internal object ThemeLookParceler : Parceler<ThemeLook> {
    override fun create(parcel: Parcel): ThemeLook = LookBytes.read(parcel.createByteArray()!!).look

    override fun ThemeLook.write(parcel: Parcel, flags: Int) = parcel.writeByteArray(LookBytes.write(ThemeLookFile("", false, this)))
}
