/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.pet

import android.content.Context
import android.graphics.Region
import android.view.MotionEvent
import android.view.View
import android.view.inputmethod.EditorInfo
import org.fcitx.fcitx5.android.core.CapabilityFlags
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.prefs.ManagedPreference
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.engine.rs.RustPetActions
import org.fcitx.fcitx5.android.engine.rs.RustPetRoom
import org.fcitx.fcitx5.android.engine.rs.RustPetTouch
import org.fcitx.fcitx5.android.input.UndoChipPlacement.Box
import org.fcitx.fcitx5.android.input.bar.KawaiiBarComponent
import org.fcitx.fcitx5.android.input.broadcast.InputBroadcastReceiver
import org.fcitx.fcitx5.android.input.dependency.TypedComponent
import org.fcitx.fcitx5.android.input.dependency.inputMethodService
import org.fcitx.fcitx5.android.input.keyboard.CommonKeyActionListener
import org.fcitx.fcitx5.android.input.keyboard.KeyAction
import org.fcitx.fcitx5.android.input.keyboard.KeyActionListener
import org.fcitx.fcitx5.android.input.keyboard.KeyboardWindow
import org.fcitx.fcitx5.android.input.pet.PetActionStore.Gesture
import org.fcitx.fcitx5.android.input.pet.PetPlacement.Above
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.input.shortcut.KeyShortcut
import org.fcitx.fcitx5.android.input.wm.InputWindow
import org.fcitx.fcitx5.android.scene.pet.Pet
import org.fcitx.fcitx5.android.scene.pet.PetState
import org.fcitx.fcitx5.android.utils.LowMemory
import org.mechdancer.dependency.Dependent
import org.mechdancer.dependency.manager.ManagedHandler
import org.mechdancer.dependency.manager.managedHandler
import org.mechdancer.dependency.manager.must
import kotlin.math.roundToInt

/**
 * A theme's pet on the keyboard: placed on a corner of [keys] (the board, as one-handed narrows it), at the end of [bar],
 * which leaves it the room, or standing on the keyboard's top edge over the app ([above], placed by [placeAbove]; [PetPlacer]);
 * shown over the keys' window only, told each key, faded over the text's cursor. Tapped, double-tapped or swiped it runs
 * what the user set (`pet_actions`); standing above, long pressed it is dragged to where the user wants it (`pet_spots`;
 * [PetTouch]). A screen reader gets the same ([PetAccessibility]).
 */
class PetHost private constructor(
    val view: PetView,
    pet: Pet,
    keys: View,
    bar: View,
    /** A child of the input view over the app, not of the keys' board. */
    val above: Boolean,
    /** Landscape and floating, for the spot the user dragged it to there. */
    where: PetSpotStore.Where,
) : TypedComponent<PetHost>(), Dependent, ManagedHandler by managedHandler(), InputBroadcastReceiver {

    // a settings change remakes the keys' window with the keyboard down too: shown only from a start to the next hide
    private var started = false
    private val hide = Runnable {
        started = false
        view.show(false)
        regionChanged()
        followCursor()
    }

    private val service by manager.inputMethodService()
    private val keyActions: CommonKeyActionListener by manager.must()
    private val kawaiiBar: KawaiiBarComponent by manager.must()

    private val prefs = AppPrefs.getInstance().internal
    private var keyboard: KeyboardWindow? = null
    // a ManagedPreference holds its listeners weakly
    private val onActions = ManagedPreference.OnChangeListener<String> { _, _ -> accessibility() }
    private val onWrites: () -> Unit = { accessibility() }

    // `touch` is not made yet here: the placer only calls `{ touch.lifted }` after construction
    private val placer: PetPlacer = PetPlacer(view, pet, keys, bar, above, where, { kawaiiBar }, { touch.lifted }, ::placed)
    private val touch: PetTouch = PetTouch(view, placer, ::takes, ::actions, ::runCommand)
    private val relayout = View.OnLayoutChangeListener { _, _, _, _, _, _, _, _, _ -> placer.placeOver() }

    private var faded = false
    private var cursor: FloatArray? = null
    // whether the service was asked for the text's cursor; null: not yet in this field
    private var cursorAsked: Boolean? = null

    init {
        // a pending tap or hold would otherwise run on the keyboard that replaced this one
        view.detached = {
            touch.cancel(replace = false)
            prefs.petActions.unregisterOnChangeListener(onActions)
        }
        view.attached = {
            prefs.petActions.registerOnChangeListener(onActions)
            accessibility()
        }
        if (!above) {
            keys.addOnLayoutChangeListener(relayout)
            bar.addOnLayoutChangeListener(relayout)
        } else {
            view.loaded = ::regionChanged
        }
        // made with the keys' window attached already, which a start attaches again
        view.show(false)
    }

    fun onKey(action: KeyAction) {
        touch.key()
        PetTriggers.of(action)?.let(view::on)
    }

    override fun onWindowAttached(window: InputWindow) {
        // a tap waiting for a second one is for the window it was made on
        touch.cancel()
        keyboard?.writesChanged = null
        keyboard = (window as? KeyboardWindow)?.also { it.writesChanged = onWrites }
        view.show(started && keyboard != null)
        regionChanged()
        followCursor()
        accessibility()
    }

    // hiding the keyboard leaves the IME window visible on newer Android (the insets animate it away), so a finish hides it;
    // another field's start comes in the same message and keeps it as it was
    override fun onFinishInput() {
        view.post(hide)
        touch.cancel()
    }

    override fun onStartInput(info: EditorInfo, capFlags: CapabilityFlags) {
        view.removeCallbacks(hide)
        started = true
        cursor = null
        fade(false)
        cursorAsked = null
        followCursor()
        accessibility()
    }

    /**
     * Placed over [root] on [keyboard]'s top within [keys]' column, below [topInset] of [root] (the status bar's or a
     * floating keyboard's room); each frame, so placed anew only when something it is placed from changed. [moving]: a
     * floating keyboard dragged or scaled.
     */
    fun placeAbove(keys: View, keyboard: View, root: View, topInset: Int, moving: Boolean) = placer.placeAbove(keys, keyboard, root, topInset, moving)

    private fun placed(now: PetPlacement.Place) {
        if (now !is Above) fade(false) else cursor?.let { cursorAt(it[0], it[1], it[2]) }
        accessibility()
        regionChanged()
        followCursor()
    }

    /** The input view's [dispatch] of [ev], the pet's fingers counted around it. */
    fun around(ev: MotionEvent, dispatch: (MotionEvent) -> Boolean): Boolean = touch.around(ev, dispatch)

    /** Where the pet takes touches above the keyboard, in the window: the cells it draws on, standing there and not faded. */
    fun region(out: Region) {
        if (!faded) touch.region(out)
    }

    /** The pet's box in the window standing above; null where it stands nowhere over the app. */
    fun boxAbove(): Box? = placer.box?.takeIf { view.visibility == View.VISIBLE }

    /** The text's cursor, in the window, at [x] from [top] to [bottom]; NaN: not known. */
    fun cursorAt(x: Float, top: Float, bottom: Float) {
        if (!above) return
        cursor = if (x.isNaN() || top.isNaN() || bottom.isNaN()) null else floatArrayOf(x, top, bottom)
        val box = boxAbove()
        fade(box != null && cursor != null && RustPetRoom.covers(box, x, top, bottom))
    }

    // not while dragged: the box it is lifted from is no longer where it is
    private fun fade(on: Boolean) {
        if (faded == on || on && touch.lifted) return
        faded = on
        view.fade(on)
        if (on) touch.cancel()
        regionChanged()
        if (above) accessibility()
    }

    // the touchable region is worked out again on the next traversal (onComputeInsets), which a redraw makes; the input
    // view's, as the pet's own is dropped while it is hidden
    private fun regionChanged() {
        if (above) (view.parent as? View)?.invalidate()
    }

    /** Whether the text's cursor is wanted: standing above, shown, in a field. */
    val followsCursor: Boolean get() = above && started && placer.standing != null && view.shown

    /** After another had the cursor's places told, and stopped them. */
    fun asksCursorAgain() {
        cursorAsked = false
        followCursor()
    }

    private fun followCursor() {
        val want = followsCursor
        if (!above || want == cursorAsked) return
        cursorAsked = want
        service.petFollowsCursor(want)
    }

    private fun takes(): Boolean = RustPetTouch.takes(placer.whereNow, faded, keyboard?.writes() == true, !actions().isEmpty)

    private fun runCommand(command: KeyCommand) {
        // as a key's swipe runs it; what reads the field, not in a password one
        if (command.readsField && service.inPasswordField) return
        keyActions.listener.onKeyAction(KeyAction.ShortcutAction(KeyShortcut.Command(command)), KeyActionListener.Source.Keyboard)
    }

    private fun actions(): RustPetActions = RustPetActions.parse(prefs.petActions.getValue())

    // what a screen reader offers where it takes touches: the gestures set, and standing above moving the pet a tenth of the
    // way at a time; faded, nothing. Told again whenever what it takes may have changed: its place, a fade, the keys' writing
    private fun accessibility() {
        val spot = placer.spotNow()
        // a screen reader's double tap on it, wherever its centre is drawn: what a tap does, not a touch on the app or key under it
        PetAccessibility.set(view, shown = takes(), moves = spot != null, actions = actions(), run = touch::run, move = ::moved) { touch.perform(Gesture.TAP) }
        if (spot != null) PetAccessibility.say(view, spot, edge = false)
    }

    private fun moved(move: PetAccessibility.Move): Boolean {
        val from = placer.spotNow() ?: return false
        if (move == PetAccessibility.Move.BACK) {
            placer.save(null)
            return true
        }
        val to = placer.nudged(from, move.dx, move.dy)
        // told it is at the edge, not that the action failed
        if (to == null) PetAccessibility.say(view, from, edge = true) else placer.save(to)
        return true
    }

    companion object {
        private const val CELL_DP = 4.0

        /** Whether [theme] has a pet, wherever it is: each takes the gestures. */
        fun hasPet(theme: Theme?): Boolean = (theme as? Theme.Pack)?.drawn?.pet != null

        private fun stands(pet: Pet) = pet.place == Pet.Place.ABOVE && ThemeManager.prefs.petAbove.getValue()

        /**
         * The theme's pet, or null where it has none: then nothing is made, nothing told. One standing above, where the
         * user would not have it there ([ThemeManager.prefs]), is at the bar's end; [where] says which of the user's spots is this one's.
         */
        fun of(context: Context, theme: Theme, keys: View, bar: View, where: PetSpotStore.Where = PetSpotStore.Where(landscape = false, floating = false)): PetHost? {
            val drawn = (theme as? Theme.Pack)?.drawn?.pet ?: return null
            val above = stands(drawn)
            val placed = if (drawn.place == Pet.Place.ABOVE && !above) drawn.copy(place = Pet.Place.BAR_END) else drawn
            // dragged only above: elsewhere it would be decoded never to play
            val pet = if (above) placed else placed.copy(states = placed.states - PetState.Name.DRAG)
            val sizeDp = if (pet.place == Pet.Place.BAR_END) minOf(pet.sizeDp, KawaiiBarComponent.heightDp(context) - PetPlacer.GAP_DP) else pet.sizeDp
            val density = context.resources.displayMetrics.density
            val budget = if (LowMemory.on(context)) PetFrames.LOW_MEMORY_BUDGET_BYTES else PetFrames.BUDGET_BYTES
            val view = PetView(context, pet, (sizeDp * density).roundToInt(), budget, (CELL_DP * density).roundToInt().coerceAtLeast(1))
            return PetHost(view, pet, keys, bar, above, where).also {
                if (pet.place == Pet.Place.BAR_END) {
                    val ltr = context.resources.configuration.layoutDirection == View.LAYOUT_DIRECTION_LTR
                    it.placer.room(!ltr, view.sizePx + it.placer.gap)
                }
            }
        }
    }
}
