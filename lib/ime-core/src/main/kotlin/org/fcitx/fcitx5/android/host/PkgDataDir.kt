/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.host

import java.io.File

/** fcitx's PkgData: the user's (`files/data`) first, then the app's. Paths relative, `/`-separated. */
interface PkgDataDir {
    fun read(path: String): ByteArray?

    /** Null or empty when there are none. */
    fun list(dir: String): Collection<String>?
}

class FilePkgDataDir(private val root: File) : PkgDataDir {
    override fun read(path: String): ByteArray? = File(root, path).takeIf { it.isFile }?.readBytes()

    override fun list(dir: String): Collection<String>? =
        File(root, dir).listFiles()?.filter { it.isFile }?.map { it.name }
}
