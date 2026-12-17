/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.data

import org.fcitx.fcitx5.android.engine.rs.TestFiles
import java.io.File

private val loaded by lazy {
    val file = File.createTempFile("charlevels", ".data").apply { deleteOnExit() }
    file.writeBytes(EngineTestData.bytes(EngineTestData.CHAR_LEVELS))
    CharLevels.load(TestFiles.region(file))
}

val TestCharLevels.levels: CharLevels get() = loaded
