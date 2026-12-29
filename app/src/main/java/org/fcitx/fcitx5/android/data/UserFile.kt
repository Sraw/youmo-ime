/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data

import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.core.HostConfigDir
import org.fcitx.fcitx5.android.engine.platform.jvm.replaceFile
import org.fcitx.fcitx5.android.host.ConfigHome
import org.fcitx.fcitx5.android.utils.appContext
import java.io.File
import java.io.IOException

/** What the user wrote, a file or a directory at [path] in fcitx's data: the app's own once an older build's is moved in. */
class UserFile(private val path: String) {
    fun inUse() = File(HostConfigDir.inUse(ConfigHome.DATA).dir, path)

    /** @throws IOException while fcitx's data is not settled: a save then would be lost at the next start */
    fun toSave(): File {
        val home = HostConfigDir.inUse(ConfigHome.DATA)
        if (!home.writable) throw IOException(appContext.getString(R.string.user_data_not_settled))
        return File(home.dir, path)
    }

    companion object {
        /** Whole or not at all. */
        fun replace(target: File, text: String) {
            target.parentFile?.mkdirs()
            replaceFile(target, File(target.path + ".new")) { it.writeText(text) }
        }
    }
}
