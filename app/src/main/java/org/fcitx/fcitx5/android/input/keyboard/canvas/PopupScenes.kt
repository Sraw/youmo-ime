/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard.canvas

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.Rect
import android.os.Bundle
import android.view.MotionEvent
import android.view.View
import android.view.accessibility.AccessibilityEvent
import androidx.annotation.VisibleForTesting
import androidx.core.view.ViewCompat
import androidx.core.view.accessibility.AccessibilityNodeInfoCompat
import androidx.customview.widget.ExploreByTouchHelper
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.theme.BoardImages
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.engine.rs.RustSceneA11y
import org.fcitx.fcitx5.android.engine.rs.RustScenes
import org.fcitx.fcitx5.android.input.scene.CanvasFrame
import org.fcitx.fcitx5.android.input.scene.PopupA11y
import org.fcitx.fcitx5.android.scene.Parsed
import org.fcitx.fcitx5.android.scene.Op
import org.fcitx.fcitx5.android.scene.Scene
import org.fcitx.fcitx5.android.scene.engine.Env
import org.fcitx.fcitx5.android.scene.engine.Input
import org.fcitx.fcitx5.android.scene.engine.TextMeasurer
import timber.log.Timber
import kotlin.math.floor

/** Each popup's scene made in the environment the keyboard is in now, so its looks are the keyboard's. */
class PopupScenes(
    private val view: View,
    theme: Theme,
    /** A test's, to make the engine fail. */
    @VisibleForTesting measuring: (TextMeasurer) -> TextMeasurer = { it },
    /** A test's, to refuse the engine's answers from some point on: Rust keeps sizes measured, so a measurer turned broken is never asked. */
    @VisibleForTesting private val refusing: () -> Boolean = { false },
) {
    // the built-in where the engine makes nothing of the theme or refused its keys' scene: popups shown still
    private val theme = SceneBoard.drawnTheme(theme)
    private val look = ThemeManager.shownLook(this.theme)
    private val fonts = SceneFonts.of(this.theme, look)
    private val measurer = measuring(AndroidTextMeasurer(fonts))
    private val sceneTheme = SceneThemes.of(this.theme, look)
    private val pack = SceneThemes.packOf(this.theme)

    // none where the keys fell back to the built-in
    private val icons = PackIcons.of(this.theme)

    /** Asked once, so a theme with none (every built-in one) asks the engine nothing more. */
    val moves: Boolean by lazy {
        sceneTheme?.styles.orEmpty().any { s -> s.selectors.any { it.widget in POPUP_WIDGETS } && ("appear" in s.values || "transition" in s.values) }
    }

    val ready: Boolean get() = sceneTheme != null

    /** A test's, that they follow the keys. */
    @VisibleForTesting
    internal val drawsIn: String get() = theme.name

    fun env(): Env = SceneEnvs.of(view, look, theme.isDark, view.width, view.height, Input())

    /** Null where neither the theme nor the built-in converted (nothing drawn, logged). */
    fun builder(env: Env = env()): RustScenes.RustPopups? = sceneTheme?.let { RustScenes.popups(it, env, measurer, pack) }

    /** A failure logged and null: never the views instead, and never a popup not drawn that a lift would still type. */
    fun <T> made(what: String, made: Parsed<T>?): T? = when (val m = if (made != null && refusing()) Parsed.Failed(0, "refused by a test") else made) {
        is Parsed.Ok -> m.value
        is Parsed.Failed -> null.also { Timber.w("popup %s not made: %s", what, m.problems) }
        null -> null
    }

    val density: Double get() = view.resources.displayMetrics.density.toDouble()

    fun view(context: Context): PopupSceneView = PopupSceneView(context, ::painter)

    fun painter(view: View) = ScenePainter(view, look, BoardImages.NONE, fonts, icons)
}

/**
 * [outset] round it where its shadow reaches: a view draws nothing outside itself. TalkBack reads one
 * virtual node a key, the one in focus selected.
 */
@SuppressLint("ViewConstructor")
class PopupSceneView internal constructor(context: Context, painter: (View) -> ScenePainter) : View(context) {

    private val painter = painter(this)

    private val speech = Speech()

    init {
        ViewCompat.setAccessibilityDelegate(this, speech)
    }

    /** Px each side. */
    val outset = Rect()

    /** Where it is placed moves by as much. */
    var onOutsetChanged: ((was: Rect, now: Rect) -> Unit)? = null

    var scene: Scene? = null
        set(value) {
            val before = Rect(outset)
            val resized = value?.width != field?.width || value?.height != field?.height
            field = value
            outset.setEmpty()
            if (value != null) {
                val out = CanvasFrame.popupOutset(value)
                outset.set(out[0], out[1], out[2], out[3])
            }
            // a focus moved draws again, its size the same; its shadow's reach is its size too
            if (outset != before) onOutsetChanged?.invoke(before, Rect(outset))
            if (resized || outset != before) requestLayout()
            invalidate()
            nodesRead = null
            speech.reading.clear()
            speech.invalidateRoot()
        }

    val sceneWidth: Int get() = scene?.width?.let { floor(it).toInt() } ?: 0
    val sceneHeight: Int get() = scene?.height?.let { floor(it).toInt() } ?: 0

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        setMeasuredDimension(sceneWidth + outset.left + outset.right, sceneHeight + outset.top + outset.bottom)
    }

    override fun onDraw(canvas: Canvas) {
        val s = scene ?: return
        canvas.save()
        canvas.translate(outset.left.toFloat(), outset.top.toFloat())
        painter.draw(canvas, s.base)
        s.keys.forEach { painter.draw(canvas, it.ops(false)) }
        canvas.restore()
    }

    override fun dispatchHoverEvent(event: MotionEvent): Boolean = speech.dispatchHoverEvent(event) || super.dispatchHoverEvent(event)

    // as its view was; no click, as the views had none (picked as the finger lifts)
    private inner class Speech : ExploreByTouchHelper(this) {
        val reading = NodeReading({ resources.configuration.locales[0] }, ::sendEventForVirtualView)

        override fun getVirtualViewAt(x: Float, y: Float): Int =
            scene?.let { RustSceneA11y.popupAt(it, outset.left, outset.top, x.toDouble(), y.toDouble()) }?.takeIf { it >= 0 } ?: INVALID_ID

        override fun getVisibleVirtualViews(virtualViewIds: MutableList<Int>) {
            nodes().mapTo(virtualViewIds) { it.key }
        }

        override fun onPopulateNodeForVirtualView(virtualViewId: Int, node: AccessibilityNodeInfoCompat) {
            // asked of a key gone with the last scene: a node there must still have bounds and words
            val k = nodes().find { it.key == virtualViewId }
            node.contentDescription = k?.words.orEmpty()
            node.text = k?.text.orEmpty()
            @Suppress("DEPRECATION")
            node.setBoundsInParent(k?.bounds?.let { Rect(it[0], it[1], it[2], it[3]) } ?: Rect())
            node.isSelected = k?.selected == true
            node.isEnabled = k?.enabled == true
            node.className = if (k?.image == true) IMAGE_CLASS else TEXT_CLASS
            // not a TextView's line or page: one line, no page
            reading.node(virtualViewId, k?.words, node)
        }

        override fun onPopulateEventForVirtualView(virtualViewId: Int, event: AccessibilityEvent) {
            reading.populate(virtualViewId, words(virtualViewId), event)
        }

        // picked as the finger lifts (PopupComponent): nothing done here
        override fun onPerformActionForVirtualView(virtualViewId: Int, action: Int, arguments: Bundle?): Boolean =
            reading.perform(virtualViewId, words(virtualViewId), action, arguments) ?: false
    }

    // the scene does not change while shown: read once, not again for each node and event TalkBack asks of
    private var nodesRead: List<PopupA11y>? = null

    private fun nodes(): List<PopupA11y> {
        val s = scene ?: return emptyList()
        return nodesRead ?: RustSceneA11y.popupNodes(s, outset.left, outset.top).map {
            if (s.keys[it.key].id != PENCIL) return@map it
            val said = context.getString(R.string.a11y_edit_key_list)
            PopupA11y(it.key, said, said, it.bounds, it.selected, it.enabled, it.image)
        }.also { nodesRead = it }
    }

    private fun words(key: Int): String? = nodes().find { it.key == key }?.words

    /** For tests. */
    @VisibleForTesting
    fun spokenKeys(): List<AccessibilityNodeInfoCompat> {
        val provider = speech.getAccessibilityNodeProvider(this) ?: return emptyList()
        return nodes().mapNotNull { provider.createAccessibilityNodeInfo(it.key) }
    }

    private companion object {

        const val TEXT_CLASS = "android.widget.TextView"
        const val IMAGE_CLASS = "android.widget.ImageView"
    }
}

private val POPUP_WIDGETS = setOf("popup", "preview", "menu")

// the engine's node of the one over a long press's list
private const val PENCIL = "popup/edit"
