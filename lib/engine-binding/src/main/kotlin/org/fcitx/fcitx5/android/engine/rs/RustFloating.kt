/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.input.feedback.KeySoundChoice
import org.fcitx.fcitx5.android.input.floating.BoardMove
import org.fcitx.fcitx5.android.input.floating.FloatingButtonPlacement
import org.fcitx.fcitx5.android.input.floating.FloatingButtonPlacement.Area
import org.fcitx.fcitx5.android.input.floating.FloatingDrag
import org.fcitx.fcitx5.android.input.floating.FloatingKeyboard
import org.fcitx.fcitx5.android.input.floating.FloatingKeyboard.Limit
import org.fcitx.fcitx5.android.input.floating.FloatingKeyboard.Spot
import org.fcitx.fcitx5.android.input.floating.FloatingSwitch
import org.fcitx.fcitx5.android.input.floating.GripPress
import org.fcitx.fcitx5.android.input.floating.HandoffTouch
import org.fcitx.fcitx5.android.input.motion.Motion
import org.fcitx.fcitx5.android.scene.rules.SplitKeyboard
import org.fcitx.fcitx5.android.scene.theme.SoundKey

// The floating keyboard and its button, the motion's times and a key's sound by the board crate's `floating`,
// `floating_drag`, `floating_switch`, `floating_button`, `motion` and `key_sound` through floating_door.rs, as ime-core's
// of each name.

private fun doubles(vararg values: Float) = DoubleArray(values.size) { values[it].toDouble() }

private fun worked(op: Int, vararg values: Float): DoubleArray? = if (TouchLibrary.loaded) doubles(*values).also { KeyPolicyDoor.figure(op, it) } else null

private fun flag(on: Boolean) = if (on) 1f else 0f

private fun DoubleArray.spot() = Spot(this[0].toFloat(), this[1].toFloat())

/** [FloatingKeyboard]'s sizes and places; on any thread. Where the library did not load it has its least width, at its room's top left. */
object RustFloating {
    /** [FloatingKeyboard.size]. */
    fun size(keptWidthDp: Float, screenWidthDp: Int, dockedKeysPx: Int, bounds: FloatingKeyboard.Bounds): FloatingKeyboard.Size = KeyPolicyDoor.figures(
        30, keptWidthDp.toDouble(), screenWidthDp.toDouble(), dockedKeysPx.toDouble(), bounds.minDp.toDouble(), bounds.maxDp.toDouble(),
    )?.let { FloatingKeyboard.Size(it[0].toInt(), it[1].toInt(), it[2].toFloat(), it[3].toFloat()) }
        ?: FloatingKeyboard.Size(bounds.minDp, dockedKeysPx, 1f, 1f)

    /** [FloatingKeyboard.bounds]. */
    fun bounds(screenWidthDp: Int, dockedWidthDp: Int, dockedKeysPx: Int, barsPx: Int, roomPx: Int): FloatingKeyboard.Bounds = KeyPolicyDoor.figures(
        31, screenWidthDp.toDouble(), dockedWidthDp.toDouble(), dockedKeysPx.toDouble(), barsPx.toDouble(), roomPx.toDouble(),
    )?.let { FloatingKeyboard.Bounds(it[0].toInt(), it[1].toInt()) } ?: minOf(FloatingKeyboard.MIN_DP, screenWidthDp).let { FloatingKeyboard.Bounds(it, it) }

    /** [FloatingKeyboard.keptSpot]. */
    fun keptSpot(x: Float, y: Float, old: Spot): Spot = worked(32, x, y, old.x, old.y)?.spot() ?: old

    /** [FloatingKeyboard.growsDown]. */
    fun growsDown(handleBottom: Boolean, top: Float, bottom: Float, roomTop: Float, roomBottom: Float): Boolean =
        worked(33, flag(handleBottom), top, bottom, roomTop, roomBottom)?.get(0) == 1.0

    /** [FloatingKeyboard.place]. */
    fun place(spot: Spot, w: Float, h: Float, parentW: Float, parentH: Float): Pair<Float, Float> =
        worked(34, spot.x, spot.y, w, h, parentW, parentH)?.let { it[0].toFloat() to it[1].toFloat() } ?: (0f to 0f)

    /** The height it moves in, px below [topInset]; [overBar]: the docking zone's mark over the system bar, not above it. */
    fun room(windowHeight: Float, topInset: Float, bottomInset: Float, mark: Float, overBar: Boolean): Float =
        worked(26, windowHeight, topInset, bottomInset, mark, flag(overBar))?.get(0)?.toFloat()
            ?: (windowHeight - topInset - if (overBar) maxOf(bottomInset, mark) else bottomInset + mark)

    /** The docking zone mark's margin above the window's bottom: right under the keyboard's lowest place. */
    fun markMargin(bottomInset: Int, mark: Int, overBar: Boolean): Int =
        worked(27, bottomInset.toFloat(), mark.toFloat(), flag(overBar))?.get(0)?.toInt()
            ?: if (overBar) maxOf(bottomInset - mark, 0) else bottomInset

    /** [FloatingKeyboard.spot]. */
    fun spot(left: Float, top: Float, w: Float, h: Float, parentW: Float, parentH: Float): Spot =
        worked(35, left, top, w, h, parentW, parentH)?.spot() ?: FloatingKeyboard.DEFAULT

    /** [FloatingKeyboard.underFinger]. */
    @Suppress("LongParameterList")
    fun underFinger(fingerX: Float, fingerY: Float, gripX: Float, gripY: Float, w: Float, h: Float, parentW: Float, room: Float): Spot =
        worked(36, fingerX, fingerY, gripX, gripY, w, h, parentW, room)?.spot() ?: FloatingKeyboard.DEFAULT

    /** [FloatingKeyboard.startScale]. */
    fun startScale(fromSize: Float, toSize: Float): Float = worked(37, fromSize, toSize, 0f)?.get(0)?.toFloat() ?: 1f

    /** [FloatingKeyboard.pivot]. */
    fun pivot(from: Float, fromSize: Float, to: Float, toSize: Float): Float = worked(38, from, fromSize, to, toSize)?.get(0)?.toFloat() ?: 0f

    /** [FloatingKeyboard.cornerDp]. */
    fun cornerDp(keyRadius: Int, hMargin: Int, vMargin: Int, bordered: Boolean): Int =
        KeyPolicyDoor.figures(39, keyRadius.toDouble(), hMargin.toDouble(), vMargin.toDouble(), figure(bordered))?.get(0)?.toInt() ?: 0

    /** [BoardMove.kind]; none where the library did not load. */
    fun boardMove(bySetting: Boolean, placed: Boolean, was: SplitKeyboard.Dock?, now: SplitKeyboard.Dock?): BoardMove.Kind = BoardMove.Kind.entries[
        KeyPolicyDoor.figures(40, figure(bySetting), figure(placed), was?.ordinal?.toDouble() ?: -1.0, now?.ordinal?.toDouble() ?: -1.0)?.get(0)?.toInt() ?: 0,
    ]

    /** [BoardMove.drawnLeft]. */
    fun drawnLeft(left: Float, translationX: Float, pivotX: Float, scaleX: Float): Float = worked(41, left, translationX, pivotX, scaleX)?.get(0)?.toFloat() ?: left

    /** [BoardMove.drawnWidth]. */
    fun drawnWidth(width: Float, scaleX: Float): Float = worked(42, width, scaleX, 0f)?.get(0)?.toFloat() ?: width
}

/** [FloatingDrag], with the keyboard's place of each move ([FloatingKeyboard.spot], [place][FloatingKeyboard.place], [growsDown][FloatingKeyboard.growsDown]): one crossing a move; main thread only. It goes where the finger does where the library did not load. */
class RustFloatingDrag(slop: Float) {
    private val kept = KeyPolicyDoor.Kept(51) { number(slop) }
    private val figures = DoubleArray(FIGURES)

    /** [FloatingDrag.inZone]. */
    var inZone = false
        private set

    /** Where the last [move] put it: a share of its room each way, then in it; and whether a resize would grow it down. */
    var spotX = 0f
        private set
    var spotY = 0f
        private set
    var left = 0f
        private set
    var top = 0f
        private set
    var growsDown = false
        private set

    /** [FloatingDrag.start]. */
    fun start(slack: Float = 0f) {
        figures[0] = slack.toDouble()
        kept.work(0, figures)
        inZone = false
    }

    /** [FloatingDrag.move] from [top] in the [room] by [dy], a keyboard [w] by [h] at [left]. [topInset]: the room's top in the parent; [viewTop]: the keyboard's laid out. */
    @Suppress("LongParameterList")
    fun move(left: Float, top: Float, dy: Float, w: Float, h: Float, parentW: Float, room: Float, topInset: Float, viewTop: Float, handleBottom: Boolean) {
        val f = figures
        f[0] = left.toDouble()
        f[1] = top.toDouble()
        f[2] = dy.toDouble()
        f[3] = w.toDouble()
        f[4] = h.toDouble()
        f[5] = parentW.toDouble()
        f[6] = room.toDouble()
        f[7] = topInset.toDouble()
        f[8] = viewTop.toDouble()
        f[9] = figure(handleBottom)
        this.left = left
        this.top = top + dy
        if (!kept.work(1, f)) return
        spotX = f[0].toFloat()
        spotY = f[1].toFloat()
        this.left = f[2].toFloat()
        this.top = f[3].toFloat()
        inZone = f[4] != 0.0
        growsDown = f[5] != 0.0
    }

    private companion object {
        const val FIGURES = 10
    }
}

/** [FloatingKeyboard.Resize], one crossing a move of the finger; main thread only. It stays its size where the library did not load. */
@Suppress("LongParameterList")
class RustFloatingResize(
    startWidthDp: Int, density: Float, widthPx: Float, heightPx: Float, keysHeightPx: Float, down: Boolean, bounds: FloatingKeyboard.Bounds, acrossPx: Float,
    alongPx: Float,
) {
    private val kept = KeyPolicyDoor.Kept(52) {
        number(startWidthDp).number(density).number(widthPx).number(heightPx).number(keysHeightPx).flag(down).number(acrossPx).number(alongPx)
        number(bounds.minDp).number(bounds.maxDp)
    }

    // the last width asked of, and its limit
    private var last = ofWidth(startWidthDp)

    private fun ofWidth(dp: Int) = kept.told(2, dp.toLong(), 0, dp.toLong() shl Int.SIZE_BITS)

    /** [FloatingKeyboard.Resize.widthDp]. */
    fun widthDp(dx: Float, dy: Float): Int {
        last = kept.told(0, floats(dx, dy), 0, last)
        return last.first
    }

    /** [FloatingKeyboard.Resize.step]. */
    fun step(nowDp: Int, bigger: Boolean): Int {
        last = kept.told(1, nowDp.toLong(), if (bigger) 1 else 0, last)
        return last.first
    }

    /** [FloatingKeyboard.Resize.limit]. */
    fun limit(widthDp: Int): Limit {
        if (last.first != widthDp) last = ofWidth(widthDp)
        return Limit.entries[last.second]
    }
}

/** [GripPress]; main thread only. Never armed where the library did not load. */
class RustGripPress(slop: Float, gripWidth: Float) {
    private val kept = KeyPolicyDoor.Kept(53) { number(slop).number(gripWidth) }

    /** [GripPress.armed]. */
    var armed = false
        private set

    private fun told(op: Int, at: Long = 0, width: Long = 0) {
        armed = kept.told(op, at, width, 0) == 1L
    }

    /** [GripPress.down]. */
    fun down(x: Float, y: Float, stripWidth: Float): Boolean {
        told(0, floats(x, y), floats(stripWidth, 0f))
        return armed
    }

    /** [GripPress.move]. */
    fun move(x: Float, y: Float) {
        if (armed) told(1, floats(x, y))
    }

    /** [GripPress.end]. */
    fun end() = told(2)

    /** [GripPress.fire]. */
    fun fire(): Boolean {
        armed = false
        return kept.told(3, 0, 0, 0) == 1L
    }
}

/** [FloatingSwitch]; main thread only. Where the library did not load it docks at once. */
class RustFloatingSwitch {
    private val kept = KeyPolicyDoor.Kept(54)

    /** [FloatingSwitch.docking]. */
    var docking = false
        private set

    // nothing waits for a layout and nothing slides: a drag is the keyboard's own, not asked of at each move
    private var idle = true

    private fun told(op: Int, a: Long = 0, b: Long = 0, c: Long = 0, none: Long = 0): Int {
        val told = kept.told(op, a, b, IDLE or none, c)
        docking = told and DOCKING != 0L
        idle = told and IDLE != 0L
        return (told and ANSWER).toInt()
    }

    private fun from(op: Int, x: Float, y: Float, from: FloatingSwitch.Bounds) {
        told(op, floats(x, y), floats(from.left, from.top), floats(from.width, from.height))
    }

    /** [FloatingSwitch.shrinkFrom]. */
    fun shrinkFrom(from: FloatingSwitch.Bounds) = from(0, 0f, 0f, from)

    /** [FloatingSwitch.grab]. */
    fun grab(x: Float, y: Float, from: FloatingSwitch.Bounds, ended: Boolean = false) = from(if (ended) 2 else 1, x, y, from)

    /** [FloatingSwitch.drag]. */
    fun drag(dx: Float, dy: Float): Boolean = idle || told(3, floats(dx, dy)) == 1

    /** [FloatingSwitch.drop]. */
    fun drop(): Boolean = told(4, none = 1) == 1

    /** [FloatingSwitch.laidOut]. */
    fun laidOut(): FloatingSwitch.Layout = when (told(5)) {
        0 -> FloatingSwitch.Layout.Spot
        1 -> FloatingSwitch.Layout.Sliding
        else -> kept.call(0)?.run {
            val (underFinger, ended) = flag() to flag()
            val at = all { text()!!.toFloat() }
            FloatingSwitch.Layout.Placed(FloatingSwitch.Grab(at[0], at[1], FloatingSwitch.Bounds(at[2], at[3], at[4], at[5]), underFinger, ended))
        } ?: FloatingSwitch.Layout.Spot
    }

    /** [FloatingSwitch.dock]. */
    fun dock(animates: Boolean): FloatingSwitch.Dock = FloatingSwitch.Dock.entries[told(6, if (animates) 1 else 0)]

    /** [FloatingSwitch.slideOver]. */
    fun slideOver(): Boolean = told(7) == 1

    /** [FloatingSwitch.inputEnded]. */
    fun inputEnded() {
        told(8)
    }

    private companion object {
        const val ANSWER = 15L
        const val DOCKING = 16L
        const val IDLE = 32L
    }
}

/** [HandoffTouch]: its few answers are asked for once, none at a move. The drag ends where the library did not load. */
class RustHandoffTouch(val pointerId: Int) {
    /** [HandoffTouch.step]. */
    fun step(action: HandoffTouch.Action, actionPointerId: Int, tracked: Boolean): HandoffTouch.Step {
        val own = actionPointerId == pointerId
        return STEPS?.get(action.ordinal * 4 + (if (own) 2 else 0) + if (tracked) 1 else 0) ?: HandoffTouch.Step.End
    }

    private companion object {
        val STEPS: List<HandoffTouch.Step>? by lazy { KeyPolicyDoor.ask(107) {}?.all { HandoffTouch.Step.entries[number()] } }
    }
}

/** [FloatingButtonPlacement]; main thread only. At its parent's top left where the library did not load. */
class RustFloatingButton {
    private val kept = KeyPolicyDoor.Kept(55)

    private fun worked(op: Int, vararg values: Float): DoubleArray? = doubles(*values).takeIf { kept.work(op, it) }

    private fun DoubleArray.at(i: Int = 0) = FloatingButtonPlacement.Spot(this[i].toFloat(), this[i + 1].toFloat())

    /** [FloatingButtonPlacement.newField]. */
    fun newField() {
        worked(0, 0f, 0f, 0f)
    }

    /** [FloatingButtonPlacement.noCursor]. */
    fun noCursor(saved: FloatingButtonPlacement.Spot?, w: Float, h: Float, area: Area, margin: Float): FloatingButtonPlacement.Spot =
        worked(1, flag(saved != null), saved?.x ?: 0f, saved?.y ?: 0f, w, h, area.width, area.height, area.top, area.bottom, margin)?.at() ?: CORNER

    /** [FloatingButtonPlacement.besideCursor]. */
    fun besideCursor(x: Float, y: Float, w: Float, h: Float, area: Area): FloatingButtonPlacement.Spot =
        worked(2, x, y, w, h, area.width, area.height, area.top, area.bottom)?.at() ?: CORNER

    /** [FloatingButtonPlacement.drop]. */
    fun drop(at: FloatingButtonPlacement.Spot, area: Area): FloatingButtonPlacement.Spot? =
        worked(3, at.x, at.y, area.width, area.height, area.top, area.bottom)?.let { if (it[0] != 0.0) it.at(1) else null }

    private val dragged = DoubleArray(DRAGGED)

    /**
     * [FloatingButtonPlacement.clamp] as [toTranslation], at every move of the finger: [x] and [y] are then where. False
     * where the library did not load: no place, the button left where it is rather than at [x], [y]'s 0.
     */
    @Suppress("LongParameterList")
    fun drag(left: Float, top: Float, w: Float, h: Float, parentWidth: Float, parentHeight: Float, areaTop: Float, areaBottom: Float, rtl: Boolean): Boolean {
        if (!TouchLibrary.loaded) return false
        val f = dragged
        f[0] = left.toDouble()
        f[1] = top.toDouble()
        f[2] = w.toDouble()
        f[3] = h.toDouble()
        f[4] = parentWidth.toDouble()
        f[5] = parentHeight.toDouble()
        f[6] = areaTop.toDouble()
        f[7] = areaBottom.toDouble()
        f[8] = figure(rtl)
        KeyPolicyDoor.figure(43, f)
        x = f[0].toFloat()
        y = f[1].toFloat()
        return true
    }

    var x = 0f
        private set
    var y = 0f
        private set

    companion object {
        private const val DRAGGED = 9
        private val CORNER = FloatingButtonPlacement.Spot(0f, 0f)

        /** [FloatingButtonPlacement.isDrag]. */
        fun isDrag(dx: Float, dy: Float, slop: Float): Boolean = worked(44, dx, dy, slop)?.get(0) == 1.0

        /** [FloatingButtonPlacement.toLeft]. */
        fun toLeft(tX: Float, w: Float, parentWidth: Float, rtl: Boolean): Float = worked(45, tX, w, parentWidth, flag(rtl))?.get(0)?.toFloat() ?: tX

        /** [FloatingButtonPlacement.toTranslation]. */
        fun toTranslation(left: Float, w: Float, parentWidth: Float, rtl: Boolean): Float = worked(46, left, w, parentWidth, flag(rtl))?.get(0)?.toFloat() ?: left

        /** [FloatingButtonPlacement.isScroll]. */
        fun isScroll(dx: Int, dy: Int, w: Int, h: Int, sameSize: Boolean): Boolean =
            KeyPolicyDoor.figures(47, dx.toDouble(), dy.toDouble(), w.toDouble(), h.toDouble(), figure(sameSize))?.get(0) == 1.0
    }
}

/** [Motion]'s times; on any thread. Nothing moves where the library did not load. */
object RustMotion {
    private fun of(motion: Motion, settings: Motion.Settings, at: Int) =
        KeyPolicyDoor.figures(48, motion.ordinal.toDouble(), settings.systemScale.toDouble(), figure(settings.disabled))?.get(at)

    /** [Motion.enter]. */
    fun enter(motion: Motion, settings: Motion.Settings): Long = of(motion, settings, 0)?.toLong() ?: 0

    /** [Motion.exit]. */
    fun exit(motion: Motion, settings: Motion.Settings): Long = of(motion, settings, 1)?.toLong() ?: 0

    /** [Motion.Settings.animates]. */
    fun animates(settings: Motion.Settings): Boolean = of(Motion.Short, settings, 2) == 1.0
}

/** [KeySoundChoice], asked at every key: one crossing, in numbers; on any thread. The system's click where the library did not load. */
object RustKeySound {
    // [SoundKey]'s ordinals are the scene crate's, held by RustFloatingTest
    private val KEYS = SoundKey.entries

    private fun bits(keys: Set<SoundKey>): Int {
        var bits = 0
        if (keys.isNotEmpty()) for (i in KEYS.indices) if (KEYS[i] in keys) bits = bits or (1 shl i)
        return bits
    }

    /** [KeySoundChoice.choose], as [ofTheme], [key] and [volume] read it. */
    @Suppress("LongParameterList")
    fun choose(key: SoundKey, given: Set<SoundKey>, loaded: Set<SoundKey>, fromTheme: Boolean, volumePercent: Int, system: SoundKey = key): Long =
        if (TouchLibrary.loaded) sound(key.ordinal, if (fromTheme) bits(given) else 0, bits(loaded), volumePercent, system.ordinal)
        else (system.ordinal.toLong() shl Int.SIZE_BITS) or (KeySoundChoice.SYSTEM_VOLUME.toRawBits().toLong() and 0xFFFFFFFFL)

    fun ofTheme(choice: Long): Boolean = choice shr THEME != 0L

    fun key(choice: Long): SoundKey = KEYS[choice.first and 0xFF]

    fun volume(choice: Long): Float = Float.fromBits(choice.second)

    /** [KeySoundChoice.systemVolume]. */
    fun systemVolume(percent: Int): Float = if (TouchLibrary.loaded) system(percent) else KeySoundChoice.SYSTEM_VOLUME

    private const val THEME = 40

    @JvmStatic private external fun sound(key: Int, given: Int, loaded: Int, percent: Int, system: Int): Long
    @JvmStatic private external fun system(percent: Int): Float
}
