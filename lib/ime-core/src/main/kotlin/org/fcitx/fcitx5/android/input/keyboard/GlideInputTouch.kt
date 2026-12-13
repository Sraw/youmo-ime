/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import org.fcitx.fcitx5.android.engine.glide.GlideLayout

/**
 * Glide typing on a keyboard's letters ([GlideGesture]): while it glides the keys have none of the touch,
 * cancelled as it starts. Where [Port.strokes] says so the touch is a stroke (笔画筛选) instead, started far
 * sooner; lifted short of [Port.strokeLift] it was a tap ([Port.tapKey]); lifted quick and short it waits a moment ([wakeAt]):
 * a letter down meanwhile tells, by what its own touch turns out to be, a tap or another stroke. Where [Port.writes] says so, a touch down in the letter area
 * ([Port.writingArea]) is ink written there, before any glide or stroke filter.
 *
 * With a [trace] each touch down on a letter is logged ([Port.log]) for the stroke threshold. Its keys are
 * [P], placed by [Port.place].
 */
class GlideInputTouch<P>(
    down: Float,
    /** In the keyboard's pixels: its keys cancelled before their swipe or long press. */
    private val strokeStart: Float,
    private val trace: StrokeTapTrace?,
    /** The keyboard's name in the trace. */
    private val traced: String,
    private val port: Port<P>,
) {
    /** The keyboard's side; read at each touch. Places and coordinates are in the keyboard's pixels. */
    interface Port<P> {
        /** An input method that reads one, the setting on, a field where words are typed. */
        val enabled: Boolean

        /** Where the scene draws it: the nine keys' several on one. */
        fun letters(): List<Pair<Char, P>>

        /** Empty where it is nowhere now. */
        fun place(key: P, out: Box)

        val longPressMillis: Long
        val strokes: Boolean
        fun stroked(path: FloatArray)

        /** In pixels (笔画筛选灵敏度); this oracle's alone, the board crate goes by [strokeLiftLevel]. */
        val strokeLift: Float

        /** 笔画筛选灵敏度 as stored, by `StrokeLift`'s order: the board crate makes it pixels of the pressed key's height. */
        val strokeLiftLevel: Int get() = 1

        /** Pixels per dp, for the board crate's bounds on [strokeLiftLevel]. */
        val density: Float get() = 1f

        /** The key at a down never starts a stroke (只从没有下滑命令的键起笔); the board crate's alone. */
        fun keyOnly(x: Float, y: Float): Boolean = false

        /** A stroke lifted short of [strokeLift]. */
        fun tapKey(x: Float, y: Float)

        /** Besides the letters (九键's 1), by their cells: the gap between one and a letter goes as between two letters. */
        fun strokeKeys(): List<P>

        /** The user's own swipe ways of the key at a stroke's down ([KeySwipe.ownWays]), which a stroke along gives way to. */
        fun ownWays(x: Float, y: Float): KeySwipe.Ways

        /** A key's own swipe holds its touch now (滑选, a menu it opened): no glide nor stroke takes the touch from it. */
        val keyHolds: Boolean

        val ink: Ink?
        val writes: Boolean

        /** The letters' hit areas and Shift's. */
        fun writingArea(x: Float, y: Float): Boolean
        fun glided(path: FloatArray, layout: GlideLayout)
        fun log(line: String)
    }

    /** Ink written on the keys. */
    interface Ink {
        val loadable: Boolean
        fun down(x: Float, y: Float)
        fun move(x: Float, y: Float)
        fun up(time: Long)

        /** The strokes before still end their piece. */
        fun cancel()
    }

    /**
     * One touch event in Android's MotionEvent shape; [index] is the pointer that went down or up. A platform that
     * hands over several changed touches at once (UIKit's touchesBegan, ArkUI's changedTouches) splits them into
     * one event per finger, each with every finger still down in it. [Action.DOWN] is the first finger alone, the
     * rest [Action.POINTER_DOWN]; likewise [Action.UP] is the last lift, the rest [Action.POINTER_UP].
     * [historySize] is 0 where the platform keeps no places between events.
     */
    interface Event {
        val action: Action
        val index: Int
        val time: Long
        val historySize: Int
        fun id(i: Int): Int
        fun x(i: Int): Float
        fun y(i: Int): Float
        fun historicalX(i: Int, h: Int): Float
        fun historicalY(i: Int, h: Int): Float

        /** -1 where [id] is not in it. */
        fun indexOf(id: Int): Int
    }

    enum class Action { DOWN, POINTER_DOWN, MOVE, POINTER_UP, UP, CANCEL, OTHER }

    /** What becomes of an event: [KEYS] the keys' (kept all the same where [KEYS_KEPT]), else the glide's, [REDRAW] it drawn anew. */
    enum class Out { TAKEN, REDRAW, KEYS, KEYS_KEPT, CANCEL_KEYS }

    /** An integer rectangle, as Android's Rect reads one: in the platform's pixels, rounded by its side (iOS's points scaled first). */
    class Box {
        var left = 0
        var top = 0
        var right = 0
        var bottom = 0

        fun set(left: Int, top: Int, right: Int, bottom: Int) {
            this.left = left
            this.top = top
            this.right = right
            this.bottom = bottom
        }

        fun width() = right - left
        fun height() = bottom - top
        fun exactCenterX() = (left + right) * 0.5f
        fun exactCenterY() = (top + bottom) * 0.5f
        fun contains(x: Int, y: Int) = left < right && top < bottom && x >= left && x < right && y >= top && y < bottom
    }

    private val touch = GlideTouch(down)
    private val box = Box()

    private var stroking = false
    private var downX = 0f
    private var downY = 0f

    // [fed] of its places on the pad so far, -1 while it is none
    private var inking: Ink? = null
    private var fed = -1

    private var tracedPointer = -1

    // the lift being dispatched is a quick short stroke's
    private var quick = false

    // a quick short stroke waiting: sent unless a letter goes down before [heldUntil]; that touch ([heldNext]) tells at
    // its end: a stroke too sends it, a tap makes it the tap at its down
    private var held: FloatArray? = null
    private var heldX = 0f
    private var heldY = 0f
    private var heldUntil = KeyHoldClock.NEVER
    private var heldNext = false

    /** Uptime ms to call [wake] at; [KeyHoldClock.NEVER] for none, or while the touch after a held stroke is down. */
    val wakeAt: Long get() = if (held == null || heldNext) KeyHoldClock.NEVER else heldUntil

    /**
     * A stroke held past its wait is sent. Its time is the timer's: a letter whose down came in time but reached here only
     * after a stalled main thread ran the timer finds the stroke sent (rare at 150 ms, not made up for).
     */
    fun wake(now: Long) {
        val drawn = held ?: return
        if (heldNext || now < heldUntil) return
        unhold()
        port.stroked(drawn)
    }

    /** A held stroke dropped, nothing typed: the system's cancel, its field ended. */
    fun forget() = unhold()

    private fun unhold() {
        held = null
        heldNext = false
        heldUntil = KeyHoldClock.NEVER
    }

    /** The trail's places, [count] of them. */
    val points: FloatArray get() = touch.points
    val count: Int get() = touch.count

    val shown: Boolean get() = touch.shown

    /** Ink is drawn by its pad, not as a trail. */
    val trailDrawn: Boolean get() = touch.shown && inking == null

    fun dispatch(event: Event): Out {
        val action = event.action
        val last = action == Action.UP || action == Action.CANCEL
        settle(event)
        if (action == Action.POINTER_DOWN && writesAgain()) return downAgain(event)
        if (swallowed(event, last)) return Out.TAKEN
        val i = event.index
        val route = when (action) {
            Action.DOWN -> down(event)
            Action.POINTER_DOWN -> pointerDown(event).also { trace?.otherFinger() }
            Action.MOVE -> move(event)
            Action.POINTER_UP -> pointerUp(event, i)
            Action.UP, Action.CANCEL -> up(event, i, cancelled = action == Action.CANCEL)
            Action.OTHER -> GlideTouch.Route.KEYS
        }
        told(action, route, last)
        routed(route, event.time)
        // a stroke written is the pad's, not a path read
        touch.takeGlided()?.let { if (inking == null) send(it, event.time) }
        if (last) traceUp(event)
        if (keys(route, action)) {
            // a stroke may start where no key takes the down (the split gap): kept all the same, else its moves never
            // come here (the parent finds no target)
            return if (action == Action.DOWN && touch.pointer != GlideTouch.NO_POINTER) Out.KEYS_KEPT else Out.KEYS
        }
        return if (route == GlideTouch.Route.CANCEL_KEYS) Out.CANCEL_KEYS else Out.REDRAW
    }

    // what comes after a held stroke: a letter down in time is the touch that tells ([told]), anything else sends it; a
    // cancel drops it
    private fun settle(event: Event) {
        val drawn = held ?: return
        val soon = event.time < heldUntil
        when {
            event.action == Action.CANCEL -> unhold()
            heldNext -> Unit
            soon && event.action == Action.OTHER -> Unit
            soon && event.action == Action.DOWN && onKey(event.x(0), event.y(0)) -> heldNext = true
            else -> {
                unhold()
                port.stroked(drawn)
            }
        }
    }

    // the touch after a held stroke shown for what it is, before its own tap or stroke: a stroke (its path out now) sends
    // the held one first; a tap (lifted, or made one by another finger) makes it its key's tap first; still drawn, it waits
    private fun told(action: Action, route: GlideTouch.Route, last: Boolean) {
        val drawn = held?.takeIf { heldNext } ?: return
        val stroke = stroking && touch.hasGlided
        val pointer = action == Action.POINTER_DOWN || action == Action.POINTER_UP
        val tap = !stroke && (last || pointer && route != GlideTouch.Route.GLIDE)
        if (!stroke && !tap) return
        unhold()
        if (stroke) port.stroked(drawn) else port.tapKey(heldX, heldY)
    }

    // a letter, or a key a stroke starts on (九键's 1)
    private fun onKey(ex: Float, ey: Float): Boolean {
        val x = ex.toInt()
        val y = ey.toInt()
        return port.letters().any { (_, v) -> bounds(v).contains(x, y) } || port.strokeKeys().any { bounds(it).contains(x, y) }
    }

    // a stroke short of its lift as another finger lands: the first's tap made, that finger the keys'
    private fun keys(route: GlideTouch.Route, action: Action) =
        route == GlideTouch.Route.KEYS || route == GlideTouch.Route.TAP_KEY && action == Action.POINTER_DOWN

    // a stroke's other fingers are swallowed to the last lift, traced all the same
    private fun swallowed(event: Event, last: Boolean): Boolean {
        if (!touch.swallows(first = event.action == Action.DOWN, last = last)) return false
        if (last) traceUp(event)
        return true
    }

    private fun traceUp(event: Event) {
        trace?.up(event.time, cancelled = event.action == Action.CANCEL)?.let(port::log)
    }

    private fun routed(route: GlideTouch.Route, time: Long) {
        if (route == GlideTouch.Route.CANCEL_KEYS) trace?.started(time)
        if (route == GlideTouch.Route.TAP_KEY) {
            trace?.tapped()
            port.tapKey(downX, downY)
        }
    }

    private fun down(event: Event): GlideTouch.Route {
        val ex = event.x(0)
        val ey = event.y(0)
        downX = ex
        downY = ey
        // before a glide or a stroke filter, whatever 在键上划 is
        inking = port.ink?.takeIf { port.writes && it.loadable }
        stroking = inking == null && port.strokes
        fed = -1
        val drawn = stroking || inking != null
        val keys = if (drawn || port.enabled) port.letters() else emptyList()
        // read before the one box is used for the others
        val first = keys.firstOrNull()?.let { bounds(it.second) }
        val keyWidth = first?.width()?.toFloat() ?: 0f
        val keyHeight = first?.height()?.toFloat() ?: 0f
        val x = ex.toInt()
        val y = ey.toInt()
        // written on: the letter area as the hit areas share it out, Shift too; else on a letter as drawn,
        // or a stroke on a key of its own area (九键's 1)
        val onLetter = if (inking != null) {
            port.writingArea(ex, ey)
        } else {
            keys.any { (_, v) -> bounds(v).contains(x, y) } || stroking && port.strokeKeys().any { bounds(it).contains(x, y) }
        }
        val inGap = drawn && !onLetter && inGap(keys, ex, ey, keyWidth)
        if (trace != null && inking == null) traceDown(event)
        touch.down(
            event.id(0), ex, ey, event.time, onLetter,
            keyWidth, keyHeight, port.longPressMillis, stroke = stroking, inGap = inGap, writes = inking != null,
            strokeDistance = strokeStart, liftDistance = if (stroking) port.strokeLift else 0f,
            ownWays = { port.ownWays(downX, downY) },
        )
        if (inking == null || !touch.gliding) return GlideTouch.Route.KEYS
        feed()
        return GlideTouch.Route.GLIDE
    }

    private fun traceDown(event: Event) {
        val x = event.x(0).toInt()
        val y = event.y(0).toInt()
        val cell = port.letters().firstOrNull { bounds(it.second).contains(x, y) } ?: return
        val b = bounds(cell.second)
        tracedPointer = event.id(0)
        trace?.down(
            event.x(0), event.y(0), event.time, b.left.toFloat(), b.top.toFloat(), b.right.toFloat(), b.bottom.toFloat(),
            traced, stroking, port.longPressMillis,
        )
    }

    /** Logged after the touches traced: a stroke taken back is a misread. */
    fun backspaced(time: Long) {
        trace?.let { port.log(it.backspace(time)) }
    }

    // written on with a key held (a thumb on space or ⌫), a finger down on the letters is a stroke all the
    // same, the held key let go of
    private fun pointerDown(event: Event): GlideTouch.Route {
        if (touch.gliding || inking == null || !port.writes) {
            // two thumbs typing fast: the first finger's drift no stroke, where the other comes down on a letter as after a lift
            val first = event.indexOf(touch.pointer)
            val quick = stroking && first >= 0 && touch.quick(event.x(first), event.y(first), event.time)
            return if (quick && onKey(event.x(event.index), event.y(event.index))) touch.tapped() else touch.otherDown()
        }
        val i = event.index
        val x = event.x(i)
        val y = event.y(i)
        val first = port.letters().firstOrNull()?.let { bounds(it.second) }
        if (first == null || !port.writingArea(x, y)) return touch.otherDown()
        touch.down(
            event.id(i), x, y, event.time, onLetter = true,
            first.width().toFloat(), first.height().toFloat(), port.longPressMillis, writes = true,
        )
        fed = -1
        feed()
        return GlideTouch.Route.CANCEL_KEYS
    }

    private fun writesAgain() = touch.writesAgain && inking != null && port.writes

    // as from a down, else swallowed
    private fun downAgain(event: Event): Out {
        val i = event.index
        val x = event.x(i)
        val y = event.y(i)
        if (!touch.downAgain(event.id(i), x, y, event.time, port.writingArea(x, y))) return Out.TAKEN
        fed = -1
        feed()
        return Out.REDRAW
    }

    private fun feed() {
        val k = inking ?: return
        val p = touch.points
        if (fed < 0) {
            k.down(p[0], p[1])
            fed = 2
        }
        while (fed + 1 < touch.count) {
            k.move(p[fed], p[fed + 1])
            fed += 2
        }
    }

    private fun lifted(event: Event, i: Int, cancelled: Boolean, end: () -> GlideTouch.Route): GlideTouch.Route {
        val k = inking
        val writing = k != null && fed >= 0 && touch.gliding
        if (writing && !cancelled) feed()
        val route = end()
        if (writing) {
            if (cancelled) {
                k.cancel()
            } else {
                k.move(event.x(i), event.y(i))
                k.up(event.time)
            }
            fed = -1
        }
        return route
    }

    private fun pointerUp(event: Event, i: Int): GlideTouch.Route {
        quick = false
        if (event.id(i) != touch.pointer) return touch.pointerUp(event.id(i), event.x(i), event.y(i))
        return lifted(event, i, cancelled = false) { touch.pointerUp(event.id(i), event.x(i), event.y(i)) }
    }

    private fun up(event: Event, i: Int, cancelled: Boolean): GlideTouch.Route {
        quick = !cancelled && stroking && touch.quick(event.x(i), event.y(i), event.time)
        return lifted(event, i, cancelled) { touch.up(event.x(i), event.y(i), cancelled = cancelled) }
    }

    fun inGap(x: Float, y: Float): Boolean {
        val keys = port.letters()
        val keyWidth = keys.firstOrNull()?.let { bounds(it.second).width().toFloat() } ?: 0f
        return inGap(keys, x, y, keyWidth)
    }

    private fun inGap(keys: List<Pair<Char, P>>, x: Float, y: Float, keyWidth: Float) =
        keys.isNotEmpty() && SplitGap.contains(boxes(keys), x, y, keyWidth)

    private fun move(event: Event): GlideTouch.Route {
        // whether or not it may glide (the keys' own touch, glide typing off)
        trace?.let { t ->
            val j = event.indexOf(tracedPointer).takeIf { it >= 0 } ?: return@let
            for (h in 0 until event.historySize) t.move(event.historicalX(j, h), event.historicalY(j, h))
            t.move(event.x(j), event.y(j))
        }
        val i = event.indexOf(touch.pointer).takeIf { it >= 0 } ?: return touch.missing()
        for (h in 0 until event.historySize) touch.add(event.historicalX(i, h), event.historicalY(i, h))
        var route = touch.move(event.x(i), event.y(i), event.time)
        // asked as it would start alone: a held swipe stays the key's to the lift
        if (route == GlideTouch.Route.CANCEL_KEYS && port.keyHolds) route = touch.giveUp()
        if (route != GlideTouch.Route.KEYS) feed()
        return route
    }

    private fun send(path: FloatArray, time: Long) {
        val keys = port.letters()
        if (keys.isEmpty()) return
        bounds(keys.first().second)
        val unitX = box.width().toFloat()
        val unitY = GlideTouch.unitY(box.height().toFloat())
        if (unitX <= 0f || unitY <= 0f) return
        // a stroke's shape is read as drawn: down in key widths too
        if (stroking) {
            val drawn = FloatArray(path.size) { if (it % 2 == 0) path[it] else path[it] * unitY / unitX }
            trace?.read(StrokeShape.classify(drawn))
            if (quick) {
                held = drawn
                heldX = downX
                heldY = downY
                heldUntil = time + HOLD_MS
                heldNext = false
                return
            }
            return port.stroked(drawn)
        }
        // every key a letter has: the split keyboard's G and V are on both halves
        val centres = keys.map { (c, v) -> bounds(v).let { b -> c to (b.exactCenterX() / unitX to b.exactCenterY() / unitY) } }
        port.glided(path, GlideLayout(centres))
    }

    private fun boxes(keys: List<Pair<Char, P>>): FloatArray {
        val out = FloatArray(keys.size * 4)
        keys.forEachIndexed { i, (_, v) ->
            val b = bounds(v)
            out[i * 4] = b.left.toFloat()
            out[i * 4 + 1] = b.top.toFloat()
            out[i * 4 + 2] = b.right.toFloat()
            out[i * 4 + 3] = b.bottom.toFloat()
        }
        return out
    }

    private fun bounds(key: P): Box {
        port.place(key, box)
        return box
    }

    private companion object {
        // how long a quick short stroke waits after its lift: fast typing's next key comes down within ~40ms, a stroke
        // drawn on purpose is looked at first
        const val HOLD_MS = 150L
    }
}
