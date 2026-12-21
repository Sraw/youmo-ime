/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

// uniffi.toml's Utf16: the engine's UTF-16 units as little-endian bytes, lone surrogates kept. By hand, not through
// ByteBuffer.asCharBuffer(): ART copies such a view a char per virtual call, with several objects a string.

/** Utf16's lift. */
internal fun utf16Text(bytes: ByteArray): String {
    // the binding never sends half a unit: one that does is its bug, not a string to cut short
    require(bytes.size % 2 == 0) { "UTF-16 of ${bytes.size} bytes" }
    val chars = CharArray(bytes.size / 2)
    for (i in chars.indices) chars[i] = ((bytes[2 * i].toInt() and BYTE) or (bytes[2 * i + 1].toInt() shl Byte.SIZE_BITS)).toChar()
    return String(chars)
}

/** Utf16's lower. */
internal fun utf16Bytes(text: String): ByteArray {
    val bytes = ByteArray(text.length * 2)
    for (i in text.indices) {
        val c = text[i].code
        bytes[2 * i] = c.toByte()
        bytes[2 * i + 1] = (c shr Byte.SIZE_BITS).toByte()
    }
    return bytes
}

/**
 * Half a character a text field may hold, as `?`, as a file written of it has: a Rust String cannot hold one, and its
 * encoder throws. The doors that take UTF-16 ([Packed], uniffi.toml's Utf16) read it as U+FFFD instead.
 */
internal fun String.wellFormed(): String = if (none { it.isSurrogate() }) this else String(toByteArray())

private const val BYTE = 0xff
