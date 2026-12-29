/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.pet

import android.graphics.Rect
import android.graphics.Region
import android.os.SystemClock
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import org.fcitx.fcitx5.android.data.InputFeedbacks
import org.fcitx.fcitx5.android.engine.rs.RustPetActions
import org.fcitx.fcitx5.android.engine.rs.RustPetHit
import org.fcitx.fcitx5.android.engine.rs.RustPetRoom
import org.fcitx.fcitx5.android.engine.rs.RustPetTouch
import org.fcitx.fcitx5.android.input.pet.PetActionStore.Gesture
import org.fcitx.fcitx5.android.input.pet.PetTouchOwner.Edge
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.scene.pet.PetTrigger
import kotlin.math.roundToInt

/**
 * The pet's touches, as [RustPetTouch] decides them: the input view's fingers counted around the board's,
 * the pet's own on its drawn cells run as the gesture the user set, or, standing above, held to lift and drag it.
 */
internal class PetTouch(
    private val view: PetView,
    private val placer: PetPlacer,
    /** Whether it takes touches where it is now ([RustPetTouch.takes]). */
    private val takes: () -> Boolean,
    private val actions: () -> RustPetActions,
    /** What a gesture runs, as a key's swipe would. */
    private val command: (KeyCommand) -> Unit,
) {
    private val owner =
        RustPetTouch(ViewConfiguration.get(view.context).scaledTouchSlop.toFloat(), ViewConfiguration.getLongPressTimeout().toLong(), ViewConfiguration.getDoubleTapTimeout().toLong())

    val lifted: Boolean get() = owner.lifted

    // a drag: where the box and the finger were as it was lifted, and whether it is at a snap line
    private var downLeft = 0
    private var downTop = 0
    private var downX = 0f
    private var downY = 0f
    private var snapped = false
    private val held = Runnable {
        val lifts = owner.held(SystemClock.uptimeMillis(), lifts = placer.standing != null)
        waited()
        if (lifts) lift()
    }
    private val single = Runnable(::waited)

    // the cells as last merged, kept till the box or the cells change: the region is asked for on every traversal
    private val cells = Region()
    private val cellsBox = Rect()
    private val cellRect = Rect()
    private var cellsHit: RustPetHit? = null

    init {
        view.touch = ::touched
    }

    /** A key typed: no second tap is coming, and the next touch on it soon after is typing that brushed it. */
    fun key() {
        if (owner.key(SystemClock.uptimeMillis())) tapNow()
    }

    /**
     * The input view's [dispatch] of [ev]: fingers counted before the pet gets its part of the touch, told after, so a
     * finger it did not take keeps it off the next one.
     */
    fun around(ev: MotionEvent, dispatch: (MotionEvent) -> Boolean): Boolean {
        val edge = edgeOf(ev.actionMasked)
        owner.arriving(edge, ev.pointerCount)
        val handled = dispatch(ev)
        val id = if (edge == Edge.MOVE || edge == Edge.CANCEL) PetTouchOwner.NONE else ev.getPointerId(ev.actionIndex)
        if (owner.handedOn(edge, id, SystemClock.uptimeMillis())) tapNow()
        return handled
    }

    /**
     * Where it takes touches above the keyboard, in the window: the cells it draws on, standing there. Asked only while not
     * faded, which is all [takes] asks standing above: asked each traversal, it would parse the actions set each time.
     */
    fun region(out: Region) {
        if (placer.whereNow != PetTouchOwner.Where.ABOVE || view.visibility != View.VISIBLE) return
        val cell = view.hitCellPx
        if (cell == 0) return
        val hit = view.hit
        val box = placer.boxInWindow
        if (hit !== cellsHit || cellsBox != box) {
            cellsHit = hit
            cellsBox.set(box)
            cells.setEmpty()
            val r = cellRect
            for (c in hit.cells) {
                r.set(box.left + c.left * cell, box.top + c.top * cell, box.left + c.right * cell, box.top + c.bottom * cell)
                if (r.intersect(box)) cells.op(r, Region.Op.UNION)
            }
        }
        out.op(cells, Region.Op.UNION)
    }

    private fun touched(e: MotionEvent): Boolean {
        val now = SystemClock.uptimeMillis()
        when (e.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                val drawn = view.hitCellPx != 0 && view.hit.drawn(view.hitCellPx, e.x, e.y)
                when (owner.down(now, e.rawX, e.rawY, e.getPointerId(0), drawn && takes(), placer.whereNow)) {
                    PetTouchOwner.Down.PASS -> return false
                    PetTouchOwner.Down.COUNT -> view.postDelayed(held, ViewConfiguration.getLongPressTimeout().toLong())
                    PetTouchOwner.Down.KEEP -> Unit
                }
                downLeft = placer.boxInWindow.left
                downTop = placer.boxInWindow.top
                downX = e.rawX
                downY = e.rawY
            }
            // two fingers on it are no gesture of one: nothing runs, and a lifted pet goes back
            MotionEvent.ACTION_POINTER_DOWN -> cancel()
            MotionEvent.ACTION_MOVE -> {
                val i = e.findPointerIndex(owner.finger)
                if (i < 0) return true
                val x = e.getRawX(i)
                val y = e.getRawY(i)
                if (owner.lifted) {
                    dragTo(x, y)
                } else {
                    owner.move(x, y)
                    waited()
                }
            }
            MotionEvent.ACTION_UP -> {
                view.removeCallbacks(held)
                val i = e.findPointerIndex(owner.finger)
                if (i < 0) return true
                val x = e.getRawX(i)
                val y = e.getRawY(i)
                owner.move(x, y)
                waited()
                val act = owner.up(now, x, y, double = actions()[Gesture.DOUBLE] != null)
                // a second touch that was no tap leaves the first to run as its wait ends
                if (act == PetTouchGate.Act.DOUBLE) view.removeCallbacks(single)
                if (act == PetTouchGate.Act.DROP) dropped(x, y) else gesture(act)
            }
            MotionEvent.ACTION_CANCEL -> cancel()
        }
        return true
    }

    private fun gesture(act: PetTouchGate.Act) {
        when (act) {
            PetTouchGate.Act.TAP -> perform(Gesture.TAP)
            PetTouchGate.Act.DOUBLE -> perform(Gesture.DOUBLE)
            PetTouchGate.Act.SWIPE -> perform(Gesture.SWIPE)
            PetTouchGate.Act.WAIT -> view.postDelayed(single, ViewConfiguration.getDoubleTapTimeout().toLong())
            PetTouchGate.Act.NONE, PetTouchGate.Act.DROP -> Unit
        }
    }

    // a tap whose wait is over, once the touch after it is no second one: before what that touch does
    private fun waited() = gesture(owner.timeout(SystemClock.uptimeMillis()))

    // a key or a finger the pet did not take means no second tap is coming: the waiting one runs before what they do
    private fun tapNow() {
        view.removeCallbacks(single)
        gesture(owner.timeout(SystemClock.uptimeMillis() + ViewConfiguration.getDoubleTapTimeout()))
    }

    /** [g] as a finger's or a screen reader's. */
    fun perform(g: Gesture) {
        view.on(PetTrigger.TAP)
        actions()[g]?.let(::run)
    }

    // its own command is no key typed: the next touch on it is not taken for typing that brushed it
    fun run(c: KeyCommand) = owner.running { command(c) }

    private fun lift() {
        view.removeCallbacks(single)
        InputFeedbacks.hapticFeedback(view, longPress = true)
        snapped = false
        view.lift(true)
    }

    private fun draggedTo(rawX: Float, rawY: Float): RustPetRoom =
        placer.dragged(downLeft + (rawX - downX).roundToInt(), downTop + (rawY - downY).roundToInt())

    private fun dragTo(rawX: Float, rawY: Float) {
        val to = draggedTo(rawX, rawY)
        val edge = placer.drawAt(to.x, to.y)
        if (edge && !snapped) InputFeedbacks.hapticFeedback(view)
        snapped = edge
    }

    private fun dropped(rawX: Float, rawY: Float) {
        val to = draggedTo(rawX, rawY)
        view.lift(false)
        placer.drop(to.x, to.y)
    }

    /** Nothing pending; a lifted pet set down, [replace]: put back where it stands, which a view being taken away has no need of. */
    fun cancel(replace: Boolean = true) {
        view.removeCallbacks(held)
        view.removeCallbacks(single)
        val wasLifted = owner.lifted
        owner.cancel()
        if (wasLifted) {
            view.lift(false)
            placer.unplace(now = replace)
        }
    }

    private companion object {
        fun edgeOf(action: Int) = when (action) {
            MotionEvent.ACTION_DOWN -> Edge.DOWN
            MotionEvent.ACTION_POINTER_DOWN -> Edge.POINTER_DOWN
            MotionEvent.ACTION_UP -> Edge.UP
            MotionEvent.ACTION_POINTER_UP -> Edge.POINTER_UP
            MotionEvent.ACTION_CANCEL -> Edge.CANCEL
            // a move, or what else the view is handed: fingers as they are, nobody's going down or up
            else -> Edge.MOVE
        }
    }
}
