/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import kotlin.random.Random
import org.fcitx.fcitx5.android.input.UndoChipPlacement.Box
import org.fcitx.fcitx5.android.input.feedback.KeySoundChoice
import org.fcitx.fcitx5.android.input.floating.BoardMove
import org.fcitx.fcitx5.android.input.floating.FloatingButtonPlacement
import org.fcitx.fcitx5.android.input.floating.FloatingDrag
import org.fcitx.fcitx5.android.input.floating.FloatingKeyboard
import org.fcitx.fcitx5.android.input.floating.FloatingSwitch
import org.fcitx.fcitx5.android.input.floating.GripPress
import org.fcitx.fcitx5.android.input.floating.HandoffTouch
import org.fcitx.fcitx5.android.input.motion.Motion
import org.fcitx.fcitx5.android.input.pet.PetActionStore
import org.fcitx.fcitx5.android.input.pet.PetHitShape
import org.fcitx.fcitx5.android.input.pet.PetPlacement
import org.fcitx.fcitx5.android.input.pet.PetSpotStore
import org.fcitx.fcitx5.android.input.pet.PetTouchGate
import org.fcitx.fcitx5.android.input.pet.PetTouchOwner
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.scene.rules.SplitKeyboard
import org.fcitx.fcitx5.android.scene.theme.SoundKey
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** floating_door.rs's doors beside Kotlin's classes, the oracle; the rules themselves are held by ime-eval's golden files. */
class RustFloatingTest {
    private val random = Random(17)

    private fun one() = random.nextBoolean()

    private fun <T> orNull(of: () -> T): T? = if (random.nextInt(4) == 0) null else of()

    private fun px(most: Int = 900) = random.nextInt(-50, most)

    /** Fractions too, as a raw move's. */
    private fun f(most: Int = 900) = random.nextInt(-50 * 8, most * 8) / 8f

    private fun share() = random.nextDouble(-1.2, 1.2)

    @Test
    fun thePetsPlaceIsKotlins() = repeat(RUNS) {
        val keys = Box(px(100), px(2000), 700 + px(400), 2400)
        val (roomTop, size, sinkMax) = Triple(px(1200), random.nextInt(40, 400), random.nextInt(40))
        val rust = RustPetRoom(keys, roomTop, size, sinkMax)
        val (theme, spot, ltr) = Triple(PetPlacement.Theme(one(), px(300), random.nextInt(60)), orNull { PetPlacement.Spot(share(), share()) }, one())
        val (dock, barSize) = PetPlacement.Dock(px(50), 700 + px(400), random.nextInt(160), random.nextInt(12)) to random.nextInt(40, 120)
        val place = PetPlacement.place(keys, roomTop, size, theme, spot, sinkMax, ltr, dock)
        val to = rust.place(theme, spot, ltr, dock, barSize)
        assertEquals(place, to.place)
        val own = if (place is PetPlacement.BarEnd) barSize else size
        assertEquals(dock.room(own), to.barRoom)
        if (place is PetPlacement.BarEnd) assertEquals(dock.leftOf(barSize, place.left), to.barLeft)
        val (left, top, snap) = Triple(px(1200), px(2400), random.nextInt(40))
        assertEquals(PetPlacement.spot(keys, roomTop, size, left, top, sinkMax, snap), rust.spot(left, top, snap))
        rust.drag(left, top)
        assertEquals(PetPlacement.dragged(keys, roomTop, size, left, top, sinkMax), rust.x to rust.y)
        val from = PetPlacement.Spot(share().coerceIn(0.0, 1.0), share().coerceIn(-1.0, 1.0))
        val (dx, dy) = random.nextInt(-1, 2) to random.nextInt(-1, 2)
        assertEquals(PetPlacement.nudged(keys, size, from, dx, dy), rust.nudged(from, dx, dy))
        val (x, y) = f(1200) to f(2400)
        assertEquals(PetPlacement.covers(keys, x, y, y + 40), RustPetRoom.covers(keys, x, y, y + 40))
    }

    @Test
    fun thePetsTouchesAreKotlins() = repeat(60) {
        val (slop, hold, double) = Triple(16f, 400L, 300L)
        val (kotlin, rust) = PetTouchOwner(PetTouchGate(slop, hold, double)) to RustPetTouch(slop, hold, double)
        var now = 10_000L
        repeat(300) {
            now += listOf(1L, 30L, 150L, 299L, 300L, 301L, 400L, 900L).random(random)
            val edge = PetTouchOwner.Edge.entries.random(random)
            val (pointers, id) = random.nextInt(1, 4) to random.nextInt(3)
            val (x, y) = random.nextInt(60).toFloat() to random.nextInt(20).toFloat()
            // as the input view tells it: what arrives, the pet's own view within, then what was handed on
            if (one()) {
                kotlin.arriving(edge, pointers)
                rust.arriving(edge, pointers)
                val (said, told) = when (edge) {
                    PetTouchOwner.Edge.DOWN, PetTouchOwner.Edge.POINTER_DOWN -> {
                        val (drawn, takes, where) = Triple(random.nextInt(5) != 0, one(), PetTouchOwner.Where.entries.random(random))
                        kotlin.down(now, x, y, id, drawn, takes, where) to rust.down(now, x, y, id, drawn && takes, where)
                    }
                    PetTouchOwner.Edge.MOVE -> kotlin.gate.move(x, y) to rust.move(x, y)
                    PetTouchOwner.Edge.UP, PetTouchOwner.Edge.POINTER_UP -> one().let { d -> kotlin.gate.up(now, x, y, d) to rust.up(now, x, y, d) }
                    PetTouchOwner.Edge.CANCEL -> kotlin.gate.cancel() to rust.cancel()
                }
                assertEquals(said, told)
                val on = if (edge == PetTouchOwner.Edge.MOVE || edge == PetTouchOwner.Edge.CANCEL) PetTouchOwner.NONE else id
                assertEquals(kotlin.handedOn(edge, on, now), rust.handedOn(edge, on, now))
            } else {
                val (said, told) = when (random.nextInt(4)) {
                    0 -> kotlin.key(now) to rust.key(now)
                    1 -> kotlin.gate.timeout(now) to rust.timeout(now)
                    2 -> one().let { l -> kotlin.gate.held(now, l) to rust.held(now, l) }
                    else -> kotlin.running { kotlin.key(now) } to rust.running { rust.key(now) }
                }
                assertEquals(said, told)
            }
            assertEquals(kotlin.finger to kotlin.gate.lifted, rust.finger to rust.lifted)
        }
        for (where in PetTouchOwner.Where.entries) repeat(8) { b ->
            val (faded, writes, set) = Triple(b and 1 != 0, b and 2 != 0, b and 4 != 0)
            assertEquals(PetTouchOwner.takes(where, faded, writes, set), RustPetTouch.takes(where, faded, writes, set))
        }
    }

    @Test
    fun aSecondTapOnThePetIsADoubleAsLongAsKotlins() {
        for (apart in 298L..302L) {
            val (kotlin, rust) = PetTouchOwner(PetTouchGate(16f, 400, 300)) to RustPetTouch(16f, 400, 300)
            val acts = listOf(1000L, 1000L + apart).map { up ->
                assertEquals(kotlin.down(up - 50, 5f, 5f, 0, true, true, PetTouchOwner.Where.entries[0]), rust.down(up - 50, 5f, 5f, 0, true, PetTouchOwner.Where.entries[0]))
                kotlin.gate.up(up, 5f, 5f, true).also { assertEquals(it, rust.up(up, 5f, 5f, true)) }
            }
            assertEquals(PetTouchGate.Act.WAIT, acts[0])
        }
    }

    @Test
    fun thePetsCellsAreKotlins() = repeat(RUNS / 4) {
        val (columns, rows) = random.nextInt(1, 12) to random.nextInt(1, 12)
        val drawn = BooleanArray(columns * rows) { random.nextInt(3) != 0 }
        val cells = PetHitShape.of(columns, rows) { c, r -> drawn[r * columns + c] }
        val hit = RustPetHit.of(columns, rows, drawn)
        assertEquals(cells, hit.cells)
        repeat(9) {
            val (x, y) = f(100) to f(100)
            assertEquals(PetTouchOwner.drawn(cells, 8, x, y), hit.drawn(8, x, y))
        }
    }

    @Test
    fun thePetsSettingsAreKotlins() {
        val texts = listOf(null, "", "@1", "@2\ntap\tclear", "@1\ntap\tclipboard\nswipe\tnone\nlater\tthing", "﻿@1\r\nport-docked\t0.5\t-0.25\r\nland-floating\tx\t1", "@1\nport-docked\t2\t0.1\t9")
        for (text in texts) {
            val (kotlin, rust) = PetActionStore.parse(text) to RustPetActions.parse(text)
            fun same(k: PetActionStore, r: RustPetActions) {
                assertEquals(listOf(k.newer, k.isEmpty, k.serialize()), listOf(r.newer, r.isEmpty, r.serialize()))
                for (g in PetActionStore.Gesture.entries) assertEquals("$text $g", k[g], r[g])
            }
            same(kotlin, rust)
            for (g in PetActionStore.Gesture.entries) for (c in listOf(null, KeyCommand.Clear, KeyCommand.SwipeSelect)) same(kotlin.with(g, c), rust.with(g, c))
            val (spots, read) = PetSpotStore.parse(text) to RustPetSpots(text)
            assertEquals(listOf(spots.newer, spots.isEmpty, spots.cleared().serialize()), listOf(read.newer, read.isEmpty, read.cleared()))
            for (b in 0..3) {
                val at = PetSpotStore.Where(b and 1 != 0, b and 2 != 0)
                assertEquals("$text $at", spots[at], read[at])
                for (spot in listOf(null, PetPlacement.Spot(0.123456, -1.0 / 3))) assertEquals(spots.with(at, spot).serialize(), read.with(at, spot))
            }
        }
        assertEquals(PetActionStore.Empty.serialize(), RustPetActions.Empty.serialize())
        assertEquals(PetActionStore.OFFERED, RustPetActions.OFFERED)
    }

    @Test
    fun theFloatingKeyboardIsKotlins() = repeat(RUNS) {
        val (screen, docked, keys) = Triple(random.nextInt(200, 1300), random.nextInt(200, 1300), random.nextInt(900))
        val (bars, room) = random.nextInt(300) to random.nextInt(2400)
        val bounds = FloatingKeyboard.bounds(screen, docked, keys, bars, room)
        assertEquals(bounds, RustFloating.bounds(screen, docked, keys, bars, room))
        val kept = listOf(-1f, Float.NaN, f(1300)).random(random)
        assertEquals(FloatingKeyboard.size(kept, screen, keys, bounds), RustFloating.size(kept, screen, keys, bounds))
        val (old, spot) = FloatingKeyboard.Spot(0.5f, 1f) to FloatingKeyboard.Spot(share().toFloat(), share().toFloat())
        assertEquals(FloatingKeyboard.keptSpot(kept, spot.y, old), RustFloating.keptSpot(kept, spot.y, old))
        val (w, h) = f() + 51 to f() + 51
        val (parentW, parentH) = f(1400) to f(2400)
        val (a, b, c) = Triple(f(), f(), f())
        val bottom = one()
        assertEquals(FloatingKeyboard.growsDown(bottom, a, b, c, b + 1), RustFloating.growsDown(bottom, a, b, c, b + 1))
        assertEquals(FloatingKeyboard.place(spot, w, h, parentW, parentH), RustFloating.place(spot, w, h, parentW, parentH))
        assertEquals(FloatingKeyboard.spot(a, b, w, h, parentW, parentH), RustFloating.spot(a, b, w, h, parentW, parentH))
        assertEquals(FloatingKeyboard.underFinger(a, b, c, a, w, h, parentW, parentH), RustFloating.underFinger(a, b, c, a, w, h, parentW, parentH))
        val to = listOf(0f, w, h).random(random)
        assertEquals(FloatingKeyboard.startScale(w, to), RustFloating.startScale(w, to))
        assertEquals(FloatingKeyboard.pivot(a, w, b, to), RustFloating.pivot(a, w, b, to))
        val (radius, bordered) = random.nextInt(12) to one()
        assertEquals(FloatingKeyboard.cornerDp(radius, bars, keys, bordered), RustFloating.cornerDp(radius, bars, keys, bordered))
        assertEquals(BoardMove.drawnLeft(a, b, c, spot.x), RustFloating.drawnLeft(a, b, c, spot.x))
        assertEquals(BoardMove.drawnWidth(w, spot.x), RustFloating.drawnWidth(w, spot.x))
        val (was, now) = List(2) { orNull { SplitKeyboard.Dock.entries.random(random) } }
        val (set, placed) = (random.nextInt(4) != 0) to (random.nextInt(4) != 0)
        assertEquals(BoardMove.kind(set, placed, was, now), RustFloating.boardMove(set, placed, was, now))
    }

    @Test
    fun itsDragsAreKotlins() = repeat(RUNS / 4) {
        val (kotlin, rust) = FloatingDrag(8f) to RustFloatingDrag(8f)
        val (w, h, parentW) = Triple(300f, 250f, 400f)
        val (room, inset, viewTop) = Triple(listOf(200f, 600f).random(random), random.nextInt(60).toFloat(), 500f)
        listOf(0f, f(40)).random(random).let { kotlin.start(it).also { _ -> rust.start(it) } }
        var top = f(400)
        repeat(20) {
            val (left, dy, bottom) = Triple(f(400), f(90) - 30, one())
            val to = kotlin.move(top, dy, (room - h).coerceAtLeast(0f))
            val spot = FloatingKeyboard.spot(left, to, w, h, parentW, room)
            val at = FloatingKeyboard.place(spot, w, h, parentW, room)
            val drawn = viewTop + (at.second + inset - viewTop)
            rust.move(left, top, dy, w, h, parentW, room, inset, viewTop, bottom)
            assertEquals(listOf(spot.x, spot.y, at.first, at.second), listOf(rust.spotX, rust.spotY, rust.left, rust.top))
            assertEquals(kotlin.inZone, rust.inZone)
            assertEquals(FloatingKeyboard.growsDown(bottom, drawn, drawn + h, inset, inset + room), rust.growsDown)
            top = at.second
        }
    }

    @Test
    fun itsResizeIsKotlins() = repeat(RUNS) {
        val (start, down) = random.nextInt(200, 500) to one()
        val (w, h, keys) = Triple(f() + 60, f() + 60, f(500))
        val bounds = FloatingKeyboard.Bounds(260, 260 + random.nextInt(400))
        val (across, along) = f(1400) to f(2400)
        val kotlin = FloatingKeyboard.Resize(start, 2.6f, w, h, keys, down, bounds, across, along)
        val rust = RustFloatingResize(start, 2.6f, w, h, keys, down, bounds, across, along)
        assertEquals(kotlin.limit(start), rust.limit(start))
        repeat(5) {
            val (dx, dy, bigger) = Triple(f() - 400, f() - 400, one())
            val dp = kotlin.widthDp(dx, dy)
            assertEquals(dp, rust.widthDp(dx, dy))
            assertEquals(kotlin.limit(dp), rust.limit(dp))
            assertEquals(kotlin.limit(start), rust.limit(start))
            assertEquals(kotlin.step(dp, bigger), rust.step(dp, bigger))
        }
    }

    @Test
    fun itsHandlesTouchesAreKotlins() {
        repeat(RUNS) {
            val (kotlin, rust) = GripPress(16f, 300f) to RustGripPress(16f, 300f)
            repeat(6) {
                val (x, y) = f(1000) to f(40)
                val (said, told) = when (random.nextInt(5)) {
                    0, 1 -> kotlin.down(x, y, 1000f) to rust.down(x, y, 1000f)
                    2 -> kotlin.move(x, y) to rust.move(x, y)
                    3 -> kotlin.end() to rust.end()
                    else -> kotlin.fire() to rust.fire()
                }
                assertEquals(said, told)
                assertEquals(kotlin.armed, rust.armed)
            }
        }
        for (action in HandoffTouch.Action.entries) for (id in 1..2) for (tracked in listOf(true, false)) {
            assertEquals(HandoffTouch(1).step(action, id, tracked), RustHandoffTouch(1).step(action, id, tracked))
        }
    }

    @Test
    fun itsSwitchIsKotlins() = repeat(RUNS) {
        val (kotlin, rust) = FloatingSwitch() to RustFloatingSwitch()
        repeat(16) {
            val (x, y, on) = Triple(f(), f(), one())
            val from = FloatingSwitch.Bounds(f(), f(), f(), f())
            val (said, told) = when (random.nextInt(9)) {
                0 -> kotlin.shrinkFrom(from) to rust.shrinkFrom(from)
                1 -> kotlin.grab(x, y, from, on) to rust.grab(x, y, from, on)
                2, 3 -> kotlin.drag(x, y) to rust.drag(x, y)
                4 -> kotlin.drop() to rust.drop()
                5 -> kotlin.laidOut() to rust.laidOut()
                6 -> kotlin.dock(on) to rust.dock(on)
                7 -> kotlin.slideOver() to rust.slideOver()
                else -> kotlin.inputEnded() to rust.inputEnded()
            }
            assertEquals(said, told)
            assertEquals(kotlin.docking, rust.docking)
        }
    }

    @Test
    fun itsButtonIsKotlins() = repeat(RUNS) {
        val (kotlin, rust) = FloatingButtonPlacement() to RustFloatingButton()
        val (w, h, rtl) = Triple(f(200) + 50, f(200) + 50, one())
        val area = FloatingButtonPlacement.Area(listOf(0f, 1080f).random(random), 2400f, 80f, listOf(100f, 2300f).random(random))
        repeat(8) {
            val (x, y) = f(1200) to f(2500)
            val saved = orNull { FloatingButtonPlacement.Spot(share().toFloat(), share().toFloat()) }
            val (said, told) = when (random.nextInt(4)) {
                0 -> kotlin.newField() to rust.newField()
                1 -> kotlin.noCursor(saved, w, h, area, 21f) to rust.noCursor(saved, w, h, area, 21f)
                2 -> kotlin.besideCursor(x, y, w, h, area) to rust.besideCursor(x, y, w, h, area)
                else -> FloatingButtonPlacement.Spot(x, y).let { kotlin.drop(it, area) to rust.drop(it, area) }
            }
            assertEquals(said, told)
            val to = kotlin.clamp(x, y, w, h, area)
            rust.drag(x, y, w, h, area.width, area.height, area.top, area.bottom, rtl)
            assertEquals(FloatingButtonPlacement.toTranslation(to.x, w, area.width, rtl) to to.y, rust.x to rust.y)
            assertEquals(FloatingButtonPlacement.toTranslation(x, w, area.width, rtl), RustFloatingButton.toTranslation(x, w, area.width, rtl))
            assertEquals(FloatingButtonPlacement.toLeft(x, w, area.width, rtl), RustFloatingButton.toLeft(x, w, area.width, rtl))
            val (dx, dy) = f(60) to f(60)
            assertEquals(FloatingButtonPlacement.isDrag(dx, dy, 24f), RustFloatingButton.isDrag(dx, dy, 24f))
            val (by, same) = px(60) to one()
            assertEquals(FloatingButtonPlacement.isScroll(by, 20, 30, 30, same), RustFloatingButton.isScroll(by, 20, 30, 30, same))
        }
    }

    // where the library did not load: no place worked out, the button left where it was rather than at 0, 0
    @Test
    fun itsDragWithoutTheLibraryLeavesItWhereItWas() {
        val rust = RustFloatingButton()
        assertTrue(rust.drag(300f, 900f, 60f, 60f, 1080f, 2400f, 80f, 2300f, false))
        val at = rust.x to rust.y
        TouchLibrary.answerInTests = { false }
        try {
            assertFalse(rust.drag(700f, 1500f, 60f, 60f, 1080f, 2400f, 80f, 2300f, false))
        } finally {
            TouchLibrary.answerInTests = null
        }
        assertEquals(at, rust.x to rust.y)
    }

    @Test
    fun theRoomAndTheMarksMarginComeThroughTheirDoors() {
        // the fallbacks give the same answers: without the library this would pass on them
        assertTrue(TouchLibrary.loaded)
        repeat(RUNS) {
            val (height, top) = random.nextInt(400, 2400) to random.nextInt(0, 120)
            val (bottom, mark) = random.nextInt(0, 200) to random.nextInt(0, 120)
            for (over in listOf(true, false)) {
                val room = height - top - if (over) maxOf(bottom, mark) else bottom + mark
                assertEquals(room.toFloat(), RustFloating.room(height.toFloat(), top.toFloat(), bottom.toFloat(), mark.toFloat(), over))
                assertEquals(if (over) maxOf(bottom - mark, 0) else bottom, RustFloating.markMargin(bottom, mark, over))
            }
        }
    }

    @Test
    fun theMotionAndTheSoundAreKotlins() {
        for (scale in listOf(0f, 0.5f, 1f)) for (off in listOf(true, false)) for (m in Motion.entries) {
            val s = Motion.Settings(scale, off)
            assertEquals(Triple(m.enter(s), m.exit(s), s.animates), Triple(RustMotion.enter(m, s), RustMotion.exit(m, s), RustMotion.animates(s)))
        }
        repeat(RUNS * 2) {
            val (key, system, percent) = Triple(SoundKey.entries.random(random), SoundKey.entries.random(random), random.nextInt(0, 101) * random.nextInt(2))
            val (given, loaded) = List(2) { SoundKey.entries.filterTo(HashSet()) { one() } }
            val theme = random.nextInt(4) != 0
            val told = RustKeySound.choose(key, given, loaded, theme, percent, system)
            val read = if (RustKeySound.ofTheme(told)) KeySoundChoice.Choice.Theme(RustKeySound.key(told), RustKeySound.volume(told)) else KeySoundChoice.Choice.System(RustKeySound.key(told), RustKeySound.volume(told))
            assertEquals(KeySoundChoice.choose(key, given, loaded, theme, percent, system), read)
            assertEquals(KeySoundChoice.systemVolume(percent), RustKeySound.systemVolume(percent))
        }
    }

    private companion object {
        const val RUNS = 400
    }
}
