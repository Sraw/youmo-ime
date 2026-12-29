/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene.theme

object SoundFile {
    const val MAX_BYTES = 100 * 1024

    /** Over all of a theme's files: a player keeps them decoded for as long as the theme is used. */
    const val MAX_FILES = 64
    const val MAX_DECODED = 8L shl 20

    enum class Format { OGG, WAV, MP3 }

    data class Info(val format: Format, val channels: Int, val rate: Int, val ms: Int) {
        /** Its bytes as a player keeps it, in 16-bit samples. */
        val decoded: Long get() = rate.toLong() * ms / MS_PER_S * channels * 2
    }

    /** What a theme's sound files are too much of together. */
    enum class Over { FILES, DECODED }

    fun over(files: List<Info>): Over? = when {
        files.size > MAX_FILES -> Over.FILES
        files.sumOf { it.decoded } > MAX_DECODED -> Over.DECODED
        else -> null
    }

    private const val MS_PER_S = 1000
}
