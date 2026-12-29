/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard.canvas

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.Rect
import android.view.View
import androidx.annotation.VisibleForTesting
import kotlin.math.roundToInt
import org.fcitx.fcitx5.android.data.theme.BoardImages
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.engine.rs.RustScenes
import org.fcitx.fcitx5.android.input.keyboard.CustomGestureView
import org.fcitx.fcitx5.android.scene.KeyNode
import org.fcitx.fcitx5.android.scene.KeyState
import org.fcitx.fcitx5.android.scene.Op
import org.fcitx.fcitx5.android.scene.Parsed
import org.fcitx.fcitx5.android.scene.Scene
import org.fcitx.fcitx5.android.scene.engine.Env
import org.fcitx.fcitx5.android.scene.engine.Input
import org.fcitx.fcitx5.android.scene.engine.LetterCase
import org.fcitx.fcitx5.android.scene.engine.MarkSettings
import org.fcitx.fcitx5.android.scene.engine.Part
import org.fcitx.fcitx5.android.scene.engine.Texts
import org.fcitx.fcitx5.android.scene.layout.KeyAttrs
import org.fcitx.fcitx5.android.scene.theme.Argb
import timber.log.Timber

/**
 * One key drawn by the engine on its own, a board of that key only: the symbol grid's cells and the
 * settings' key caps. No board under it. A scene not made is logged and nothing drawn (never a key view).
 * A grid's cell ([ownSize]) is the size its attrs give, not the keyboard's 紧凑 or floating.
 */
@SuppressLint("ViewConstructor")
open class SceneKeyCell(context: Context, theme: Theme, private val ownSize: Boolean = false) : CustomGestureView(context) {

    private val given = theme

    // the built-in where the engine makes nothing of the theme or the keyboard shown refused its keys' scene,
    // asked as the cell draws: the keys falling back after it was made (or no longer), its scene made again
    private inner class DrawnIn(val theme: Theme) {
        val shownLook = ThemeManager.shownLook(theme)
        val fonts = SceneFonts.of(theme, shownLook)
        // the board's, shared: RustScenes keeps a few measurers' sizes, which a grid's own one each would push out
        val measurer: AndroidTextMeasurer = SceneBoard.measurer(theme, shownLook)
        val sceneTheme = SceneThemes.of(theme, shownLook)
        val painter = ScenePainter(this@SceneKeyCell, shownLook, BoardImages.NONE, fonts, PackIcons.of(theme))
    }

    private var drawnIn = DrawnIn(SceneBoard.drawnTheme(given))
    private val now: DrawnIn
        get() {
            val t = SceneBoard.drawnTheme(given)
            if (t.name != drawnIn.theme.name) {
                drawnIn = DrawnIn(t)
                made = null
                failed = false
            }
            return drawnIn
        }
    private val theme get() = now.theme

    /** A test's, that it follows the keys. */
    @VisibleForTesting
    internal val drawsIn: String get() = theme.name
    private val look get() = now.shownLook
    private val measurer get() = now.measurer
    private val sceneTheme get() = now.sceneTheme
    private val painter get() = now.painter

    var attrs: KeyAttrs = KeyAttrs()
        set(value) {
            if (field == value) return
            field = value
            dropScene()
        }

    var states: Set<KeyState> = emptySet()
        set(value) {
            if (field == value) return
            field = value
            dropScene()
        }

    /** The settings' caps: none by default. */
    var marks: MarkSettings = SceneEnvs.NO_MARKS
        set(value) {
            if (field == value) return
            field = value
            dropScene()
        }

    /** Its words alone faded (the settings' cap of a key whose long press is off): the cell's, not a scene state. */
    var labelAlpha: Double = 1.0
        set(value) {
            if (field == value) return
            field = value
            invalidate()
        }

    /**
     * Px; the key made at the keyboard's size and drawn shrunk to the cell, so its marks are kept or given way
     * as there; 0: as the cell is.
     */
    var keyboardKeyHeight: Int = 0
        set(value) {
            if (field == value) return
            field = value
            dropScene()
        }

    /** A settings cap: the keyboard's layout made at its keys' size and its key drawn shrunk; [attrs] unused. Null: [attrs]'s key alone. */
    data class Board(
        val layout: String,
        val shortcut: String,
        val width: Int,
        val height: Int,
        val alts: Map<String, String> = emptyMap(),
        /** A pinyin board's: English's never drawn here. */
        val letterCase: LetterCase = LetterCase.Shift,
        /** Null: as [SceneEnvs.of] has it. */
        val floating: Double? = null,
        val split: Boolean = false,
        /** A foldable's inner screen and a tablet are. */
        val landscape: Boolean = false,
        val resize: Double = 1.0,
        /** What each punctuation key types ([PunctuationStartKeys][org.fcitx.fcitx5.android.data.punctuation.PunctuationStartKeys]); empty types itself. */
        val punctuation: Map<String, String> = emptyMap(),
    )

    var board: Board? = null
        set(value) {
            if (field == value) return
            field = value
            dropScene()
        }

    /** The key being edited; none if null. */
    var outline: Argb? = null
        set(value) {
            if (field == value) return
            field = value
            invalidate()
        }

    private var made: Scene? = null
    private var madeFor = 0 to 0
    private var failed = false

    init {
        setWillNotDraw(false)
        // what a popup's KeyRef names it by (View.keyRef)
        if (id == View.NO_ID) id = View.generateViewId()
    }

    private fun dropScene() {
        made = null
        failed = false
        invalidate()
    }

    /** Null where it could not be made. */
    @get:VisibleForTesting
    val scene: Scene?
        get() {
            if (width <= 0 || height <= 0) return null
            // one changed drops the scene made
            now
            if (made != null && madeFor == (width to height)) return made
            if (failed && madeFor == (width to height)) return null
            madeFor = width to height
            made = build()
            failed = made == null
            return made
        }

    // none where the board has no such key (logged in onBoard; no other key in its stead)
    val keyNode: KeyNode? get() = scene?.keys?.let { keys -> board?.let { b -> keys.firstOrNull { it.shortcut == b.shortcut && it.copy == 0 } } ?: keys.firstOrNull().takeIf { board == null } }

    private fun build(): Scene? {
        val t = sceneTheme ?: return null.also { Timber.e("key cell: theme %s not converted; nothing drawn", theme.name) }
        board?.let { return onBoard(t, it) }
        // a grid's cell the size [attrs] gives it, not the keyboard's 紧凑, floating or resize (its key views never took
        // either); a key cap as the keyboard is
        val env = SceneEnvs.of(
            this, look, theme.isDark, (width / shrink).roundToInt(), (height / shrink).roundToInt(), Input(), texts = Texts(), marks = marks,
            resized = !ownSize,
        )
            .let { if (ownSize) it.copy(compact = false, floating = null) else it }
            .let { if (states.isEmpty()) it else it.copy(states = mapOf(KEY to states)) }
            .copy(keyStyle = overPack())
        return when (val s = RustScenes.cell(t, attrs, env, measurer, SceneThemes.packOf(theme))) {
            is Parsed.Ok -> s.value
            is Parsed.Failed -> null.also { Timber.e("key cell: no scene of %s: %s; nothing drawn", attrs.label, s.problems) }
        }
    }

    // as the keyboard has them (SceneBoard)
    private fun overPack() = (theme as? Theme.Pack)?.let { ThemeManager.keyStyleShown.overPack }

    // as it is docked (the marks the page's)
    private fun onBoard(t: org.fcitx.fcitx5.android.scene.theme.Theme, b: Board): Scene? {
        val layout = SceneLayouts.board(context, b.layout) ?: return null
        val texts = Texts(
            alts = b.alts, letterCase = b.letterCase,
            comma = b.punctuation[","] ?: ",", period = b.punctuation["."] ?: ".", punctuation = b.punctuation,
        )
        val env = SceneEnvs.of(this, look, theme.isDark, b.width, b.height, Input(), texts = texts, marks = marks)
            // a user's layout's styles its base's too, as there
            .copy(board = layout.id, base = layout.stylesOf, keyStyle = overPack(), landscape = b.landscape)
            .let { if (b.floating != null || b.split) it.copy(floating = b.floating ?: it.floating, split = b.split, density = it.density * b.resize) else it }
        val measurer = this.measurer
        val scene = boards.lastOrNull { it.theme === t && it.layout === layout && it.measurer === measurer && it.env == env }?.scene
            ?: when (val s = RustScenes.build(t, layout.texts, env, measurer, SceneThemes.packOf(theme))) {
                is Parsed.Ok -> s.value.also {
                    boardsMade++
                    boards.addLast(OnBoard(t, layout, measurer, env, it))
                    if (boards.size > BOARDS_KEPT) boards.removeFirst()
                }
                is Parsed.Failed -> return null.also { Timber.e("key cell: no scene of %s: %s; nothing drawn", b.layout, s.problems) }
            }
        if (scene.keys.none { it.shortcut == b.shortcut }) Timber.e("key cell: no key of %s on %s", b.shortcut, b.layout)
        return scene
    }

    private class OnBoard(
        val theme: org.fcitx.fcitx5.android.scene.theme.Theme, val layout: SceneLayout, val measurer: AndroidTextMeasurer, val env: Env, val scene: Scene,
    )

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
        super.onSizeChanged(w, h, oldw, oldh)
        invalidate()
    }

    override fun setPressed(pressed: Boolean) {
        val was = isPressed
        super.setPressed(pressed)
        if (was != pressed) invalidate()
    }

    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas)
        val saved = canvas.save()
        if (board != null) keyNode?.bounds?.let { k ->
            canvas.translate(((width - k.width * shrink) / 2 - k.left * shrink).toFloat(), ((height - k.height * shrink) / 2 - k.top * shrink).toFloat())
        }
        canvas.scale(shrink.toFloat(), shrink.toFloat())
        painter.draw(canvas, drawn())
        canvas.restoreToCount(saved)
    }

    // 1 where none (a board's key: the whole key within the cell)
    private val shrink: Double
        get() {
            if (board != null) return keyNode?.bounds?.takeIf { it.hasSize }?.let { minOf(width / it.width, height / it.height) } ?: 1.0
            return if (keyboardKeyHeight <= 0 || height <= 0) 1.0 else height.toDouble() / keyboardKeyHeight
        }

    @VisibleForTesting
    fun drawn(): List<Op> {
        val k = keyNode ?: return emptyList()
        val ops = k.ops(isPressed).let { ops -> if (labelAlpha == 1.0) ops else ops.map(::faded) }
        val line = outline ?: return ops
        return ops + Op.Stroke(k.shape, OUTLINE_DP * resources.displayMetrics.density / shrink, line)
    }

    // a mixed-font label is several texts; never a mark that happens to read as the label
    private fun faded(op: Op): Op = when {
        op is Op.Text && op.part == Part.Label.xml -> op.copy(
            color = op.color.times(labelAlpha),
            stroke = op.stroke?.let { s -> s.copy(color = s.color.times(labelAlpha)) },
            shadow = op.shadow?.let { s -> s.copy(color = s.color.times(labelAlpha)) },
        )
        // it stands for the label, and so does the label drawn while it is not decoded
        op is Op.Sticker -> op.copy(alpha = op.alpha * labelAlpha, standIn = op.standIn.map(::faded))
        else -> op
    }

    private fun Argb.times(a: Double) = Argb((value and RGB) or ((alpha * a).roundToInt() shl ALPHA_SHIFT))

    /** Px: a settings page's caps of one row the same (tests). */
    internal val faceHeight: Double get() = keyNode?.bounds?.takeIf { it.hasSize }?.let { it.height * shrink } ?: height.toDouble()

    private val at = IntArray(2)

    /** In the window, across its face as [KeyboardCanvasView.popupBounds]. */
    val bounds: Rect
        get() {
            getLocationInWindow(at)
            val f = keyNode?.shape?.bounds
            return if (f == null) Rect(at[0], at[1], at[0] + width, at[1] + height)
            else Rect(at[0] + (f.left * shrink).roundToInt(), at[1], at[0] + (f.right * shrink).roundToInt(), at[1] + height)
        }

    companion object {
        const val KEY = "key"

        // a page's caps are keys of one board: made once for all of them, and of the board beside it (another tab's)
        private const val BOARDS_KEPT = 2
        private val boards = ArrayDeque<OnBoard>()

        @VisibleForTesting
        internal var boardsMade = 0
        private const val OUTLINE_DP = 2.0
        private const val RGB = 0xFFFFFF
        private const val ALPHA_SHIFT = 24
    }
}
