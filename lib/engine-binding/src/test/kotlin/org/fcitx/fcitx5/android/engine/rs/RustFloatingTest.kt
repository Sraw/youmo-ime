/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import kotlin.random.Random
import org.fcitx.fcitx5.android.input.UndoChipPlacement.Box
import org.fcitx.fcitx5.android.input.floating.FloatingButtonPlacement
import org.fcitx.fcitx5.android.input.floating.FloatingKeyboard
import org.fcitx.fcitx5.android.input.floating.FloatingSwitch
import org.fcitx.fcitx5.android.input.floating.HandoffTouch
import org.fcitx.fcitx5.android.input.motion.Motion
import org.fcitx.fcitx5.android.input.pet.PetActionStore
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
import org.junit.Rule
import org.junit.Test

/** floating_door.rs's doors; the rules themselves are held by the golden files of their crates' own tests. */
class RustFloatingTest {
    @get:Rule
    val t = Told()

    private val random = Random(17)

    private fun one() = random.nextBoolean()

    private fun <T> orNull(of: () -> T): T? = if (random.nextInt(4) == 0) null else of()

    private fun px(most: Int = 900) = random.nextInt(-50, most)

    /** Fractions too, as a raw move's. */
    private fun f(most: Int = 900) = random.nextInt(-50 * 8, most * 8) / 8f

    private fun share() = random.nextDouble(-1.2, 1.2)

    @Test
    fun thePetsPlace() = repeat(RUNS) {
        val keys = Box(px(100), px(2000), 700 + px(400), 2400)
        val (roomTop, size, sinkMax) = Triple(px(1200), random.nextInt(40, 400), random.nextInt(40))
        val rust = RustPetRoom(keys, roomTop, size, sinkMax)
        val (theme, spot, ltr) = Triple(PetPlacement.Theme(one(), px(300), random.nextInt(60)), orNull { PetPlacement.Spot(share(), share()) }, one())
        val (dock, barSize) = PetPlacement.Dock(px(50), 700 + px(400), random.nextInt(160), random.nextInt(12)) to random.nextInt(40, 120)
        val to = rust.place(theme, spot, ltr, dock, barSize)
        t += to.place
        val own = if (to.place is PetPlacement.BarEnd) barSize else size
        t += to.barRoom
        if (to.place is PetPlacement.BarEnd) t += to.barLeft
        val (left, top, snap) = Triple(px(1200), px(2400), random.nextInt(40))
        t += rust.spot(left, top, snap)
        rust.drag(left, top)
        t += rust.x to rust.y
        val from = PetPlacement.Spot(share().coerceIn(0.0, 1.0), share().coerceIn(-1.0, 1.0))
        val (dx, dy) = random.nextInt(-1, 2) to random.nextInt(-1, 2)
        t += rust.nudged(from, dx, dy)
        val (x, y) = f(1200) to f(2400)
        t += RustPetRoom.covers(keys, x, y, y + 40)
    }

    @Test
    fun thePetsTouches() = repeat(60) {
        val (slop, hold, double) = Triple(16f, 400L, 300L)
        val rust = RustPetTouch(slop, hold, double)
        var now = 10_000L
        repeat(300) {
            now += listOf(1L, 30L, 150L, 299L, 300L, 301L, 400L, 900L).random(random)
            val edge = PetTouchOwner.Edge.entries.random(random)
            val (pointers, id) = random.nextInt(1, 4) to random.nextInt(3)
            val (x, y) = random.nextInt(60).toFloat() to random.nextInt(20).toFloat()
            // as the input view tells it: what arrives, the pet's own view within, then what was handed on
            if (one()) {
                rust.arriving(edge, pointers)
                val told = when (edge) {
                    PetTouchOwner.Edge.DOWN, PetTouchOwner.Edge.POINTER_DOWN -> {
                        val (drawn, takes, where) = Triple(random.nextInt(5) != 0, one(), PetTouchOwner.Where.entries.random(random))
                        rust.down(now, x, y, id, drawn && takes, where)
                    }
                    PetTouchOwner.Edge.MOVE -> rust.move(x, y)
                    PetTouchOwner.Edge.UP, PetTouchOwner.Edge.POINTER_UP -> one().let { d -> rust.up(now, x, y, d) }
                    PetTouchOwner.Edge.CANCEL -> rust.cancel()
                }
                t += told
                val on = if (edge == PetTouchOwner.Edge.MOVE || edge == PetTouchOwner.Edge.CANCEL) PetTouchOwner.NONE else id
                t += rust.handedOn(edge, on, now)
            } else {
                val told = when (random.nextInt(4)) {
                    0 -> rust.key(now)
                    1 -> rust.timeout(now)
                    2 -> one().let { l -> rust.held(now, l) }
                    else -> rust.running { rust.key(now) }
                }
                t += told
            }
            t += rust.finger to rust.lifted
        }
        for (where in PetTouchOwner.Where.entries) repeat(8) { b ->
            val (faded, writes, set) = Triple(b and 1 != 0, b and 2 != 0, b and 4 != 0)
            t += RustPetTouch.takes(where, faded, writes, set)
        }
    }

    @Test
    fun aSecondTapOnThePetIsADouble() {
        for (apart in 298L..302L) {
            val rust = RustPetTouch(16f, 400, 300)
            // by when the second comes down, however long it stays
            val acts = listOf(950L to 1000L, 1000L + apart to 1100L + apart).map { (down, up) ->
                t += rust.down(down, 5f, 5f, 0, true, PetTouchOwner.Where.entries[0])
                rust.up(up, 5f, 5f, true)
            }
            assertEquals("$apart ms", listOf(PetTouchGate.Act.WAIT, if (apart <= 300) PetTouchGate.Act.DOUBLE else PetTouchGate.Act.WAIT), acts)
        }
    }

    @Test
    fun thePetsCells() = repeat(RUNS / 4) {
        val (columns, rows) = random.nextInt(1, 12) to random.nextInt(1, 12)
        val drawn = BooleanArray(columns * rows) { random.nextInt(3) != 0 }
        val hit = RustPetHit.of(columns, rows, drawn)
        val cells = hit.cells
        t += hit.cells
        repeat(9) {
            val (x, y) = f(100) to f(100)
            t += hit.drawn(8, x, y)
        }
    }

    @Test
    fun thePetsSettings() {
        val texts = listOf(null, "", "@1", "@2\ntap\tclear", "@1\ntap\tclipboard\nswipe\tnone\nlater\tthing", "﻿@1\r\nport-docked\t0.5\t-0.25\r\nland-floating\tx\t1", "@1\nport-docked\t2\t0.1\t9")
        for (text in texts) {
            val rust = RustPetActions.parse(text)
            fun tell(r: RustPetActions) {
                t += listOf(r.newer, r.isEmpty, r.serialize(), PetActionStore.Gesture.entries.map { r[it] })
            }
            tell(rust)
            for (g in PetActionStore.Gesture.entries) for (c in listOf(null, KeyCommand.Clear, KeyCommand.SwipeSelect)) tell(rust.with(g, c))
            val read = RustPetSpots(text)
            t += listOf(read.newer, read.isEmpty, read.cleared())
            for (b in 0..3) {
                val at = PetSpotStore.Where(b and 1 != 0, b and 2 != 0)
                t += read[at]
                for (spot in listOf(null, PetPlacement.Spot(0.123456, -1.0 / 3))) t += read.with(at, spot)
            }
        }
        t += RustPetActions.Empty.serialize()
        t += RustPetActions.OFFERED
    }

    @Test
    fun theFloatingKeyboard() = repeat(RUNS) {
        val (screen, docked, keys) = Triple(random.nextInt(200, 1300), random.nextInt(200, 1300), random.nextInt(900))
        val (bars, room) = random.nextInt(300) to random.nextInt(2400)
        val bounds = RustFloating.bounds(screen, docked, keys, bars, room)
        t += bounds
        val kept = listOf(-1f, Float.NaN, f(1300)).random(random)
        t += RustFloating.size(kept, screen, keys, bounds)
        val (old, spot) = FloatingKeyboard.Spot(0.5f, 1f) to FloatingKeyboard.Spot(share().toFloat(), share().toFloat())
        t += RustFloating.keptSpot(kept, spot.y, old)
        val (w, h) = f() + 51 to f() + 51
        val (parentW, parentH) = f(1400) to f(2400)
        val (a, b, c) = Triple(f(), f(), f())
        val bottom = one()
        t += RustFloating.growsDown(bottom, a, b, c, b + 1)
        t += RustFloating.place(spot, w, h, parentW, parentH)
        t += RustFloating.spot(a, b, w, h, parentW, parentH)
        t += RustFloating.underFinger(a, b, c, a, w, h, parentW, parentH)
        val to = listOf(0f, w, h).random(random)
        t += RustFloating.startScale(w, to)
        t += RustFloating.pivot(a, w, b, to)
        val (radius, bordered) = random.nextInt(12) to one()
        t += RustFloating.cornerDp(radius, bars, keys, bordered)
        t += RustFloating.drawnLeft(a, b, c, spot.x)
        t += RustFloating.drawnWidth(w, spot.x)
        val (was, now) = List(2) { orNull { SplitKeyboard.Dock.entries.random(random) } }
        val (set, placed) = (random.nextInt(4) != 0) to (random.nextInt(4) != 0)
        t += RustFloating.boardMove(set, placed, was, now)
    }

    @Test
    fun itsDrags() = repeat(RUNS / 4) {
        val rust = RustFloatingDrag(8f)
        val (w, h, parentW) = Triple(300f, 250f, 400f)
        val (room, inset, viewTop) = Triple(listOf(200f, 600f).random(random), random.nextInt(60).toFloat(), 500f)
        listOf(0f, f(40)).random(random).let(rust::start)
        var top = f(400)
        repeat(20) {
            val (left, dy, bottom) = Triple(f(400), f(90) - 30, one())
            rust.move(left, top, dy, w, h, parentW, room, inset, viewTop, bottom)
            t += listOf(rust.spotX, rust.spotY, rust.left, rust.top)
            t += rust.inZone
            t += rust.growsDown
            top = rust.top
        }
    }

    @Test
    fun itsResize() = repeat(RUNS) {
        val (start, down) = random.nextInt(200, 500) to one()
        val (w, h, keys) = Triple(f() + 60, f() + 60, f(500))
        val bounds = FloatingKeyboard.Bounds(260, 260 + random.nextInt(400))
        val (across, along) = f(1400) to f(2400)
        val rust = RustFloatingResize(start, 2.6f, w, h, keys, down, bounds, across, along)
        t += rust.limit(start)
        repeat(5) {
            val (dx, dy, bigger) = Triple(f() - 400, f() - 400, one())
            val dp = rust.widthDp(dx, dy)
            t += rust.widthDp(dx, dy)
            t += rust.limit(dp)
            t += rust.limit(start)
            t += rust.step(dp, bigger)
        }
    }

    @Test
    fun itsHandlesTouches() {
        repeat(RUNS) {
            val rust = RustGripPress(16f, 300f)
            repeat(6) {
                val (x, y) = f(1000) to f(40)
                val told = when (random.nextInt(5)) {
                    0, 1 -> rust.down(x, y, 1000f)
                    2 -> rust.move(x, y)
                    3 -> rust.end()
                    else -> rust.fire()
                }
                t += told
                t += rust.armed
            }
        }
        for (action in HandoffTouch.Action.entries) for (id in 1..2) for (tracked in listOf(true, false)) {
            t += RustHandoffTouch(1).step(action, id, tracked)
        }
    }

    @Test
    fun itsSwitch() = repeat(RUNS) {
        val rust = RustFloatingSwitch()
        repeat(16) {
            val (x, y, on) = Triple(f(), f(), one())
            val from = FloatingSwitch.Bounds(f(), f(), f(), f())
            val told = when (random.nextInt(9)) {
                0 -> rust.shrinkFrom(from)
                1 -> rust.grab(x, y, from, on)
                2, 3 -> rust.drag(x, y)
                4 -> rust.drop()
                5 -> rust.laidOut()
                6 -> rust.dock(on)
                7 -> rust.slideOver()
                else -> rust.inputEnded()
            }
            t += told
            t += rust.docking
        }
    }

    @Test
    fun itsButton() = repeat(RUNS) {
        val rust = RustFloatingButton()
        val (w, h, rtl) = Triple(f(200) + 50, f(200) + 50, one())
        val area = FloatingButtonPlacement.Area(listOf(0f, 1080f).random(random), 2400f, 80f, listOf(100f, 2300f).random(random))
        repeat(8) {
            val (x, y) = f(1200) to f(2500)
            val saved = orNull { FloatingButtonPlacement.Spot(share().toFloat(), share().toFloat()) }
            val told = when (random.nextInt(4)) {
                0 -> rust.newField()
                1 -> rust.noCursor(saved, w, h, area, 21f)
                2 -> rust.besideCursor(x, y, w, h, area)
                else -> FloatingButtonPlacement.Spot(x, y).let { rust.drop(it, area) }
            }
            t += told
            rust.drag(x, y, w, h, area.width, area.height, area.top, area.bottom, rtl)
            t += rust.x to rust.y
            t += RustFloatingButton.toTranslation(x, w, area.width, rtl)
            t += RustFloatingButton.toLeft(x, w, area.width, rtl)
            val (dx, dy) = f(60) to f(60)
            t += RustFloatingButton.isDrag(dx, dy, 24f)
            val (by, same) = px(60) to one()
            t += RustFloatingButton.isScroll(by, 20, 30, 30, same)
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
                assertEquals(room.toFloat(), RustFloating.room(height.toFloat(), top.toFloat(), bottom.toFloat(), mark.toFloat(), over), 0f)
                t += RustFloating.markMargin(bottom, mark, over)
            }
        }
    }

    @Test
    fun theMotionAndTheSound() {
        for (scale in listOf(0f, 0.5f, 1f)) for (off in listOf(true, false)) for (m in Motion.entries) {
            val s = Motion.Settings(scale, off)
            t += Triple(RustMotion.enter(m, s), RustMotion.exit(m, s), RustMotion.animates(s))
        }
        repeat(RUNS * 2) {
            val (key, system, percent) = Triple(SoundKey.entries.random(random), SoundKey.entries.random(random), random.nextInt(0, 101) * random.nextInt(2))
            val (given, loaded) = List(2) { SoundKey.entries.filterTo(HashSet()) { one() } }
            val theme = random.nextInt(4) != 0
            val told = RustKeySound.choose(key, given, loaded, theme, percent, system)
            t += "${if (RustKeySound.ofTheme(told)) "Theme" else "System"}(key=${RustKeySound.key(told)}, volume=${RustKeySound.volume(told)})"
            t += RustKeySound.systemVolume(percent)
        }
    }

    private companion object {
        const val RUNS = 400
    }
}
