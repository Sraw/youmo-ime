/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import android.content.Context
import android.graphics.Rect
import android.graphics.drawable.ColorDrawable
import android.graphics.drawable.Drawable
import android.graphics.drawable.StateListDrawable
import android.os.SystemClock
import android.util.TypedValue
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import android.widget.FrameLayout
import android.widget.HorizontalScrollView
import android.widget.LinearLayout
import android.widget.ListPopupWindow
import android.widget.ScrollView
import android.widget.TextView
import androidx.annotation.DrawableRes
import androidx.annotation.Keep
import androidx.annotation.VisibleForTesting
import androidx.constraintlayout.widget.ConstraintLayout
import androidx.core.view.ViewCompat
import androidx.core.view.isInvisible
import androidx.core.view.isVisible
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.core.KeySym
import org.fcitx.fcitx5.android.data.InputFeedbacks
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.prefs.ManagedPreference
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.engine.rs.RustScrollMenu
import org.fcitx.fcitx5.android.engine.rs.RustScrollTouch
import org.fcitx.fcitx5.android.engine.rs.RustTextVariables
import org.fcitx.fcitx5.android.input.AutoScaleTextView
import org.fcitx.fcitx5.android.input.IconMenu
import org.fcitx.fcitx5.android.input.LiveVariables
import org.fcitx.fcitx5.android.input.bar.BarIconDrawables
import org.fcitx.fcitx5.android.input.keyboard.canvas.KeyboardCanvasView
import org.fcitx.fcitx5.android.input.keyboard.canvas.PackIcons
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneIcons
import org.fcitx.fcitx5.android.input.keyboard.canvas.set
import org.fcitx.fcitx5.android.input.keys.ScrollListMenu
import org.fcitx.fcitx5.android.input.keys.ScrollListStore
import org.fcitx.fcitx5.android.input.learning.UndoChip
import org.fcitx.fcitx5.android.input.scene.KeyRef
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.input.shortcut.KeyShortcut
import org.fcitx.fcitx5.android.scene.Scene
import org.fcitx.fcitx5.android.scene.SlotNode
import org.fcitx.fcitx5.android.scene.engine.Input
import org.fcitx.fcitx5.android.scene.keys.ScrollDefaults
import org.fcitx.fcitx5.android.scene.keys.ScrollItem
import org.fcitx.fcitx5.android.scene.keys.ScrollLists
import org.fcitx.fcitx5.android.scene.layout.Direction
import org.fcitx.fcitx5.android.scene.layout.Slot
import org.fcitx.fcitx5.android.scene.theme.SoundKey
import org.fcitx.fcitx5.android.utils.AppUtil
import splitties.dimensions.dp
import splitties.views.dsl.constraintlayout.lParams
import splitties.views.dsl.constraintlayout.leftOfParent
import splitties.views.dsl.constraintlayout.topOfParent

/**
 * A scroll slot's items, a native view over the scene's slot (which draws the face): the nine keys' side column and
 * every `scroll`. Its touches come from the keyboard, a finger at a time ([BaseKeyboard]).
 */
internal class ScrollColumn(
    context: Context,
    theme: Theme,
    val vertical: Boolean,
    /** Items in view at once. */
    val show: Int,
    private val labels: () -> List<Label>,
    private val pick: (Int) -> Unit,
    /** TalkBack's actions on an item: the long press menu's. */
    private val actions: (Int) -> List<Pair<String, () -> Unit>> = { emptyList() },
    private val onScrolled: () -> Unit = {},
) {
    /** [icon] 0 for text; [said] what TalkBack reads where it is not the text. */
    data class Label(val text: String, @DrawableRes val icon: Int = 0, val said: String? = null)

    private val altColor = theme.altKeyTextColor
    private val pressColor = theme.keyPressHighlightColor
    private val icons = PackIcons.of(theme)

    private val items = LinearLayout(context).apply { orientation = if (vertical) LinearLayout.VERTICAL else LinearLayout.HORIZONTAL }

    private var itemSize = 0

    private val scrolled: Int get() = view.scrollX + view.scrollY

    // the item to bring to the top once laid out anew: a place is kept as an item, not as pixels of the old size
    private var keptItem = -1

    private fun sized(w: Int, h: Int, padding: Int) {
        if (itemSize > 0) keptItem = RustScrollTouch.restItem(scrolled.toFloat(), itemSize, shown.size, show)
        itemSize = ((if (vertical) h else w) - padding) / show
        for (i in 0 until items.childCount) items.getChildAt(i).layoutParams = itemParams()
    }

    private fun laidOut() {
        if (keptItem < 0) return
        scrollToItem(keptItem, smooth = false)
        keptItem = -1
    }

    private fun scrollToItem(item: Int, smooth: Boolean) {
        val to = item * itemSize
        when (val v = view) {
            is ScrollView -> if (smooth) v.smoothScrollTo(0, to) else v.scrollTo(0, to)
            is HorizontalScrollView -> if (smooth) v.smoothScrollTo(to, 0) else v.scrollTo(to, 0)
        }
    }

    private var held = false

    // a drag or fling come to rest goes on to the nearest whole item: stopped between two, an end showed half of one
    private val settle = Runnable {
        if (held || itemSize <= 0) return@Runnable
        val item = RustScrollTouch.restItem(scrolled.toFloat(), itemSize, shown.size, show)
        if (item >= 0 && item * itemSize != scrolled) scrollToItem(item, smooth = true)
    }

    private fun settleLater() {
        view.removeCallbacks(settle)
        view.postDelayed(settle, SETTLE_MS)
    }

    private fun touched(action: Int) {
        when (action) {
            MotionEvent.ACTION_DOWN -> {
                held = true
                view.removeCallbacks(settle)
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                held = false
                settleLater()
            }
        }
    }

    private fun itemParams(): LinearLayout.LayoutParams {
        val size = itemSize.takeIf { it > 0 } ?: view.dp(FIRST_SIZE_DP)
        return if (vertical) {
            LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, size)
        } else {
            LinearLayout.LayoutParams(size, LinearLayout.LayoutParams.MATCH_PARENT)
        }
    }

    val view: FrameLayout = if (vertical) {
        object : ScrollView(context) {
            override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
                super.onSizeChanged(w, h, oldw, oldh)
                sized(w, h, paddingTop + paddingBottom)
                post { items.requestLayout() }
            }

            override fun onLayout(changed: Boolean, l: Int, t: Int, r: Int, b: Int) {
                super.onLayout(changed, l, t, r, b)
                laidOut()
            }

            override fun dispatchTouchEvent(ev: MotionEvent): Boolean {
                touched(ev.actionMasked)
                return super.dispatchTouchEvent(ev)
            }

            override fun onScrollChanged(l: Int, t: Int, oldl: Int, oldt: Int) {
                super.onScrollChanged(l, t, oldl, oldt)
                if (!held) settleLater()
                onScrolled()
            }
        }.apply { isVerticalScrollBarEnabled = false }
    } else {
        object : HorizontalScrollView(context) {
            override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
                super.onSizeChanged(w, h, oldw, oldh)
                sized(w, h, paddingLeft + paddingRight)
                post { items.requestLayout() }
            }

            override fun onLayout(changed: Boolean, l: Int, t: Int, r: Int, b: Int) {
                super.onLayout(changed, l, t, r, b)
                laidOut()
            }

            override fun dispatchTouchEvent(ev: MotionEvent): Boolean {
                touched(ev.actionMasked)
                return super.dispatchTouchEvent(ev)
            }

            override fun onScrollChanged(l: Int, t: Int, oldl: Int, oldt: Int) {
                super.onScrollChanged(l, t, oldl, oldt)
                if (!held) settleLater()
                onScrolled()
            }
        }.apply { isHorizontalScrollBarEnabled = false }
    }.apply {
        overScrollMode = View.OVER_SCROLL_NEVER
        // its face is the scene's slot: the column draws only its items
        val keys = ThemeManager.shownLook(theme).keys
        val landscape = KeyboardArea.landscape(context)
        val h = dp(if (landscape) keys.gap.hLand else keys.gap.h)
        val v = dp(if (landscape) keys.gap.vLand else keys.gap.v)
        setPadding(h, v, h, v)
        addView(items)
        isInvisible = true
    }

    private var shown: List<Label> = emptyList()

    /** The labels read again, a press on a changed list cancelled; the layout pass clamps the place of one edited. */
    fun refresh(list: ScrollRefresh) {
        val anew = list.anew
        val now = labels()
        val changed = now != shown
        if (list.cancelsPress(changed)) cancelPress()
        val was = shown
        shown = now
        while (items.childCount < now.size) items.addView(item(items.childCount))
        for (i in 0 until items.childCount) {
            val v = items.getChildAt(i) as TextView
            v.isVisible = i < now.size
            if (v.isVisible) label(v, i, now[i], anew || now[i] != was.getOrNull(i), anew)
        }
        if (list.toStart(changed)) toStart()
    }

    /** The texts that are others now set anew, nothing else: neither a press nor the place in the list. */
    fun current() {
        val now = labels()
        if (now.size != shown.size) return
        val was = shown
        shown = now
        now.forEachIndexed { i, l ->
            if (l != was[i]) (items.getChildAt(i) as AutoScaleTextView).inPlace {
                text = l.text
                contentDescription = l.said
            }
        }
    }

    fun inSight(i: Int): Boolean = itemSize > 0 && (i + 1) * itemSize > scrolled && i * itemSize < scrolled + show * itemSize

    fun toStart() {
        keptItem = -1
        view.scrollTo(0, 0)
    }

    // a press on the list replaced is cancelled: its pick would take what now sits there
    private fun cancelPress() {
        MotionEvent.obtain(0L, 0L, MotionEvent.ACTION_CANCEL, 0f, 0f, 0).also {
            items.dispatchTouchEvent(it)
            it.recycle()
        }
        // and so is a click released but not run yet (View posts it on ACTION_UP)
        items.cancelPendingInputEvents()
    }

    val size: Int get() = shown.size

    /** How far a touch in the padding is to move to be on an item in sight: one scrolled past lies there, not drawn. */
    fun intoSight(x: Float, y: Float): Pair<Float, Float> {
        // the pixels no whole item takes show the next one's edge, at the list's end the one before's
        fun into(at: Float, from: Int, to: Int): Float {
            val over = (to - from) % show
            return if (to - from > 2 * over) at.coerceIn((from + over).toFloat(), to - over - 1f) - at else 0f
        }
        return if (vertical) {
            0f to into(y, view.paddingTop, view.height - view.paddingBottom)
        } else {
            into(x, view.paddingLeft, view.width - view.paddingRight) to 0f
        }
    }

    /** Of the item under ([x], [y]) in the view; -1 for none. */
    fun itemAt(x: Float, y: Float): Int {
        val at = if (vertical) y - view.paddingTop + view.scrollY else x - view.paddingLeft + view.scrollX
        return RustScrollTouch.itemAt(at, itemSize, shown.size)
    }

    /** Item [i]'s view: each item is one child, in order. */
    fun itemView(i: Int): View? = items.getChildAt(i)

    private val actionIds = HashMap<Int, List<Int>>()
    private val actionNames = HashMap<Int, List<String>>()

    // set again only when changed: each scene remade refreshes, and TalkBack hears of every action replaced
    private fun label(v: TextView, i: Int, l: Label, looks: Boolean, anew: Boolean) {
        if (looks) {
            v.text = l.text
            v.foreground = icon(v, i, l.icon)
            v.contentDescription = l.said
        }
        val now = actions(i)
        val names = now.map { it.first }
        if (!anew && actionNames[i] == names) return
        actionIds[i]?.forEach { ViewCompat.removeAccessibilityAction(v, it) }
        actionIds[i] = now.map { (name, run) -> ViewCompat.addAccessibilityAction(v, name) { _, _ -> run(); true } }
        actionNames[i] = names
    }

    // a theme's icon of the command's name, as the keys and the bar draw it; none till it is read, never the app's first
    private fun icon(v: TextView, i: Int, @DrawableRes res: Int): Drawable? {
        if (res == 0) return null
        val ready = { if (shown.getOrNull(i)?.icon == res) v.foreground = icon(v, i, res) }
        return BarIconDrawables.of(v.context, icons, SceneIcons.nameOf(res), res, altColor, v.dp(ICON_DP), ready)
    }

    // one line: a syllable longer than the column (zhuang) shrinks to fit, not wrapped onto a cut-off line
    private fun item(i: Int) = AutoScaleTextView(view.context).apply {
        setTextSize(TypedValue.COMPLEX_UNIT_DIP, ITEM_TEXT_DP)
        scaleMode = AutoScaleTextView.Mode.Proportional
        isSingleLine = true
        gravity = Gravity.CENTER
        foregroundGravity = Gravity.CENTER
        setTextColor(altColor)
        layoutParams = itemParams()
        // activated: the item a menu is open on, its press gone with the finger
        background = StateListDrawable().apply {
            addState(intArrayOf(android.R.attr.state_pressed), ColorDrawable(pressColor))
            addState(intArrayOf(android.R.attr.state_activated), ColorDrawable(pressColor))
        }
        isClickable = true
        setOnClickListener {
            InputFeedbacks.hapticFeedback(this)
            InputFeedbacks.soundEffect(SoundKey.LETTER)
            pick(i)
        }
    }

    /** Placed in [slot] (the keyboard's coordinates) in the keyboard's own layout pass: never a frame elsewhere. */
    fun place(slot: Rect?) {
        view.isInvisible = slot == null
        if (slot == null) return
        // set only when the slot moved: else the constraint pass (0×0) and this pass would fight, each
        // onSizeChanged posting another layout, never done
        val lp = view.layoutParams as? ConstraintLayout.LayoutParams
        val moved = lp == null || lp.leftMargin != slot.left || lp.topMargin != slot.top
        if (moved || lp.width != slot.width() || lp.height != slot.height()) {
            view.layoutParams = with(view.parent as ConstraintLayout) {
                lParams(slot.width(), slot.height()) {
                    topOfParent(slot.top)
                    leftOfParent(slot.left)
                }
            }
        }
        val exactly = { size: Int -> View.MeasureSpec.makeMeasureSpec(size, View.MeasureSpec.EXACTLY) }
        if (view.width != slot.width() || view.height != slot.height() || view.isLayoutRequested) {
            view.measure(exactly(slot.width()), exactly(slot.height()))
        }
        view.layout(slot.left, slot.top, slot.right, slot.bottom)
    }

    companion object {
        internal const val ITEM_TEXT_DP = 16f

        private const val FIRST_SIZE_DP = 40

        // longer than a fling's frames apart: no scroll this long is its end
        private const val SETTLE_MS = 80L

        private const val ICON_DP = 24

        /** A field's own list (`url`, `email`), as the scroll lists' rule reads the field. */
        fun fieldOf(address: AddressKeys): String? = when (address) {
            AddressKeys.URL -> ScrollDefaults.URL
            AddressKeys.EMAIL -> ScrollDefaults.EMAIL
            AddressKeys.NONE -> null
        }

        // the rule reads the input method by name; only English types differently here
        private fun ime(english: Boolean): String? = if (english) "english" else null

        /** The nine keys' marks as the input method types them, unless [english] or marked as they are. */
        fun text(list: String, item: ScrollItem.Text, english: Boolean, marks: Map<String, String>): String =
            ScrollLists.label(list, item, ime(english), marks) ?: item.text

        /** A command drawn as its icon, read as its name. */
        fun label(context: Context, list: String, item: ScrollItem, english: Boolean, marks: Map<String, String>): Label = when (item) {
            is ScrollItem.Text -> Label(text(list, item, english, marks))
            is ScrollItem.Variables -> Label(item.text)
            is ScrollItem.Command -> KeyCommand.ofKey(item.key)?.let { c -> KeyShortcutLooks.of(c).let { Label("", it.icon, context.getString(it.label)) } } ?: Label(item.key)
        }

        /** What a tap on [item] of [list] types; null for a command not run in a [password] field. */
        fun typed(list: String, item: ScrollItem, english: Boolean, marks: Map<String, String>, password: Boolean = false): KeyAction? =
            when (val t = ScrollLists.typed(list, item, ime(english), marks)) {
                is ScrollLists.Typed.Command ->
                    KeyCommand.ofKey(t.key)?.takeUnless { password && it.readsField }?.let { KeyAction.ShortcutAction(KeyShortcut.Command(it)) }
                is ScrollLists.Typed.Keypad -> SceneKeyDef.keypad(t.sym)?.let { KeyAction.SymAction(KeySym(it), NumLockState) }
                // English puts a word's space behind a mark
                is ScrollLists.Typed.English -> KeyAction.HostKeyAction(t.text)
                is ScrollLists.Typed.Commit -> KeyAction.CommitAction(t.text, punctuation = t.punctuation)
            }
    }
}

/**
 * A keyboard's columns, one for each `scroll` and `nine-side` slot of its scene by place, placed in its layout pass.
 * A finger landing in one is that column's alone ([target]): it scrolls it, taps or long presses an item.
 */
internal class ScrollColumns(
    private val keyboard: BaseKeyboard,
    private val theme: Theme,
    private val canvas: () -> KeyboardCanvasView?,
    private val marks: () -> Map<String, String>,
    private val act: (KeyAction) -> Unit,
    /** The notice above the keys, with its undo. */
    private val say: (String, UndoChip.Undo) -> Unit,
) {
    private class Column(val kind: String, val view: ScrollColumn) {
        var slot: SlotNode? = null
        var shown: ScrollLists.Shown = ScrollLists.Shown.Category(ScrollDefaults.NINE)
        var items: List<ScrollItem> = emptyList()
    }

    private val context: Context get() = keyboard.context

    private val columns = mutableListOf<Column>()

    private val pref = AppPrefs.getInstance().internal.scrollLists

    private var store = ScrollListStore.parse(pref.getValue())

    // a long press's change and settings' shown at once, as the key lists are
    @Keep
    private val listener = ManagedPreference.OnChangeListener<String> { _, v ->
        store = ScrollListStore.parse(v)
        update()
        // the nine keys' 1 shows what its column lacks
        canvas()?.invalidateScene()
    }

    init {
        pref.registerOnChangeListener(listener)
    }

    /** The nine keys' side column, there before any scene. */
    fun addSide() {
        add(ScrollLists.NINE_SIDE, vertical = true, show = Slot.DEFAULT_SHOW, at = columns.size)
    }

    private fun add(kind: String, vertical: Boolean, show: Int, at: Int) {
        lateinit var c: Column
        val view = ScrollColumn(context, theme, vertical, show, { labels(c) }, { pick(c, it) }, { actions(c, it) }, ::tellLive)
        c = Column(kind, view)
        columns.add(at, c)
        keyboard.addView(view.view, ConstraintLayout.LayoutParams(0, 0))
    }

    /** Null (a settings page's keyboard): as drawn. */
    var live: LiveVariables? = null
        set(value) {
            close()
            field = value
            tellLive()
        }

    // while the keyboard is in a window
    private var source: LiveVariables.Source? = null

    private fun close() {
        source?.close()
        source = null
    }

    /** The items of variables in sight, first made what they say now. */
    fun tellLive(attached: Boolean = keyboard.isAttachedToWindow) {
        if (!attached) return close()
        val shown = columns.filter { c -> c.view.view.isVisible && c.items.any { it is ScrollItem.Variables } }
        if (shown.isEmpty()) return source?.none() ?: Unit
        val to = source ?: live?.source(::tellLive)?.also { source = it } ?: return
        val clock = KeyClock.calendar()
        shown.forEach { it.view.current() }
        to.show(shown.flatMap { c -> c.items.filterIndexed { i, _ -> c.view.inSight(i) }.mapNotNull { (it as? ScrollItem.Variables)?.text } }, clock)
    }

    /** Over the keys: the column takes its touches, the keys' face under it is the slot's. */
    fun toFront() = columns.forEach { it.view.view.bringToFront() }

    private var placing = false

    // the nine keys' column shows as many as it always did, whatever the slot says
    private fun Column.fits(s: SlotNode, vertical: Boolean) =
        kind == s.kind && view.vertical == vertical && (kind == ScrollLists.NINE_SIDE || view.show == s.show)

    // by place: a slot of another kind or direction gets a column of its own; the nine keys' own stays, hidden
    private fun sync(slots: List<SlotNode>) {
        var added = false
        slots.forEachIndexed { i, s ->
            val vertical = s.direction == Direction.Vertical
            val c = columns.getOrNull(i)
            if (c == null || !c.fits(s, vertical)) {
                if (c != null) keyboard.removeView(columns.removeAt(i).view.view)
                add(s.kind, vertical, s.show, i)
                added = true
            }
            columns[i].slot = s
        }
        while (columns.size > slots.size && columns.last().kind != ScrollLists.NINE_SIDE) {
            keyboard.removeView(columns.removeAt(columns.lastIndex).view.view)
        }
        columns.drop(slots.size).forEach { it.slot = null }
        if (menuOn != null && menuOn !in columns) dismissMenu()
        // a scene remade for Shift or a key typed (English's nine keys, each key) reads the same: its items, menus and
        // TalkBack's names are not made again
        if (added || reading() != read) update()
    }

    // what [update] reads that a scene remade may change; the rest tells it itself (address, marks, the lists)
    private data class Read(val input: Input, val side: Input, val lists: List<String?>, val readOnly: Boolean)

    private var read: Read? = null

    private fun reading() = Read(keyboard.scrollInput(), keyboard.sideInput(), columns.map { it.slot?.list }, readOnly)

    @VisibleForTesting
    internal var updates = 0
        private set

    private val expected = Rect()

    fun built(scene: Scene?) {
        if (placing) return
        val c = canvas() ?: return
        // a scene remade for Shift or Return alone lays nothing out
        sync(scene?.slots.orEmpty().filter { it.kind in KINDS })
        val misplaced = columns.any { col ->
            val v = col.view.view
            val s = col.slot ?: return@any v.isVisible
            expected.set(s.bounds)
            expected.offset(c.left, c.top)
            !v.isVisible || v.left != expected.left || v.top != expected.top || v.right != expected.right || v.bottom != expected.bottom
        }
        if (misplaced) keyboard.requestLayout()
    }

    /** In the same pass as the canvas: never a frame elsewhere. */
    fun place() {
        val c = canvas() ?: return
        // reading the scene may make it, whose built() must not sync in the middle of this layout pass
        placing = true
        val slots = try {
            if (columns.isEmpty() && c.scene?.slots.orEmpty().none { it.kind in KINDS }) return
            c.slots(KINDS)
        } finally {
            placing = false
        }
        if (slots.indices.any { columns.getOrNull(it)?.slot !== slots[it].first }) sync(slots.map { it.first })
        columns.forEachIndexed { i, col -> col.view.place(slots.getOrNull(i)?.second?.apply { offset(c.left, c.top) }) }
        tellLive()
    }

    /** What each column shows read again: another list from its start, the same one edited where it was. */
    fun update() {
        updates++
        val now = reading().also { read = it }
        val field = ScrollColumn.fieldOf(keyboard.address)
        for (c in columns) {
            val columnInput = if (c.kind == ScrollLists.NINE_SIDE) now.side else now.input
            val was = c.shown
            val itemsWere = c.items
            c.shown = ScrollLists.shown(
                kind = c.kind,
                list = c.slot?.list,
                field = field,
                ime = columnInput.ime,
                composing = columnInput.composing,
            )
            c.items = (c.shown as? ScrollLists.Shown.Category)?.let { store[it.id] }.orEmpty()
            val list = ScrollRefresh.of(was, itemsWere, c.shown, c.items)
            if (menuOn === c && list.closesMenu) dismissMenu()
            c.view.refresh(list)
        }
        tellLive()
    }

    /** Another field: every column from its start, a menu open put away. */
    fun toStart() {
        dismissMenu()
        columns.forEach { it.view.toStart() }
    }

    private fun filled(items: List<ScrollItem>) = ScrollListStore.filled(items) { RustTextVariables.at(it, KeyClock.calendar()) }

    private fun labels(c: Column): List<ScrollColumn.Label> = when (val s = c.shown) {
        ScrollLists.Shown.Syllables -> keyboard.columnSaid().let { said -> keyboard.columnSyllables().mapIndexed { i, it -> ScrollColumn.Label(it, said = said.getOrNull(i)) } }
        is ScrollLists.Shown.Category -> filled(c.items).map { ScrollColumn.label(context, s.id, it, keyboard.columnEnglish, marks()) }
    }

    private fun pick(c: Column, i: Int) {
        val action = when (val s = c.shown) {
            ScrollLists.Shown.Syllables -> keyboard.pickSyllable(i)
            is ScrollLists.Shown.Category -> c.items.getOrNull(i)?.let { ScrollColumn.typed(s.id, filled(listOf(it)).single(), keyboard.columnEnglish, marks(), keyboard.inPasswordField) }
        }
        action?.let(act)
    }

    // syllables are the typing's, no list's
    private fun menuFor(c: Column, i: Int): ScrollListMenu? {
        val s = c.shown as? ScrollLists.Shown.Category ?: return null
        return c.items.getOrNull(i)?.let { ScrollListMenu(s.id, i, it) }
    }

    // a newer version's lists are left as they are; before the first unlock a change would be lost to the
    // credential-encrypted copy synced over it
    private val readOnly: Boolean get() = store.newer || FcitxApplication.getInstance().isDirectBootMode

    // read once: every item's TalkBack names are made again on each refresh
    private val opNames by lazy(LazyThreadSafetyMode.NONE) { ScrollListMenu.Op.entries.associateWith { context.getString(A11Y.getValue(it)) } }

    // the item at [i] when run, as the view it is on shows it now
    private fun actions(c: Column, i: Int): List<Pair<String, () -> Unit>> {
        val entries = menuFor(c, i)?.let { RustScrollMenu.entries(it, store, readOnly) } ?: return emptyList()
        return entries.filter { it.enabled }.map { e -> opNames.getValue(e.op) to { menuFor(c, i)?.let { run(c, it, e.op) } ?: Unit } }
    }

    // as the column shows it: a mark converted, a command by its name
    private fun named(menu: ScrollListMenu): String =
        ScrollColumn.label(context, menu.list, filled(listOf(menu.item)).single(), keyboard.columnEnglish, marks()).let { it.said ?: it.text }

    private fun run(c: Column, menu: ScrollListMenu, op: ScrollListMenu.Op) {
        if (op == ScrollListMenu.Op.Edit) {
            if (!readOnly) AppUtil.launchMainToScrollList(context, menu.list)
            return
        }
        val change = RustScrollMenu.change(menu, store, (c.shown as? ScrollLists.Shown.Category)?.id, op, readOnly) ?: return
        val said = when (op) {
            ScrollListMenu.Op.Remove -> context.getString(R.string.scroll_list_removed, named(menu))
            else -> context.getString(R.string.scroll_list_moved_to_front)
        }
        pref.setValue(change.text)
        say(said, UndoChip.Undo({ RustScrollMenu.undone(change.undo, store, readOnly)?.let(pref::setValue) }))
    }

    private var popupMenu: ListPopupWindow? = null
    private var menuOn: Column? = null
    private var menuAnchor: View? = null
    private var menuClosed = 0L

    /** True where one was up. */
    fun dismissMenu(): Boolean {
        val open = popupMenu ?: return false
        closed()
        open.dismiss()
        return true
    }

    /** A touch going down closes the menu: true where it was up or went as the touch went down, the touch then only closing it. */
    fun takes(downTime: Long): Boolean = dismissMenu() || downTime <= menuClosed

    private fun closed() {
        menuAnchor?.isActivated = false
        popupMenu = null
        menuOn = null
        menuAnchor = null
        menuClosed = SystemClock.uptimeMillis()
    }

    @VisibleForTesting
    internal val shownMenu: ListPopupWindow? get() = popupMenu

    private fun open(c: Column, menu: ScrollListMenu, entries: List<ScrollListMenu.Entry>, anchor: View) {
        val rows = entries.map { e ->
            val label = when (e.op) {
                ScrollListMenu.Op.ToFront -> context.getString(R.string.scroll_list_to_front)
                ScrollListMenu.Op.Edit -> context.getString(R.string.scroll_list_edit)
                ScrollListMenu.Op.Remove -> context.getString(R.string.scroll_list_remove, named(menu))
            }
            IconMenu.Row(label, ICONS.getValue(e.op), e.enabled)
        }
        dismissMenu()
        menuOn = c
        menuAnchor = anchor
        anchor.isActivated = true
        popupMenu = IconMenu(anchor, rows) { run(c, menu, entries[it].op) }.show { if (it === popupMenu) closed() }
    }

    private fun hit(c: Column, x: Float, y: Float): Boolean {
        val v = c.view.view
        return v.isVisible && x >= v.left && x < v.right && y >= v.top && y < v.bottom
    }

    fun at(x: Float, y: Float): Boolean = columns.any { hit(it, x, y) }

    /** Null off every column; a second finger on one taken does nothing, or its events would reset the first's drag. */
    fun target(x: Float, y: Float, taken: Collection<TouchTarget>): TouchTarget? {
        val i = columns.indexOfFirst { hit(it, x, y) }
        if (i < 0) return null
        val c = columns[i]
        val first = taken.firstOrNull { it is ColumnTarget && it.column === c } as ColumnTarget?
        // two fingers on one column are no tap: the first's press goes too, unless it already scrolls
        first?.crowded()
        return if (first != null) Busy else ColumnTarget(c, i)
    }

    private object Busy : TouchTarget {
        override val ref = KeyRef(REF)
        override val enabled = false
        override fun send(event: MotionEvent, action: Int, pointerIndex: Int) = Unit
        override fun cancel() = Unit
    }

    private inner class ColumnTarget(val column: Column, place: Int) : TouchTarget {
        override val ref = KeyRef("$REF$place")
        override val enabled = true

        private var downTime = 0L

        // the whole touch moved alike, so a drag out of the column still scrolls by as much
        private var shift = 0f to 0f
        private val touch = RustScrollTouch<ScrollItem>(ViewConfiguration.get(context).scaledTouchSlop)
        private val longPress = Runnable {
            val item = touch.wake(SystemClock.uptimeMillis()) { column.items.getOrNull(it) }
            if (item >= 0) showMenu(item)
        }

        private val scrolled: Int get() = column.view.view.let { it.scrollX + it.scrollY }

        /** Another finger landed on the column. */
        fun crowded() {
            if (touch.crowded(scrolled)) cancel()
        }

        override fun send(event: MotionEvent, action: Int, pointerIndex: Int) {
            if (!touch.live) return
            val v = column.view.view
            if (action == MotionEvent.ACTION_DOWN) {
                shift = column.view.intoSight(event.getX(pointerIndex) - v.left, event.getY(pointerIndex) - v.top)
            }
            val x = event.getX(pointerIndex) + shift.first
            val y = event.getY(pointerIndex) + shift.second
            when (action) {
                MotionEvent.ACTION_DOWN -> {
                    downTime = event.eventTime
                    val item = column.view.itemAt(x - v.left, y - v.top)
                    val delay = AppPrefs.getInstance().keyboard.longPressDelay.getValue().toLong()
                    val now = SystemClock.uptimeMillis()
                    touch.down(now, x, y, scrolled, item, column.items.getOrNull(item), delay)
                    if (touch.wakeAt != KeyGesture.NEVER) keyboard.postDelayed(longPress, touch.wakeAt - now)
                }
                MotionEvent.ACTION_UP -> touch.up()
            }
            forward(event.eventTime, action, x - v.left, y - v.top)
            if (action == MotionEvent.ACTION_MOVE) touch.moved(x, y, scrolled)
            if (touch.wakeAt == KeyGesture.NEVER) keyboard.removeCallbacks(longPress)
        }

        private fun forward(time: Long, action: Int, x: Float, y: Float) {
            val e = MotionEvent.obtain(downTime, time, action, x, y, 0)
            column.view.view.dispatchTouchEvent(e)
            e.recycle()
        }

        private fun showMenu(item: Int) {
            val menu = menuFor(column, item) ?: return
            val entries = RustScrollMenu.entries(menu, store, readOnly) ?: return
            val anchor = column.view.itemView(item) ?: return
            forward(SystemClock.uptimeMillis(), MotionEvent.ACTION_CANCEL, 0f, 0f)
            InputFeedbacks.hapticFeedback(keyboard, longPress = true)
            touch.menuOpened()
            open(column, menu, entries, anchor)
        }

        override fun cancel() {
            val told = touch.cancel()
            keyboard.removeCallbacks(longPress)
            if (told) forward(SystemClock.uptimeMillis(), MotionEvent.ACTION_CANCEL, 0f, 0f)
        }
    }

    companion object {
        private const val SCROLL = "scroll"
        private val KINDS = setOf(SCROLL, ScrollLists.NINE_SIDE)

        /** A finger's target: a column's place, no key's. */
        private const val REF = "scroll:"

        private val ICONS = mapOf(
            ScrollListMenu.Op.ToFront to R.drawable.ic_baseline_arrow_upward_24,
            ScrollListMenu.Op.Edit to R.drawable.ic_baseline_edit_24,
            ScrollListMenu.Op.Remove to R.drawable.ic_baseline_delete_24,
        )

        private val A11Y = mapOf(
            ScrollListMenu.Op.ToFront to R.string.a11y_scroll_list_to_front,
            ScrollListMenu.Op.Edit to R.string.a11y_scroll_list_edit,
            ScrollListMenu.Op.Remove to R.string.a11y_scroll_list_remove,
        )
    }
}
