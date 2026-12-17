/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.data

/** The small data the tests type on; lib/engine-rs/dict/src/kotlin_fixtures.rs makes it and has each one's words. */
object EngineTestData {
    const val WORDS = "words"
    const val NI = "ni"
    const val XI = "xi"
    const val TRAD = "trad"
    const val ENGLISH = "english"
    const val CHAR_LEVELS = "charlevels"

    fun bytes(name: String): ByteArray =
        checkNotNull(javaClass.getResourceAsStream("/engine-data/$name.data")) { name }.use { it.readBytes() }
}
