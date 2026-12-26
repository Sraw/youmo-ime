/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene.skin

/**
 * A skin's files by name, as the platform unpacked them (in memory, held to [SkinLimits]; names `/`-separated, no
 * `..`): read as text, INI or images here, each image decoded once. Nothing here touches a disk: a name in a skin
 * never becomes a path.
 */
class SkinFiles(private val entries: Map<String, ByteArray>, private val platform: SkinPlatform) {
    val names: Set<String> get() = entries.keys

    private val images = HashMap<String, SkinImage?>()
    private var keptPixels = 0L

    // all of an image's pixels, by name: one copy however many times it is asked for (nothing drawn into them: a
    // reader draws into pixels of its own), counted in the same [keptPixels] as [images]: one bound for both
    private val whole = HashMap<String, Pixels?>()

    // the pictures handed to a look by [face], by name: they live as long as it, so they are not let go with the others
    private val held = HashMap<String, Pixels>()
    private var heldPixels = 0L

    // the pictures inside the `.9.png` handed to a look by [nine], by name
    private val nines = HashMap<String, SkinFill.Image>()

    /** Whether the skin's looks asked for more pixels than they may hold. */
    val tooBig: Boolean get() = heldPixels > SkinLimits.MAX_HELD_PIXELS

    /** Whether an image failed to decode, was past the limits or is not there (said to the user once). */
    var imageFailed = false
        private set

    operator fun contains(name: String) = name in entries

    fun bytes(name: String): ByteArray? = entries[name]

    // skins are made on systems whose file names have no case: `bg.png` is written for a `BG.PNG`
    private val byLowerCase by lazy {
        HashMap<String, String>().also { m -> for (n in entries.keys) m.getOrPut(n.lowercase()) { n } }
    }

    /** The first of [names] there is, else the first there is in another case. */
    fun first(vararg names: String): String? = names.firstOrNull { it in entries } ?: names.firstNotNullOfOrNull { byLowerCase[it.lowercase()] }

    /** A picture the skin names is not in it: said as one that does not read is. */
    fun missing() {
        imageFailed = true
    }

    /** [name] as text, or "" where it is not there or past [SkinLimits.MAX_TEXT_BYTES]. */
    fun text(name: String?): String {
        val b = name?.let { entries[it] } ?: return ""
        if (b.size > SkinLimits.MAX_TEXT_BYTES) return ""
        return SkinText.decode(b, platform::legacyText)
    }

    fun ini(name: String?): Ini = SkinText.ini(text(name))

    /**
     * [name] decoded, or null (not there, not an image, past the limits). Kept to be read again (an atlas, a key's
     * tile at a time) within [SkinLimits.MAX_KEPT_PIXELS]: past it, those kept are let go, decoded again if asked for.
     */
    fun image(name: String?): SkinImage? {
        if (name == null || name !in entries) return null
        if (name in images) return images[name]
        val image = platform.image(entries.getValue(name))
        if (image == null) imageFailed = true
        keep(image?.let { it.width.toLong() * it.height } ?: 0L)
        images[name] = image
        return image
    }

    /**
     * All of [name]'s pixels, or null: the same [Pixels] each time (read, never drawn into). Only these are kept,
     * not the decoded image too (unless [image] kept it already): an image asked only here is counted once, not
     * as image and pixels both.
     */
    fun pixels(name: String?): Pixels? {
        if (name == null || name !in entries) return null
        held[name]?.let { return it }
        if (name in whole) return whole[name]
        val image = if (name in images) images[name] else platform.image(entries.getValue(name)).also { if (it == null) imageFailed = true }
        val px = image?.let { it.pixels(0, 0, it.width, it.height) }
        keep(image?.let { it.width.toLong() * it.height } ?: 0L)
        whole[name] = px
        return px
    }

    /** [pixels] of [name] for a look to hold (a key's face, a picture under them), counted by [hold]; null past the most. */
    fun face(name: String?): Pixels? {
        if (name in held) return held[name]
        val px = pixels(name)?.takeIf { hold(it.width, it.height) } ?: return null
        held[name!!] = px
        return px
    }

    /**
     * [face] of an uncompiled `.9.png`: the picture inside its border, cut once however many keys share it.
     */
    fun nine(name: String?): SkinFill.Image? {
        nines[name]?.let { return SkinFill.Image(it.pixels, it.insets) }
        val px = pixels(name)?.takeIf { hold(it.width, it.height) } ?: return null
        return SkinPatch.nine(px).also { nines[name!!] = it }
    }

    /**
     * Whether a look may hold [width]×[height] more pixels: past [SkinLimits.MAX_HELD_PIXELS] none is given and the skin is
     * refused ([tooBig]) once it is read.
     */
    fun hold(width: Int, height: Int): Boolean {
        heldPixels += width.toLong() * height
        return !tooBig
    }

    // [size] more pixels kept: past [SkinLimits.MAX_KEPT_PIXELS] all those kept (decoded and whole) are let go first
    private fun keep(size: Long) {
        if (keptPixels + size > SkinLimits.MAX_KEPT_PIXELS) {
            images.clear()
            whole.clear()
            keptPixels = 0
        }
        keptPixels += size
    }

    /** [bytes] decoded as an image (a preview not named in the skin), or null. */
    fun decode(bytes: ByteArray?): Pixels? = bytes?.let(platform::image)?.let { it.pixels(0, 0, it.width, it.height) }
}
