/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene.theme

/**
 * A theme's PNG or WebP icon or sticker, its size read from its header (PNG's IHDR, WebP's VP8, VP8L or VP8X) without
 * decoding a pixel (the Rust engine's): what the app checks before it decodes one.
 */
object RasterIcon {
    const val MAX_SIDE = 256
    const val MAX_BYTES = 128 * 1024
    const val MAX_STICKER_SIDE = 512
    const val MAX_STICKER_BYTES = 256 * 1024
    const val MAX_STICKERS = 120

    /** A file name of a raster image, by its suffix; anything else an icon names is SVG. */
    fun named(file: String): Boolean = TYPES.any { file.endsWith(it, ignoreCase = true) }

    private val TYPES = listOf(".png", ".webp")

    class Header(val width: Int, val height: Int, val animated: Boolean)
}
