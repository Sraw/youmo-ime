/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.scene.look.ThemeLookFile

/** A 3.0 theme's values as bytes and back, no library asked: what one passed in a parcel is. */
object LookBytes {
    fun write(file: ThemeLookFile): ByteArray = FileOut().apply { look(file) }.bytes()

    fun read(bytes: ByteArray): ThemeLookFile = FileIn(byteArrayOf(FileIn.FORMAT.toByte()) + bytes).look()
}
