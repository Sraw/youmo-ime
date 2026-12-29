/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings

import android.animation.ValueAnimator
import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.graphics.PointF
import android.graphics.Rect
import android.graphics.RectF
import android.os.Bundle
import android.view.HapticFeedbackConstants
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import android.view.accessibility.AccessibilityEvent
import androidx.annotation.VisibleForTesting
import androidx.core.view.ViewCompat
import androidx.core.view.accessibility.AccessibilityNodeInfoCompat
import androidx.core.view.accessibility.AccessibilityNodeInfoCompat.AccessibilityActionCompat
import androidx.customview.widget.ExploreByTouchHelper
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.engine.rs.RustListEditor
import org.fcitx.fcitx5.android.engine.rs.RustListEditor.Toward
import org.fcitx.fcitx5.android.input.UndoChipPlacement.Box
import org.fcitx.fcitx5.android.input.keyboard.canvas.PopupScenes
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneKeyCell
import org.fcitx.fcitx5.android.input.keys.KeyLists
import org.fcitx.fcitx5.android.input.keys.KeyListsCache
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlots
import org.fcitx.fcitx5.android.scene.Scene
import org.fcitx.fcitx5.android.scene.engine.Popups
import org.fcitx.fcitx5.android.utils.styledColor
import splitties.dimensions.dp
import kotlin.math.hypot
import kotlin.math.roundToInt
import com.google.android.material.R as MaterialR

/**
 * A key's long press in its editor as it pops up over the key: the keyboard's own popup, laid out and drawn by what the
 * keyboard does both with, over its board drawn pale. A tap selects; held, a character is carried onto another and the two
 * change places. [lists]: the long presses with this one as edited; [tag]: an item's mark in words; [refused]: a drag that sprang back; [changed] after any change.
 */
@SuppressLint("ViewConstructor")
class MenuStage(
    context: Context,
    private val editor: RustListEditor,
    private val name: String,
    private val layout: String,
    private val slots: SwipeSlots,
    private val punctuation: Map<String, String>,
    private val lists: () -> KeyLists?,
    private val tag: (String) -> String?,
    private val refused: () -> Unit,
    private val changed: () -> Unit,
) : View(context) {

    private val theme = ThemeManager.activeTheme
    private val scenes = PopupScenes(this, theme)
    private val painter = scenes.painter(this)

    // the ordinary keyboard upright: a floating or split one stands its keys elsewhere
    private fun boardOf(lists: KeyLists): SceneKeyCell.Board = KeyCaps.board(context, name, layout, punctuation, lists).copy(floating = null, split = false)

    private val cell = SceneKeyCell(context, theme).apply { layout(0, 0, 1, 1) }
    private var shown = KeyListsCache.user.current
    private var board = boardOf(shown)
    private var keys: Scene? = drawn(shown)
    private val key get() = keys?.keys?.firstOrNull { it.shortcut == board.shortcut && it.copy == 0 }

    private fun drawn(lists: KeyLists): Scene? = cell.run {
        with(KeyCaps) { onBoard(context, KeyCaps.Shortcut(name, slots, punctuation, layout = layout), this@MenuStage.board, lists) }
        scene
    }

    private val keyHeight = px(Popups.KEY_HEIGHT_DP)
    private val on = key?.let {
        val face = it.shape.bounds
        RustListEditor.On(
            // upright there is always room above for the four rows a list has at most
            Box(0, -ROOM_ROWS * keyHeight, board.width, board.height),
            Box(face.left.roundToInt(), it.bounds.top.roundToInt(), face.right.roundToInt(), it.bounds.bottom.roundToInt()),
            keyHeight,
            px(Popups.LIFT_DP),
        )
    }

    @get:VisibleForTesting
    internal val keyShown: String? get() = key?.label

    @get:VisibleForTesting
    internal val keyCorner: String? get() = key?.alt

    /** False where the key is on no board as it stands (a layout's own `when=` hides it): nothing to draw the list over. */
    val drawn: Boolean get() = on != null

    private var grid: RustListEditor.Grid? = null
    private var keyWidth = 1
    private var popup: Scene? = null

    // one an item for as long as it is in the list: a screen reader stays on the item, not on its index, as items move
    private val ids = HashMap<String, Int>()

    private val selectedLine = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        color = context.styledColor(android.R.attr.colorPrimary)
    }
    private val target = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = (selectedLine.color and 0xFFFFFF) or (TARGET_ALPHA shl ALPHA_SHIFT) }
    private val pale = Paint().apply { color = (context.styledColor(MaterialR.attr.colorSurface) and 0xFFFFFF) or (PALE_ALPHA shl ALPHA_SHIFT) }
    private val lifted = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = context.styledColor(MaterialR.attr.colorSurfaceContainerHighest) }
    private val small = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        textAlign = Paint.Align.CENTER
        color = theme.popupTextColor
    }

    private val speech = Speech()

    init {
        ViewCompat.setAccessibilityDelegate(this, speech)
        isFocusable = true
    }

    private fun px(dp: Double) = Popups.px(dp, scenes.density).toInt()

    /** After any change of the list, before [editor]'s items are read: they may come in another order. */
    fun render() {
        val on = on ?: return
        val labels = editor.shown(punctuation)
        val sizing = editor.sizing(on)
        val builder = scenes.builder(scenes.env().copy(width = board.width.toDouble(), height = board.height.toDouble()))
        val sized = scenes.made(
            "the editor's size",
            builder?.popupKeys(labels, sizing.columns, sizing.room.toDouble(), px(Popups.KEY_MIN_WIDTH_DP).toDouble(), keyHeight.toDouble()),
        )
        keyWidth = sized?.width?.toInt()?.coerceAtLeast(1) ?: px(Popups.KEY_MIN_WIDTH_DP)
        val placed = editor.place(on, keyWidth)
        grid = placed
        // the placing may have put the list in another order
        val now = lists() ?: shown
        if (now != shown) {
            shown = now
            board = boardOf(now)
            keys = drawn(now)
        }
        popup = if (sized == null || placed == null || labels.isEmpty()) null
        else scenes.made("the editor's", builder?.popup(editor.items, placed.rows, sized, placed.start))
        ids.keys.retainAll(editor.items.toSet())
        editor.items.forEach { ids.getOrPut(it) { (ids.values.maxOrNull() ?: -1) + 1 } }
        requestLayout()
        invalidate()
        speech.invalidateRoot()
    }

    // board px to the view's: as much of the board as there is room for, about the key and all of the popup
    private var scale = 1f
    private var left = 0f
    private var top = 0f

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        val width = MeasureSpec.getSize(widthMeasureSpec)
        setMeasuredDimension(width, crop(width))
    }

    // measured at another width last, or not again at a width it was measured at before
    override fun onLayout(changed: Boolean, left: Int, top: Int, right: Int, bottom: Int) {
        crop(right - left)
        speech.invalidateRoot()
    }

    /** How tall it is so wide. */
    private fun crop(width: Int): Int {
        val k = on?.trigger
        val g = grid
        if (k == null || g == null || width == 0) return 0
        val edge = dp(EDGE_DP).toFloat()
        val right = g.left + g.rows.maxOf { it.size } * keyWidth
        scale = minOf(1f, width / (right - g.left + 2 * edge))
        val seen = width / scale
        val from = maxOf(right + edge - seen, (k.left + k.right - seen) / 2)
        left = minOf(from, g.left - edge).coerceIn(minOf(0f, g.left - edge), maxOf(0f, board.width - seen))
        top = minOf(g.top, k.top) - edge
        return ((k.bottom + edge - top) * scale).roundToInt()
    }

    /** An item's place in the view. */
    @VisibleForTesting
    internal fun boxOf(item: Int): RectF? = grid?.takeIf { item >= 0 }?.run {
        val row = rows.indexOfFirst { item in it }.takeIf { it >= 0 } ?: return null
        val x = this.left + rows[row].indexOf(item) * keyWidth
        val y = this.top + (rows.size - 1 - row) * keyHeight
        RectF((x - this@MenuStage.left) * scale, (y - this@MenuStage.top) * scale, (x + keyWidth - this@MenuStage.left) * scale, (y + keyHeight - this@MenuStage.top) * scale)
    }

    private fun itemAt(x: Float, y: Float): Int = editor.items.indices.firstOrNull { boxOf(it)?.contains(x, y) == true } ?: -1

    // the item carried, where the finger is and where on it the finger took it
    private var carried = -1
    private val finger = PointF()
    private val took = PointF()
    private var back: ValueAnimator? = null

    override fun onDraw(canvas: Canvas) {
        val keys = keys ?: return
        val key = key ?: return
        val saved = canvas.save()
        val round = dp(ROUND_DP).toFloat()
        canvas.clipPath(Path().apply { addRoundRect(0f, 0f, width.toFloat(), height.toFloat(), round, round, Path.Direction.CW) })
        canvas.drawColor(theme.keyboardColor)
        canvas.scale(scale, scale)
        canvas.translate(-left, -top)
        painter.draw(canvas, keys.base)
        keys.keys.forEach { painter.draw(canvas, it.ops(false)) }
        canvas.drawPaint(pale)
        painter.draw(canvas, key.ops(true))
        val g = grid
        val p = popup
        if (g != null && p != null) {
            canvas.save()
            canvas.translate(g.left.toFloat(), g.top.toFloat())
            painter.draw(canvas, p.base)
            p.keys.forEach { if (it.id != "popup/$carried") painter.draw(canvas, it.ops(false)) }
            canvas.restore()
        }
        canvas.restoreToCount(saved)
        editor.items.forEachIndexed { i, item -> if (i != carried) drawTag(canvas, item, boxOf(i) ?: return@forEachIndexed) }
        if (carried >= 0) drawCarried(canvas) else boxOf(editor.selected)?.let { outline(canvas, it) }
    }

    private fun outline(canvas: Canvas, box: RectF) {
        val inset = dp(LINE_DP).toFloat()
        selectedLine.strokeWidth = inset
        canvas.drawRoundRect(RectF(box).apply { inset(inset, inset) }, dp(KEY_ROUND_DP).toFloat(), dp(KEY_ROUND_DP).toFloat(), selectedLine)
    }

    private fun drawTag(canvas: Canvas, item: String, box: RectF) {
        val words = tag(item) ?: return
        small.color = if (item == editor.first) theme.genericActiveForegroundColor else theme.popupTextColor
        small.textSize = dp(TAG_DP) * scale
        val width = small.measureText(words)
        if (width > box.width()) small.textSize *= box.width() / width
        canvas.drawText(words, box.centerX(), box.bottom - dp(TAG_UP_DP) * scale, small)
    }

    private fun drawCarried(canvas: Canvas) {
        val from = boxOf(carried) ?: return
        val round = dp(KEY_ROUND_DP).toFloat()
        val onto = itemAt(finger.x, finger.y)
        if (back == null && onto >= 0 && onto != carried) boxOf(onto)?.let { canvas.drawRoundRect(it, round, round, target) }
        val (x, y) = finger.x - took.x to finger.y - took.y
        val box = RectF(from).apply { offset(x, y) }
        canvas.drawRoundRect(box, round, round, lifted)
        val node = popup?.keys?.firstOrNull { it.id == "popup/$carried" }
        val g = grid
        if (node != null && g != null) {
            canvas.save()
            canvas.translate(x, y)
            canvas.scale(scale, scale)
            canvas.translate(g.left - left, g.top - top)
            painter.draw(canvas, node.ops(false))
            canvas.restore()
        }
        outline(canvas, box)
    }

    private val slop = ViewConfiguration.get(context).scaledTouchSlop
    private var down = -1
    private val lift = Runnable {
        carried = down
        down = -1
        if (editor.selected != carried) editor.tap(carried)
        parent?.requestDisallowInterceptTouchEvent(true)
        performHapticFeedback(HapticFeedbackConstants.LONG_PRESS)
        changed()
        invalidate()
    }

    override fun onTouchEvent(event: MotionEvent): Boolean {
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                settle()
                down = itemAt(event.x, event.y)
                took.set(event.x, event.y)
                finger.set(took)
                if (down < 0) return false
                postDelayed(lift, ViewConfiguration.getLongPressTimeout().toLong())
            }
            MotionEvent.ACTION_MOVE -> if (carried >= 0) {
                finger.set(event.x, event.y)
                invalidate()
            } else if (hypot(event.x - took.x, event.y - took.y) > slop) {
                forget()
            }
            MotionEvent.ACTION_UP -> if (carried >= 0) {
                drop(itemAt(event.x, event.y))
            } else if (down >= 0) {
                val item = down
                forget()
                tapped(item)
            }
            MotionEvent.ACTION_CANCEL -> {
                forget()
                if (carried >= 0) springBack()
            }
        }
        return true
    }

    private fun forget() {
        removeCallbacks(lift)
        down = -1
    }

    private fun tapped(item: Int) {
        playSoundEffect(android.view.SoundEffectConstants.CLICK)
        editor.tap(item)
        changed()
    }

    private fun drop(onto: Int) {
        if (onto < 0 || onto == carried) return springBack()
        if (!editor.dropOn(carried, onto)) {
            springBack()
            refused()
            return
        }
        carried = -1
        changed()
    }

    private fun springBack() {
        val (x, y) = finger.x to finger.y
        back = ValueAnimator.ofFloat(1f, 0f).apply {
            duration = BACK_MS
            addUpdateListener {
                val left = it.animatedValue as Float
                finger.set(took.x + (x - took.x) * left, took.y + (y - took.y) * left)
                if (left == 0f) settle() else invalidate()
            }
            start()
        }
    }

    private fun settle() {
        back?.removeAllUpdateListeners()
        back?.cancel()
        back = null
        carried = -1
        invalidate()
    }

    override fun onDetachedFromWindow() {
        forget()
        settle()
        super.onDetachedFromWindow()
    }

    override fun dispatchHoverEvent(event: MotionEvent): Boolean = speech.dispatchHoverEvent(event) || super.dispatchHoverEvent(event)

    override fun dispatchKeyEvent(event: KeyEvent): Boolean = speech.dispatchKeyEvent(event) || super.dispatchKeyEvent(event)

    override fun onFocusChanged(gainFocus: Boolean, direction: Int, previouslyFocusedRect: Rect?) {
        super.onFocusChanged(gainFocus, direction, previouslyFocusedRect)
        speech.onFocusChanged(gainFocus, direction, previouslyFocusedRect)
    }

    /** As a screen reader has it: the character, its row and place, whether it is the first. */
    private fun said(item: Int): String = editor.items[item].let { text ->
        val spot = grid?.spots?.getOrNull(item)
        listOfNotNull(
            text,
            tag(text),
            spot?.let { context.getString(R.string.long_press_spot, it.row, it.place) },
            context.getString(R.string.long_press_is_first).takeIf { text == editor.first },
        ).joinToString(", ")
    }

    // each character's moves too, so none needs a drag: up and down are only here
    private inner class Speech : ExploreByTouchHelper(this) {
        private fun item(id: Int) = editor.items.indexOfFirst { ids[it] == id }

        override fun getVirtualViewAt(x: Float, y: Float): Int = itemAt(x, y).let { if (it < 0) INVALID_ID else ids.getValue(editor.items[it]) }

        // row by row from the top, as seen
        override fun getVisibleVirtualViews(virtualViewIds: MutableList<Int>) {
            grid?.rows.orEmpty().reversed().flatten().filter { it >= 0 }.mapTo(virtualViewIds) { ids.getValue(editor.items[it]) }
        }

        override fun onPopulateNodeForVirtualView(virtualViewId: Int, node: AccessibilityNodeInfoCompat) {
            val item = item(virtualViewId)
            val box = if (item < 0) null else boxOf(item)
            node.contentDescription = if (item < 0) "" else said(item)
            @Suppress("DEPRECATION")
            node.setBoundsInParent(box?.let { Rect(it.left.toInt(), it.top.toInt(), it.right.toInt(), it.bottom.toInt()) } ?: Rect(0, 0, 1, 1))
            if (item < 0) return
            node.className = "android.widget.Button"
            node.isSelected = item == editor.selected
            node.isClickable = true
            node.addAction(AccessibilityNodeInfoCompat.ACTION_CLICK)
            if (editor.items[item] != editor.first) node.addAction(action(R.id.menu_make_first))
            val steps = editor.steps(item)
            MOVES.forEach { (id, toward) -> if (toward in steps) node.addAction(action(id)) }
            node.addAction(action(R.id.menu_delete))
        }

        private fun action(id: Int) = AccessibilityActionCompat(id, context.getString(ACTIONS.getValue(id)))

        override fun onPopulateEventForVirtualView(virtualViewId: Int, event: AccessibilityEvent) {
            event.contentDescription = item(virtualViewId).let { if (it < 0) "" else said(it) }
        }

        override fun onPerformActionForVirtualView(virtualViewId: Int, action: Int, arguments: Bundle?): Boolean {
            val item = item(virtualViewId).takeIf { it >= 0 } ?: return false
            if (action == AccessibilityNodeInfoCompat.ACTION_CLICK) {
                tapped(item)
                return true
            }
            if (action !in ACTIONS) return false
            if (editor.selected != item) editor.tap(item)
            val gone = editor.items[item]
            when (action) {
                R.id.menu_make_first -> editor.makeFirst()
                R.id.menu_delete -> editor.delete()
                else -> if (!editor.step(item, MOVES.getValue(action))) return false
            }
            changed()
            val now = editor.items.indexOf(gone)
            if (now >= 0) sendEventForVirtualView(virtualViewId, AccessibilityEvent.TYPE_WINDOW_CONTENT_CHANGED)
            @Suppress("DEPRECATION")
            announceForAccessibility(if (now >= 0) said(now) else context.getString(R.string.long_press_deleted, gone))
            return true
        }
    }

    /** For tests. */
    @VisibleForTesting
    internal fun spoken(): List<AccessibilityNodeInfoCompat> {
        val provider = speech.getAccessibilityNodeProvider(this) ?: return emptyList()
        return grid?.rows.orEmpty().reversed().flatten().filter { it >= 0 }.mapNotNull { provider.createAccessibilityNodeInfo(ids.getValue(editor.items[it])) }
    }

    /** For tests. */
    @VisibleForTesting
    internal fun perform(item: String, action: Int): Boolean =
        speech.getAccessibilityNodeProvider(this)?.performAction(ids.getValue(item), action, null) == true

    private companion object {
        const val ROOM_ROWS = 6
        const val EDGE_DP = 6
        const val ROUND_DP = 12
        const val KEY_ROUND_DP = 8
        const val LINE_DP = 2
        const val TAG_DP = 8
        // over the line round a selected item
        const val TAG_UP_DP = 3
        const val PALE_ALPHA = 0xB3
        const val TARGET_ALPHA = 0x40
        const val ALPHA_SHIFT = 24
        const val BACK_MS = 150L

        val MOVES = mapOf(
            R.id.menu_move_left to Toward.Left, R.id.menu_move_right to Toward.Right, R.id.menu_move_up to Toward.Up, R.id.menu_move_down to Toward.Down,
        )
        val ACTIONS = mapOf(
            R.id.menu_make_first to R.string.long_press_make_first, R.id.menu_move_left to R.string.long_press_move_left,
            R.id.menu_move_right to R.string.long_press_move_right, R.id.menu_move_up to R.string.long_press_move_up,
            R.id.menu_move_down to R.string.long_press_move_down, R.id.menu_delete to R.string.delete,
        )
    }
}
