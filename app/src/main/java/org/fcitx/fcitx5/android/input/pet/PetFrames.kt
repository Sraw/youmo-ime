/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.pet

import android.graphics.Bitmap
import android.graphics.Rect
import androidx.annotation.VisibleForTesting
import org.fcitx.fcitx5.android.data.theme.ThemeAssets
import org.fcitx.fcitx5.android.engine.rs.RustPetHit
import org.fcitx.fcitx5.android.scene.pet.Pet
import org.fcitx.fcitx5.android.scene.pet.PetLimits
import org.fcitx.fcitx5.android.scene.pet.PetState
import timber.log.Timber
import java.io.File
import java.util.concurrent.atomic.AtomicInteger
import kotlin.math.floor
import kotlin.math.roundToInt
import kotlin.math.sqrt

/** A pet's sheets decoded once, about as large as drawn, within a memory budget; the states left out are as if the theme had none. */
class PetFrames private constructor(
    /** The states kept, idle a single frame where it is drawn too small to see move. */
    val pet: Pet,
    private val sheets: Array<Sheet?>,
) {
    class Sheet(val bitmap: Bitmap, val frameWidth: Int, val frameHeight: Int, val columns: Int)

    fun sheet(name: PetState.Name): Sheet? = sheets[name.ordinal]

    /** Where any frame draws in its box, in cells of [cellPx] ([hit]): set off the main thread before the frames are handed over. */
    var hit: RustPetHit = RustPetHit.None
        private set
    var cellPx = 0
        private set

    private fun hitOf(boxPx: Int, cell: Int): RustPetHit = hitOf(sheets.asList(), boxPx, cell, stands(pet))

    fun release() {
        sheets.forEach { it?.bitmap?.recycle() }
        sheets.fill(null)
    }

    /** Each state's sheet as decoded: [width] × [height] for all its frames. */
    data class Target(val width: Int, val height: Int) {
        val bytes: Long get() = width.toLong() * height * BYTES_PER_PIXEL
    }

    data class Plan(val targets: Map<PetState.Name, Target>, val still: Boolean, val dropped: List<PetState.Name>)

    companion object {
        const val BUDGET_BYTES = 6L * 1024 * 1024
        const val LOW_MEMORY_BUDGET_BYTES = 3L * 1024 * 1024
        const val MIN_MOVING_PX = 24
        private const val BYTES_PER_PIXEL = 4
        private const val ALPHA_SHIFT = 24
        private const val HALF_OPAQUE = 127

        /**
         * Where [sheet]'s frame is drawn in a box of [boxPx], into [out]: its own shape, as large as the box allows, at its
         * middle, or on its bottom where it [stands] on the keyboard's top edge; twice or more a whole number of times, so
         * pixel art stays sharp. True where it is to be smoothed.
         */
        fun fit(sheet: Sheet, boxPx: Int, out: Rect, stands: Boolean = false): Boolean {
            val fit = boxPx.toFloat() / maxOf(sheet.frameWidth, sheet.frameHeight)
            val scale = if (fit >= 2f) floor(fit) else fit
            val w = (sheet.frameWidth * scale).toInt()
            val h = (sheet.frameHeight * scale).toInt()
            val c = boxPx / 2
            val top = if (stands) boxPx - h else c - h / 2
            out.set(c - w / 2, top, c - w / 2 + w, top + h)
            return fit < 2f
        }

        /**
         * Whether [pet]'s frames stand on its box's bottom: its feet on the keyboard's top edge. Reads [pet] as [PetHost.of]
         * placed it, already at the bar's end where the user's switch keeps it off the top edge, so unlike `PetHost.stands`
         * it reads no setting.
         */
        fun stands(pet: Pet): Boolean = pet.place == Pet.Place.ABOVE

        // the most a phone short of memory loses first, idle never
        private val DROPPED = listOf(
            PetState.Name.DRAG, PetState.Name.TAP, PetState.Name.WAKE, PetState.Name.SLEEP, PetState.Name.SPACE, PetState.Name.ENTER,
            PetState.Name.DELETE, PetState.Name.TYPING,
        )

        @VisibleForTesting
        val decodes = AtomicInteger()

        /** A sheet scaled to its frames' size; a test's to make it throw. */
        @VisibleForTesting
        internal var scale: (Bitmap, Int, Int) -> Bitmap = { b, w, h -> Bitmap.createScaledBitmap(b, w, h, true) }

        /**
         * What to decode of sheets of [sizes] (width, height) for a box of [boxPx]: each frame shrunk to fit it, never
         * enlarged; over [budget] states dropped, then idle shrunk. Null where idle cannot be read.
         */
        fun plan(pet: Pet, sizes: Map<PetState.Name, IntArray>, boxPx: Int, budget: Long): Plan? {
            val targets = LinkedHashMap<PetState.Name, Target>()
            for ((name, s) in pet.states) {
                val size = sizes[name] ?: continue
                val fw = size[0] / s.columns
                val fh = size[1] / s.rows
                val scale = minOf(1.0, boxPx.toDouble() / maxOf(fw, fh))
                val tw = maxOf(1, (fw * scale).roundToInt())
                val th = maxOf(1, (fh * scale).roundToInt())
                targets[name] = Target(tw * s.columns, th * s.rows)
            }
            val idle = pet.idle
            var idleTarget = targets[PetState.Name.IDLE] ?: return null
            val dropped = ArrayList<PetState.Name>()
            for (name in DROPPED) {
                if (targets.values.sumOf { it.bytes } <= budget) break
                if (targets.remove(name) != null) dropped += name
            }
            val shrunk = idleTarget.bytes > budget
            if (shrunk) {
                val f = sqrt(budget.toDouble() / idleTarget.bytes)
                val tw = maxOf(1, floor(idleTarget.width / idle.columns * f).toInt())
                val th = maxOf(1, floor(idleTarget.height / idle.rows * f).toInt())
                idleTarget = Target(tw * idle.columns, th * idle.rows)
                targets[PetState.Name.IDLE] = idleTarget
            }
            // a small frame is drawn at the box's size: only a small box, or idle shrunk for memory, is too small to move
            val still = boxPx < MIN_MOVING_PX || shrunk && maxOf(idleTarget.width / idle.columns, idleTarget.height / idle.rows) < MIN_MOVING_PX
            if (still) {
                dropped += targets.keys.filter { it != PetState.Name.IDLE }
                targets.keys.retainAll(setOf(PetState.Name.IDLE))
            }
            return Plan(targets, still, dropped)
        }

        /**
         * On ThemeAssets' thread, then [done] on the main one with the frames, or null where idle cannot be drawn. [cellPx]
         * above 0: with the cells it draws on ([hit]).
         */
        fun load(pet: Pet, boxPx: Int, budget: Long, cellPx: Int = 0, done: (PetFrames?) -> Unit) {
            ThemeAssets.runner {
                val frames = runCatching { decode(pet, boxPx, budget) }.onFailure { Timber.w(it, "theme pet not decoded") }.getOrNull()
                // none read: the pet takes no touch, the app under it all of them
                if (frames != null && cellPx > 0) {
                    runCatching { frames.hit = frames.hitOf(boxPx, cellPx) }.onFailure { Timber.w(it, "theme pet's shape not read") }
                    frames.cellPx = cellPx
                }
                ThemeAssets.poster { done(frames) }
            }
        }

        // checked as the pack was imported: a file changed since is left out, its bounds read before any decode
        private fun sizes(pet: Pet): Map<PetState.Name, IntArray> = pet.states.mapNotNull { (name, s) ->
            val f = File(s.sheet)
            val size = if (f.isFile && f.length() <= PetLimits.MAX_SHEET_BYTES) ThemeAssets.decoder.size(s.sheet) else null
            val wrong = if (size == null) "unreadable" else PetLimits.check(s, size[0], size[1], f.length())
            if (wrong != null) Timber.w("theme pet %s: %s", name.id, wrong)
            size?.takeIf { wrong == null }?.let { name to it }
        }.toMap()

        // a pixel more than half opaque is the pet's; each frame drawn as onDraw does, the cells it covers taken.
        // Not private: PetHostGoldenTest replays parity/panels/pet-hit through it
        @VisibleForTesting
        internal fun hitOf(sheets: List<Sheet?>, boxPx: Int, cell: Int, stands: Boolean): RustPetHit {
            val n = (boxPx + cell - 1) / cell
            val drawn = BooleanArray(n * n)
            for (sheet in sheets) if (sheet != null) mark(sheet, boxPx, cell, n, drawn, stands)
            return RustPetHit.of(n, n, drawn)
        }

        private fun mark(sheet: Sheet, boxPx: Int, cell: Int, n: Int, drawn: BooleanArray, stands: Boolean) {
            val dst = Rect()
            fit(sheet, boxPx, dst, stands)
            val sx = dst.width().toFloat() / sheet.frameWidth
            val sy = dst.height().toFloat() / sheet.frameHeight
            val columns = Array(sheet.frameWidth) { cellsOf(dst.left, it, sx, cell, n) }
            val w = sheet.bitmap.width
            val row = IntArray(w)
            for (y in 0 until sheet.bitmap.height) {
                sheet.bitmap.getPixels(row, 0, w, 0, y, w, 1)
                val rows = cellsOf(dst.top, y % sheet.frameHeight, sy, cell, n)
                for (x in 0 until w) {
                    if (row[x] ushr ALPHA_SHIFT <= HALF_OPAQUE) continue
                    val cs = columns[x % sheet.frameWidth]
                    for (r in rows) for (c in cs) drawn[r * n + c] = true
                }
            }
        }

        // along one axis, the cells source pixel [i] covers drawn [scale] times from [start]: at least one, within [n]
        private fun cellsOf(start: Int, i: Int, scale: Float, cell: Int, n: Int): IntRange {
            val first = ((start + i * scale).toInt() / cell).coerceIn(0, n - 1)
            return first..(((start + (i + 1) * scale).toInt() - 1).coerceAtLeast(0) / cell).coerceIn(first, n - 1)
        }

        /** The largest power-of-two sample a sheet of [size] decodes at, still at least [width] × [height] (parity/panels/pet-frames). */
        @VisibleForTesting
        internal fun sample(size: IntArray, width: Int, height: Int): Int {
            var sample = 1
            while (size[0] / (sample * 2) >= width && size[1] / (sample * 2) >= height) sample *= 2
            return sample
        }

        // a sheet decoded at its [sample], then scaled to the target
        private fun bitmap(sheet: String, size: IntArray, width: Int, height: Int): Bitmap? {
            val by = sample(size, width, height)
            decodes.incrementAndGet()
            val decoded = ThemeAssets.decoder.decode(sheet, by) ?: return null
            if (decoded.width == width && decoded.height == height) return decoded
            var scaled: Bitmap? = null
            try {
                return scale(decoded, width, height).also { scaled = it }
            } finally {
                // where the scale threw too (an OOM): in no slot yet, the caller's finally would not let it go
                if (scaled !== decoded) decoded.recycle()
            }
        }

        private fun decode(pet: Pet, boxPx: Int, budget: Long): PetFrames? {
            val sizes = sizes(pet)
            val plan = plan(pet, sizes, boxPx, budget) ?: return null
            if (plan.dropped.isNotEmpty()) Timber.i("theme pet: %s left out for memory or size", plan.dropped.joinToString { it.id })
            val sheets = arrayOfNulls<Sheet>(PetState.Name.entries.size)
            var made: PetFrames? = null
            try {
                for ((name, t) in plan.targets) {
                    val s = pet.states.getValue(name)
                    val b = bitmap(s.sheet, sizes.getValue(name), t.width, t.height) ?: continue
                    sheets[name.ordinal] = Sheet(b, t.width / s.columns, t.height / s.rows, s.columns)
                }
                if (sheets[PetState.Name.IDLE.ordinal] == null) return null
                val kept = pet.states.filterKeys { sheets[it.ordinal] != null }
                    .mapValues { (name, s) -> if (plan.still && name == PetState.Name.IDLE) s.copy(frames = 1) else s }
                made = PetFrames(pet.copy(states = kept), sheets)
                return made
            } finally {
                // idle unread or a scale that threw: the sheets decoded before go now, not up to the budget left to the GC
                if (made == null) sheets.forEach { it?.bitmap?.recycle() }
            }
        }
    }
}
