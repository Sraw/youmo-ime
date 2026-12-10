/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */

// The golden files parity/panels/pet-frames, pet-hit and pet-setup, from the app's PetFrames (plan, fit, the cells it
// draws on), PetHost.of and PetPlacer.placeOver, copied here line for line with Android's types made plain: they live in
// the app module, which no plain JVM test reaches. Read by lib/engine-rs/board/tests/pet_host_parity.rs. Run from
// lib/engine-rs with any kotlinc 2.x: `kotlinc board/tests/kotlin/PetHostGolden.kt -d /tmp/g && kotlin -cp /tmp/g
// PetHostGoldenKt parity/panels`.

import java.io.File
import kotlin.math.floor
import kotlin.math.roundToInt
import kotlin.math.sqrt
import kotlin.random.Random

enum class Name { IDLE, TYPING, DELETE, ENTER, SPACE, SLEEP, WAKE, TAP, DRAG }

data class PetState(val frames: Int, val columns: Int) {
    val rows: Int get() = (frames + columns - 1) / columns
}

data class Target(val width: Int, val height: Int) {
    val bytes: Long get() = width.toLong() * height * 4
}

data class Plan(val targets: Map<Name, Target>, val still: Boolean, val dropped: List<Name>)

const val MIN_MOVING_PX = 24

val DROPPED = listOf(Name.DRAG, Name.TAP, Name.WAKE, Name.SLEEP, Name.SPACE, Name.ENTER, Name.DELETE, Name.TYPING)

// PetFrames.plan, `pet.states` as [states]
fun plan(states: Map<Name, PetState>, sizes: Map<Name, IntArray>, boxPx: Int, budget: Long): Plan? {
    val targets = LinkedHashMap<Name, Target>()
    for ((name, s) in states) {
        val size = sizes[name] ?: continue
        val fw = size[0] / s.columns
        val fh = size[1] / s.rows
        val scale = minOf(1.0, boxPx.toDouble() / maxOf(fw, fh))
        val tw = maxOf(1, (fw * scale).roundToInt())
        val th = maxOf(1, (fh * scale).roundToInt())
        targets[name] = Target(tw * s.columns, th * s.rows)
    }
    val idle = states.getValue(Name.IDLE)
    var idleTarget = targets[Name.IDLE] ?: return null
    val dropped = ArrayList<Name>()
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
        targets[Name.IDLE] = idleTarget
    }
    val still = boxPx < MIN_MOVING_PX || shrunk && maxOf(idleTarget.width / idle.columns, idleTarget.height / idle.rows) < MIN_MOVING_PX
    if (still) {
        dropped += targets.keys.filter { it != Name.IDLE }
        targets.keys.retainAll(setOf(Name.IDLE))
    }
    return Plan(targets, still, dropped)
}

// PetFrames.bitmap's sample
fun sample(size: IntArray, width: Int, height: Int): Int {
    var sample = 1
    while (size[0] / (sample * 2) >= width && size[1] / (sample * 2) >= height) sample *= 2
    return sample
}

// PetFrames.fit, [out] left, top, right, bottom
fun fit(frameWidth: Int, frameHeight: Int, boxPx: Int, out: IntArray, stands: Boolean = false): Boolean {
    val fit = boxPx.toFloat() / maxOf(frameWidth, frameHeight)
    val scale = if (fit >= 2f) floor(fit) else fit
    val w = (frameWidth * scale).toInt()
    val h = (frameHeight * scale).toInt()
    val c = boxPx / 2
    val top = if (stands) boxPx - h else c - h / 2
    out[0] = c - w / 2
    out[1] = top
    out[2] = c - w / 2 + w
    out[3] = top + h
    return fit < 2f
}

class Sheet(val frameWidth: Int, val frameHeight: Int, val width: Int, val height: Int, val alpha: (Int, Int) -> Int)

// PetFrames.hitOf and mark, a pixel's alpha read for getPixels' row
fun hitOf(sheets: List<Sheet>, boxPx: Int, cell: Int, stands: Boolean): List<IntArray> {
    val n = (boxPx + cell - 1) / cell
    val drawn = BooleanArray(n * n)
    for (sheet in sheets) {
        val dst = IntArray(4)
        fit(sheet.frameWidth, sheet.frameHeight, boxPx, dst, stands)
        val sx = (dst[2] - dst[0]).toFloat() / sheet.frameWidth
        val sy = (dst[3] - dst[1]).toFloat() / sheet.frameHeight
        val columns = Array(sheet.frameWidth) { cellsOf(dst[0], it, sx, cell, n) }
        for (y in 0 until sheet.height) {
            val rows = cellsOf(dst[1], y % sheet.frameHeight, sy, cell, n)
            for (x in 0 until sheet.width) {
                if (sheet.alpha(x, y) <= 127) continue
                val cs = columns[x % sheet.frameWidth]
                for (r in rows) for (c in cs) drawn[r * n + c] = true
            }
        }
    }
    return hitShape(n, n) { c, r -> drawn[r * n + c] }
}

fun cellsOf(start: Int, i: Int, scale: Float, cell: Int, n: Int): IntRange {
    val first = ((start + i * scale).toInt() / cell).coerceIn(0, n - 1)
    return first..(((start + (i + 1) * scale).toInt() - 1).coerceAtLeast(0) / cell).coerceIn(first, n - 1)
}

// ime-core's PetHitShape.of
fun hitShape(columns: Int, rows: Int, drawn: (Int, Int) -> Boolean): List<IntArray> {
    val out = ArrayList<IntArray>()
    var open = HashMap<Long, Int>()
    for (r in 0 until rows) {
        val next = HashMap<Long, Int>()
        var c = 0
        while (c < columns) {
            if (!drawn(c, r)) {
                c++
                continue
            }
            val start = c
            while (c < columns && drawn(c, r)) c++
            val key = start.toLong() shl Int.SIZE_BITS or c.toLong()
            val i = open[key]
            if (i != null) {
                out[i] = out[i].copyOf().also { it[3] = r + 1 }
                next[key] = i
            } else {
                next[key] = out.size
                out += intArrayOf(start, r, c, r + 1)
            }
        }
        open = next
    }
    return out
}

val random = Random(72)

fun line(fields: List<Any?>) = fields.joinToString("\t")

fun names(n: Collection<Name>) = n.joinToString(",") { it.name.lowercase() }.ifEmpty { "-" }

fun framesCase(): Pair<String, String> {
    val states = LinkedHashMap<Name, PetState>()
    // idle somewhere in the theme's order
    val order = Name.entries.shuffled(random).filter { it == Name.IDLE || random.nextInt(3) > 0 }
    for (n in order) {
        val frames = random.nextInt(1, 25)
        states[n] = PetState(frames, random.nextInt(1, frames + 1))
    }
    val sizes = LinkedHashMap<Name, IntArray>()
    val small = random.nextInt(4) == 0
    for ((n, s) in states) {
        if (random.nextInt(8) == 0) continue
        val fw = if (small) random.nextInt(4, 33) else random.nextInt(8, 257)
        val fh = if (random.nextBoolean()) fw else if (small) random.nextInt(4, 33) else random.nextInt(8, 257)
        sizes[n] = intArrayOf(fw * s.columns, fh * s.rows)
    }
    val box = random.nextInt(8, 200)
    val budget = when (random.nextInt(4)) {
        0 -> 6L * 1024 * 1024
        1 -> 3L * 1024 * 1024
        else -> random.nextLong(1_000, 4_000_000)
    }
    val input = line(
        listOf(box, budget) + states.map { (n, s) -> "${n.name.lowercase()}:${s.frames}:${s.columns}:${sizes[n]?.let { "${it[0]}x${it[1]}" } ?: "-"}" },
    )
    val p = plan(states, sizes, box, budget) ?: return input to "null"
    val out = mutableListOf<Any?>(p.still, names(p.dropped))
    for ((i, e) in p.targets.entries.withIndex()) {
        val (n, t) = e
        val s = states.getValue(n)
        val fw = t.width / s.columns
        val fh = t.height / s.rows
        val r = IntArray(4)
        val stands = (box + i) % 2 == 0
        val smooth = fit(fw, fh, box, r, stands)
        out += "${n.name.lowercase()}:${t.width}x${t.height}:${sample(sizes.getValue(n), t.width, t.height)}:$stands:${r.joinToString(",")}:$smooth"
    }
    return input to line(out)
}

fun hitCase(): Pair<String, String> {
    val sheets = List(random.nextInt(1, 3)) {
        val fw = random.nextInt(1, 13)
        val fh = random.nextInt(1, 13)
        val columns = random.nextInt(1, 4)
        val rows = random.nextInt(1, 3)
        val w = fw * columns
        val h = fh * rows
        val dense = random.nextInt(1, 10)
        val alpha = CharArray(w * h) { if (random.nextInt(10) < dense) "0123456789abcdef"[random.nextInt(16)] else '0' }
        Triple(intArrayOf(fw, fh, w, h), String(alpha), Sheet(fw, fh, w, h) { x, y -> alpha[y * w + x].digitToInt(16) * 17 })
    }
    val box = random.nextInt(4, 160)
    val cell = random.nextInt(1, 16)
    val stands = random.nextBoolean()
    val input = line(listOf(box, cell, stands) + sheets.map { (d, a, _) -> "${d.joinToString(",")}:$a" })
    val cells = hitOf(sheets.map { it.third }, box, cell, stands)
    return input to cells.joinToString(" ") { it.joinToString(",") }.ifEmpty { "-" }
}

// PetHost.of and PetPlacer's dp, placeOver and room
fun setupCase(): Pair<String, String> {
    val place = listOf("keyboard", "bar-end", "above")[random.nextInt(3)]
    val align = listOf("top-start", "top-end", "bottom-start", "bottom-end")[random.nextInt(4)]
    val sizeDp = random.nextInt(16, 65).toDouble() + if (random.nextBoolean()) 0.5 else 0.0
    val offX = random.nextInt(0, 33) * 0.5
    val offY = random.nextInt(0, 33) * 0.5
    val petAbove = random.nextBoolean()
    val barHeightDp = listOf(40.0, 44.0, 36.5, 48.0)[random.nextInt(4)]
    val density = listOf(1f, 1.5f, 2f, 2.2f, 2.625f, 2.75f, 3f, 3.5f, 0.75f)[random.nextInt(9)]
    val lowMemory = random.nextBoolean()
    val ltr = random.nextInt(4) > 0
    val keys = intArrayOf(random.nextInt(0, 400), random.nextInt(100, 300), 0, 0).also {
        it[2] = it[0] + random.nextInt(200, 1100)
        it[3] = it[1] + random.nextInt(300, 900)
    }
    val tx = random.nextInt(-20, 21)
    val bar = intArrayOf(random.nextInt(0, 100), random.nextInt(0, 100), 0, 0).also {
        it[2] = it[0] + random.nextInt(300, 1100)
        it[3] = it[1] + random.nextInt(60, 160)
    }
    val barTx = random.nextInt(-20, 21)
    val barTy = random.nextInt(0, 21)
    val padL = random.nextInt(0, 40)
    val padR = random.nextInt(0, 40)
    val input = line(
        listOf(place, align, sizeDp, offX, offY, petAbove, barHeightDp, density.toDouble(), lowMemory, ltr) + keys.toList() + tx +
            bar.toList() + listOf(barTx, barTy, padL, padR),
    )
    // PetHost.of
    val above = place == "above" && petAbove
    val placed = if (place == "above" && !above) "bar-end" else place
    val hasDrag = above
    val sizeDpNow = if (placed == "bar-end") minOf(sizeDp, barHeightDp - 4.0) else sizeDp
    val size = (sizeDpNow * density).roundToInt()
    val budget = if (lowMemory) 3L * 1024 * 1024 else 6L * 1024 * 1024
    val cell = (4.0 * density).roundToInt().coerceAtLeast(1)
    fun dp(v: Double) = (v * density).roundToInt()
    val gap = dp(4.0)
    val out = mutableListOf<Any?>(above, placed, hasDrag, size, budget, cell, dp(offX), dp(offY), dp(32.0), gap, dp(barHeightDp - 4.0), dp(12.0))
    // placeOver, the bar narrowed as room(!ltr, size + gap) does
    val start = align.endsWith("start")
    val top = align.startsWith("top")
    if (placed == "bar-end") {
        val room = size + gap
        val bl = if (ltr) bar[0] else bar[0] + room
        val br = if (ltr) bar[2] - room else bar[2]
        val half = gap / 2
        val left = if (ltr) br + barTx - padR + half else bl + barTx + padL - half - size
        out.addAll(listOf(room, left, (bar[1] + bar[3]) / 2 + barTy - size / 2))
    } else if (placed == "keyboard") {
        val x = dp(offX)
        val y = dp(offY)
        val left = if (start == ltr) keys[0] + tx + x else keys[2] + tx - size - x
        out.addAll(listOf("-", left, if (top) keys[1] + y else keys[3] - size - y))
    } else {
        out.addAll(listOf("-", "-", "-"))
    }
    return input to line(out)
}

fun write(dir: File, name: String, cases: Int, case: () -> Pair<String, String>) {
    val made = List(cases) { case() }
    File(dir, "$name-in.txt").writeText(made.joinToString("") { it.first + "\n" })
    File(dir, "$name.tsv").writeText(made.joinToString("") { it.second + "\n" })
}

fun main(args: Array<String>) {
    val dir = File(args[0])
    write(dir, "pet-frames", 3000, ::framesCase)
    write(dir, "pet-hit", 1500, ::hitCase)
    write(dir, "pet-setup", 3000, ::setupCase)
}
