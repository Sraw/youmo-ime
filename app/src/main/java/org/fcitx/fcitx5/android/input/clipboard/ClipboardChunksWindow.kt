/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.clipboard

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.drawable.GradientDrawable
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import android.view.ViewGroup
import android.widget.FrameLayout
import android.widget.TextView
import androidx.annotation.VisibleForTesting
import androidx.core.view.isVisible
import androidx.lifecycle.lifecycleScope
import androidx.recyclerview.widget.RecyclerView
import com.google.android.flexbox.FlexWrap
import com.google.android.flexbox.FlexboxLayoutManager
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.daemon.engineOrNull
import org.fcitx.fcitx5.android.data.clipboard.ClipboardManager
import org.fcitx.fcitx5.android.data.clipboard.db.ClipboardEntry
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.engine.rs.RustClipboardChunks
import org.fcitx.fcitx5.android.engine.rs.RustSwipePick
import org.fcitx.fcitx5.android.input.FcitxInputMethodService
import org.fcitx.fcitx5.android.input.bar.KawaiiBarComponent
import org.fcitx.fcitx5.android.input.clipboard.ClipboardChunks.Chunk
import org.fcitx.fcitx5.android.input.dependency.fcitx
import org.fcitx.fcitx5.android.input.dependency.imeScope
import org.fcitx.fcitx5.android.input.dependency.inputMethodService
import org.fcitx.fcitx5.android.input.dependency.theme
import org.fcitx.fcitx5.android.input.keyboard.KeyboardWindow
import org.fcitx.fcitx5.android.input.keyboard.canvas.ScenePanels
import org.fcitx.fcitx5.android.input.wm.InputWindow
import org.fcitx.fcitx5.android.input.wm.InputWindowManager
import org.fcitx.fcitx5.android.scene.engine.PanelLooks
import org.fcitx.fcitx5.android.utils.clipboardManager
import org.mechdancer.dependency.manager.must
import splitties.dimensions.dp
import splitties.views.backgroundColor
import splitties.views.dsl.core.Ui
import splitties.views.dsl.core.add
import splitties.views.dsl.core.horizontalLayout
import splitties.views.dsl.core.lParams
import splitties.views.dsl.core.wrapContent
import splitties.views.dsl.recyclerview.recyclerView
import splitties.views.setPaddingDp

/**
 * 「上屏」 commits those picked in the order tapped or swept (a sweep's appended in text order). [id]: the entry split,
 * used as a paste uses it; [page]: the panel's page it was opened from, null from the bar's suggestion (back to the keys).
 * [sensitive]: 「复制」 marks its copy as the entry is.
 */
class ClipboardChunksWindow(
    private val text: String,
    private val id: Int,
    private val page: ClipboardPage?,
    private val sensitive: Boolean,
    private val filter: ClipFilter = ClipFilter(),
) : InputWindow.ExtendedInputWindow<ClipboardChunksWindow>() {

    private val service: FcitxInputMethodService by manager.inputMethodService()
    private val windowManager: InputWindowManager by manager.must()
    private val theme by manager.theme()
    private val fcitx by manager.fcitx()
    private val imeScope by manager.imeScope()

    private val returnAfterPaste by AppPrefs.getInstance().clipboard.clipboardReturnAfterPaste
    private val moveUsedFirst by AppPrefs.getInstance().clipboard.clipboardMoveUsedFirst

    // the model's split runs on the engine's thread, which typing waits on
    private val shown = RustClipboardChunks.cut(text, MAX_CHARS)

    private val ui by lazy {
        ClipboardChunksUi(context, theme, ScenePanels.clipboard(context, theme), shown, cut = shown.length < text.length, onCopy = {
            context.clipboardManager.setPrimaryClip(ClipboardEntry.clipOf(it, sensitive))
            service.say(R.string.text_copied)
        }) {
            if (!service.pasteText(it, sensitive)) return@ClipboardChunksUi
            // now, not when it closes as the panel's: no list here to shift under the finger
            if (moveUsedFirst) service.lifecycleScope.launch { ClipboardManager.used(listOf(id)) }
            if (ClipboardWindow.returnsAfterPaste(returnAfterPaste || service.overVoiceBoard)) windowManager.attachWindow(KeyboardWindow)
        }
    }

    private var splitJob: Job? = null

    override fun onCreateView(): View = ui.root

    override fun onAttached() {
        // cluster by cluster at once; the model's words when it answers
        ui.show(RustClipboardChunks.chunks(shown))
        splitJob = imeScope.launch {
            // no engine: the clusters stay
            modelChunks(shown) { fcitx.engineOrNull("clipboard words") { wordBoundaries(it) } }?.let(ui::show)
        }
    }

    override fun onDetached() {
        splitJob?.cancel()
    }

    override val title: String by lazy { context.getString(R.string.clipboard_split) }

    override val returnTo: (() -> InputWindow)? = page?.let { from -> { ClipboardWindow(backFrom = from, chosen = filter) } }
    override val returnLabel = if (page == null) R.string.back_to_keyboard else R.string.back_to_clipboard

    private val extension by lazy {
        context.horizontalLayout {
            gravity = Gravity.END
            add(ui.resetButton, lParams(wrapContent, dp(KawaiiBarComponent.heightDp(context))))
            add(ui.copyButton, lParams(wrapContent, dp(KawaiiBarComponent.heightDp(context))))
            add(ui.commitButton, lParams(wrapContent, dp(KawaiiBarComponent.heightDp(context))))
        }
    }

    override fun onCreateBarExtension(): View = extension

    companion object {
        const val MAX_CHARS = 5000
        private const val WORDS_MS = 1000L

        /** 北 → 北京; 北 and 京 → 北京. */
        internal fun remap(picked: List<Chunk>, pieces: List<Chunk>): List<Chunk> =
            picked.mapNotNull { p -> pieces.firstOrNull { it.from <= p.from && p.to <= it.to } }.distinct()

        /** Null with no Chinese, or past [WORDS_MS] (the engine busy or not ready): the clusters shown stay. */
        internal suspend fun modelChunks(text: String, boundaries: suspend (List<String>) -> Map<String, IntArray>?): List<Chunk>? {
            val runs = RustClipboardChunks.hanRuns(text)
            if (runs.isEmpty()) return null
            val words = withTimeoutOrNull(WORDS_MS) { boundaries(runs) } ?: return null
            return RustClipboardChunks.chunks(text, words)
        }
    }
}

/** [cut]: [text] is the entry's start only, said at the end. */
class ClipboardChunksUi(
    override val ctx: Context,
    private val theme: Theme,
    private val look: PanelLooks.Clipboard,
    private val text: String,
    private val cut: Boolean,
    private val onCopy: (String) -> Unit,
    private val onCommit: (String) -> Unit,
) : Ui {

    private var pieces: List<Chunk> = emptyList()

    val picked = ArrayList<Chunk>()

    @VisibleForTesting
    internal var bound = 0

    private val radius = ScenePanels.clipboardRadius(ctx, look)

    private fun barButton(label: Int, onClick: () -> Unit) = TextView(ctx).apply {
        text = ctx.getString(label)
        textSize = 15f
        gravity = Gravity.CENTER
        setPaddingDp(12, 0, 12, 0)
        setTextColor(theme.altKeyTextColor)
        setOnClickListener { onClick() }
    }

    private fun take(then: (String) -> Unit) {
        if (picked.isEmpty()) return
        val joined = RustClipboardChunks.join(text, pieces, picked)
        pick(emptyList())
        then(joined)
    }

    val commitButton = barButton(R.string.clipboard_split_commit) { take(onCommit) }

    val copyButton = barButton(R.string.clipboard_split_copy) { take(onCopy) }

    val resetButton = barButton(R.string.clipboard_split_reset) { pick(emptyList()) }

    private class Holder(val cell: FrameLayout, val label: TextView, val badge: TextView) : RecyclerView.ViewHolder(cell)

    private fun background(color: Int) = GradientDrawable().apply {
        cornerRadius = radius
        setColor(color)
    }

    private val adapter = object : RecyclerView.Adapter<Holder>() {
        override fun getItemCount() = pieces.size + if (cut) 1 else 0

        override fun onCreateViewHolder(parent: ViewGroup, viewType: Int): Holder {
            val label = TextView(ctx).apply {
                textSize = 16f
                minWidth = dp(40)
                gravity = Gravity.CENTER
                setPaddingDp(10, 6, 10, 6)
                setTextColor(look.color.value)
            }
            val badge = TextView(ctx).apply {
                textSize = 10f
                gravity = Gravity.CENTER
                minWidth = dp(14)
                setPaddingDp(3, 0, 3, 0)
                setTextColor(theme.accentKeyTextColor)
                background = GradientDrawable().apply {
                    cornerRadius = dp(7).toFloat()
                    setColor(theme.accentKeyBackgroundColor)
                }
                isVisible = false
            }
            val cell = FrameLayout(ctx).apply {
                addView(label, FrameLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT))
                addView(badge, FrameLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, dp(14), Gravity.TOP or Gravity.END))
                layoutParams = FlexboxLayoutManager.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT)
                    .apply { setMargins(dp(MARGIN_DP), dp(MARGIN_DP), dp(MARGIN_DP), dp(MARGIN_DP)) }
            }
            return Holder(cell, label, badge)
        }

        override fun onBindViewHolder(holder: Holder, position: Int) {
            bound++
            if (position >= pieces.size) {
                // what was not split: nothing to tap
                holder.label.text = ctx.getString(R.string.clipboard_split_cut, ClipboardChunksWindow.MAX_CHARS)
                holder.label.alpha = 0.6f
                // a picked chunk's holder comes here with its colour
                holder.label.setTextColor(look.color.value)
                holder.badge.isVisible = false
                holder.cell.background = null
                holder.cell.setOnClickListener(null)
                holder.cell.isClickable = false
                return
            }
            val piece = pieces[position]
            val order = picked.indexOf(piece)
            holder.label.text = piece.text
            holder.label.alpha = 1f
            holder.badge.isVisible = order >= 0
            holder.badge.text = (order + 1).toString()
            holder.cell.background = background(if (order >= 0) theme.genericActiveBackgroundColor else look.fill.value)
            // the colour made for the active background it sits on
            holder.label.setTextColor(if (order >= 0) theme.genericActiveForegroundColor else look.color.value)
            holder.cell.setOnClickListener { pick(if (order >= 0) picked - piece else picked + piece) }
        }
    }

    private val sweep = object : RecyclerView.OnItemTouchListener {
        private val slop = ViewConfiguration.get(ctx).scaledTouchSlop.toFloat()
        private val edge = ctx.dp(32)
        // a finger clamped into the grid lands on the edge row's cells, not the gap around them
        private val margin = ctx.dp(MARGIN_DP)
        private val step = ctx.dp(8)
        private var anchor = -1
        private var downX = 0f
        private var downY = 0f
        // toward an edge is measured from the far side
        private var minY = 0f
        private var maxY = 0f
        private var x = 0f
        private var y = 0f
        private var swipe: RustSwipePick<Chunk>? = null

        private val scroll = object : Runnable {
            override fun run() {
                if (swipe == null) return
                val by = step * RustSwipePick.scrollDirection(y, minY, maxY, root.height, edge, slop)
                if (by == 0) return
                // no frames spent (and a grid shorter than two bands never spins)
                if (!root.canScrollVertically(by)) return
                root.scrollBy(0, by)
                follow()
                root.postOnAnimation(this)
            }
        }

        fun end() {
            anchor = -1
            swipe = null
            root.removeCallbacks(scroll)
        }

        private fun position(rv: RecyclerView, e: MotionEvent): Int? =
            rv.findChildViewUnder(e.x, e.y)?.let(rv::getChildAdapterPosition)?.takeIf { it != RecyclerView.NO_POSITION }

        // a finger past the grid's edge as over the row at that edge, so the range follows the auto-scroll
        private fun follow() {
            val s = swipe ?: return
            val left = (root.paddingLeft + margin).toFloat()
            val top = (root.paddingTop + margin).toFloat()
            val cx = x.coerceIn(left, maxOf(left, (root.width - root.paddingRight - margin - 1).toFloat()))
            val cy = y.coerceIn(top, maxOf(top, (root.height - root.paddingBottom - margin - 1).toFloat()))
            val at = root.findChildViewUnder(cx, cy)?.let(root::getChildAdapterPosition) ?: return
            if (at == RecyclerView.NO_POSITION) return
            val now = s.to(at)
            if (now != picked) pick(now)
        }

        override fun onInterceptTouchEvent(rv: RecyclerView, e: MotionEvent): Boolean {
            when (e.actionMasked) {
                MotionEvent.ACTION_DOWN -> {
                    end()
                    anchor = position(rv, e)?.takeIf { it < pieces.size } ?: -1
                    downX = e.x
                    downY = e.y
                    minY = e.y
                    maxY = e.y
                }
                MotionEvent.ACTION_MOVE -> {
                    if (anchor < 0) return false
                    // before the sweep is taken too
                    minY = minOf(minY, e.y)
                    maxY = maxOf(maxY, e.y)
                    when (RustSwipePick.startsSwipe(e.x - downX, e.y - downY, slop)) {
                        null -> {}
                        false -> anchor = -1
                        true -> {
                            // taking the gesture cancels the cell's click and keeps a parent from scrolling
                            rv.parent?.requestDisallowInterceptTouchEvent(true)
                            swipe = RustSwipePick(pieces, picked.toList(), anchor)
                            onTouchEvent(rv, e)
                            return true
                        }
                    }
                }
                // a second finger: the sweep ends where it is, the picks kept
                MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL, MotionEvent.ACTION_POINTER_DOWN -> end()
            }
            return false
        }

        override fun onTouchEvent(rv: RecyclerView, e: MotionEvent) {
            when (e.actionMasked) {
                MotionEvent.ACTION_MOVE -> {
                    x = e.x
                    y = e.y
                    minY = minOf(minY, y)
                    maxY = maxOf(maxY, y)
                    follow()
                    rv.removeCallbacks(scroll)
                    if (swipe != null && RustSwipePick.scrollDirection(y, minY, maxY, rv.height, edge, slop) != 0) rv.postOnAnimation(scroll)
                }
                MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL, MotionEvent.ACTION_POINTER_DOWN -> end()
            }
        }

        override fun onRequestDisallowInterceptTouchEvent(disallowIntercept: Boolean) {
            // a cell asking its parents: nothing of the sweep's
        }
    }

    override val root: RecyclerView = recyclerView {
        backgroundColor = theme.barColor
        setPaddingDp(4, 4, 4, 4)
        clipToPadding = false
        layoutManager = FlexboxLayoutManager(ctx).apply { flexWrap = FlexWrap.WRAP }
        adapter = this@ClipboardChunksUi.adapter
        itemAnimator = null
        addOnItemTouchListener(sweep)
    }

    // a sweep picks at each piece it passes: only those whose colour or number changed are bound again
    private fun pick(now: List<Chunk>) {
        val was = orders()
        choose(now)
        val order = orders()
        pieces.forEachIndexed { i, piece -> if (was[piece] != order[piece]) adapter.notifyItemChanged(i) }
    }

    private fun orders(): Map<Chunk, Int> = picked.withIndex().associate { (i, piece) -> piece to i }

    private fun choose(now: List<Chunk>) {
        val keep = now.toList()
        picked.clear()
        picked += keep
        for (button in listOf(copyButton, commitButton)) {
            button.isEnabled = picked.isNotEmpty()
            button.alpha = if (button.isEnabled) 1f else DISABLED_ALPHA
        }
    }

    @SuppressLint("NotifyDataSetChanged")
    fun show(pieces: List<Chunk>) {
        // a sweep's anchor and range index the pieces replaced: it ends, its picks remapped like any
        sweep.end()
        this.pieces = pieces
        choose(ClipboardChunksWindow.remap(picked, pieces))
        adapter.notifyDataSetChanged()
    }

    private companion object {
        const val DISABLED_ALPHA = 0.4f
        const val MARGIN_DP = 3
    }
}
