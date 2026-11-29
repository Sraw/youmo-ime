/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.pet

import org.fcitx.fcitx5.android.input.pet.PetPlacement.Spot

/**
 * Where the user dragged the pet (`pet_spots`, an app setting kept across themes): [HEADER] then
 * `<port|land>-<docked|floating><TAB>x<TAB>y` lines ([Spot]); one-handed is docked's. None stored is the theme's place.
 * A line this version cannot read is written back as it was; a later version's text read as none, never written over.
 */
class PetSpotStore private constructor(
    private val lines: Map<String, List<String>>,
    val newer: Boolean,
    private val newerText: String? = null,
) {
    data class Where(val landscape: Boolean, val floating: Boolean) {
        val id: String get() = (if (landscape) "land" else "port") + "-" + (if (floating) "floating" else "docked")
    }

    operator fun get(w: Where): Spot? {
        val parts = lines[w.id] ?: return null
        val x = parts.getOrNull(0)?.toDoubleOrNull()?.takeIf { it.isFinite() } ?: return null
        val y = parts.getOrNull(1)?.toDoubleOrNull()?.takeIf { it.isFinite() } ?: return null
        return Spot(x.coerceIn(0.0, 1.0), y.coerceIn(-1.0, 1.0))
    }

    val isEmpty: Boolean get() = lines.isEmpty()

    fun with(w: Where, spot: Spot?): PetSpotStore {
        if (newer) return this
        val kept = LinkedHashMap(lines)
        if (spot == null) kept.remove(w.id) else kept[w.id] = listOf(rounded(spot.x), rounded(spot.y))
        return PetSpotStore(kept, newer = false)
    }

    /** 宠物位置恢复默认. */
    fun cleared(): PetSpotStore = if (newer) this else Empty

    fun serialize(): String = newerText ?: buildString {
        append(HEADER)
        for ((k, v) in lines) append('\n').append(k).append('\t').append(v.joinToString("\t"))
    }

    // a later version's text is what is written back, so two of them differ by it
    override fun equals(other: Any?): Boolean = other is PetSpotStore && other.lines == lines && other.newer == newer && other.newerText == newerText

    override fun hashCode(): Int = 31 * lines.hashCode() + newerText.hashCode()

    companion object {
        const val HEADER = "@1"

        val Empty = PetSpotStore(emptyMap(), newer = false)

        // a ten-thousandth of the range is under a pixel on any screen
        private fun rounded(v: Double): String = (Math.round(v * SCALE) / SCALE.toDouble()).toString()

        private const val SCALE = 10_000

        fun parse(text: String?): PetSpotStore {
            val (lines, newer) = PetLines.parse(text, HEADER) ?: return Empty
            if (newer) return PetSpotStore(emptyMap(), newer = true, newerText = text)
            val read = LinkedHashMap<String, List<String>>()
            for (parts in lines) if (parts.size >= 2 && parts[0].isNotEmpty()) read[parts[0]] = parts.drop(1)
            return PetSpotStore(read, newer = false)
        }
    }
}
