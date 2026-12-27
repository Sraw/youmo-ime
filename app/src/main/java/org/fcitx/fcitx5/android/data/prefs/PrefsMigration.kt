/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.prefs

import android.content.SharedPreferences
import androidx.core.content.edit
import org.fcitx.fcitx5.android.data.layout.CustomLayouts
import org.fcitx.fcitx5.android.data.prefs.AppPrefs.Companion.KEY_DRAWING
import org.fcitx.fcitx5.android.data.prefs.AppPrefs.Companion.KEY_LISTS
import org.fcitx.fcitx5.android.data.prefs.AppPrefs.Companion.KEY_POPUPS
import org.fcitx.fcitx5.android.data.prefs.AppPrefs.Companion.KEY_SWIPES
import org.fcitx.fcitx5.android.data.prefs.AppPrefs.Companion.PID
import org.fcitx.fcitx5.android.data.prefs.AppPrefs.Companion.POPUP_OVERRIDES
import org.fcitx.fcitx5.android.data.prefs.AppPrefs.Companion.SWIPE_DOWN
import org.fcitx.fcitx5.android.data.prefs.AppPrefs.Companion.SWIPE_DOWN_POSITION
import org.fcitx.fcitx5.android.data.prefs.AppPrefs.Companion.SWIPE_UP
import org.fcitx.fcitx5.android.data.prefs.AppPrefs.Companion.SWIPE_UP_POSITION
import org.fcitx.fcitx5.android.data.prefs.AppPrefs.Companion.T9_LETTERS
import org.fcitx.fcitx5.android.data.prefs.AppPrefs.Companion.T9_SYMBOLS
import org.fcitx.fcitx5.android.engine.rs.RustBarRules
import org.fcitx.fcitx5.android.engine.rs.RustKeySettings
import org.fcitx.fcitx5.android.input.bar.ToolbarButton
import org.fcitx.fcitx5.android.input.keyboard.KeyDrawing
import org.fcitx.fcitx5.android.input.keyboard.KeyMarkPosition
import org.fcitx.fcitx5.android.input.keyboard.PanelLayouts
import org.fcitx.fcitx5.android.input.keyboard.SwipeLayers
import org.fcitx.fcitx5.android.input.keyboard.SwipeLayersChoice
import org.fcitx.fcitx5.android.input.keys.KeyLists
import org.fcitx.fcitx5.android.input.keys.KeyListsCache
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlots
import org.fcitx.fcitx5.android.scene.rules.KeyMarks
import timber.log.Timber

/** What older versions stored, made this one's settings; each step is run again where a backup brings the old ones back. */
class PrefsMigration(private val prefs: AppPrefs, private val sharedPreferences: SharedPreferences) {

    private val internal get() = prefs.internal

    private val keyboard get() = prefs.keyboard

    /**
     * The settings no version reads any more removed, as a 0.4 install or a backup of one has them,
     * and 标点位置 stored where 快捷键图标位置 is moved ([settleMarkPositions]): at every start, a
     * backup restored (an import) being read at the next.
     */
    fun run() {
        // gone with the old drawing (060-render-p2 S8): 0.6's betas' switch of the redraw, vivo's touch routing to
        // the key views (the scene's keys always take their touches so), and 扩大按键触摸区 (the engine always
        // gives a key its cell to the edge); voice_polish, the voice's 整理 switch, gone with it always on; and
        // last_candidate_reading, the 注音 style 0.6.0's handwriting pad's 注 key turned back on, gone with the pad;
        // calculation_replaces_sum, gone with the bar offering both of a sum's results; a stored one, of any type, read
        // by nothing
        val stale = RETIRED.filter(sharedPreferences::contains)
        if (stale.isNotEmpty()) sharedPreferences.edit { stale.forEach(::remove) }
        migrateSwipe()
        migrateSwipeSlots()
        migrateKeyDrawing()
        migrateKeyHandwriting()
        offerHandwriting()
        settleMarkPositions()
        migrateKeyLists()
        // after: a new install's key_lists is written by the migration, and the mark must be in it
        RustKeySettings.KeyCopy.entries.forEach(::copyOnce)
        migrateOfferedLayouts()
        moveLayoutGestures()
    }

    /** `key_lists` and `key_swipes` where [moveLayoutGestures] is still to do, else null. */
    fun unmovedGestures(): Pair<String, String>? {
        val lists = prefs.storedKeyLists() ?: return null
        val swipes = runCatching { sharedPreferences.getString(KEY_SWIPES, "") }.getOrNull() ?: return null
        return (lists to swipes).takeIf { RustKeySettings.layoutGesturesDone(lists, swipes) == false }
    }

    /** What 0.8.0 took from the user's layouts' files held and swiped, made the user's settings once; both texts in one write, so a kill loses none. */
    fun moveLayoutGestures() {
        val (lists, swipes) = unmovedGestures() ?: return
        val used = keyboard.imKeyboards().layouts.values + PanelLayouts.Panel.entries.map { keyboard.panelLayout(it).getValue() }
        // one not read for now: tried again at the next start
        val texts = CustomLayouts.texts(used.toSet()) ?: return
        val (movedLists, movedSwipes) = RustKeySettings.layoutGestures(lists, swipes, texts) ?: return
        sharedPreferences.edit { putString(KEY_LISTS, movedLists).putString(KEY_SWIPES, movedSwipes) }
    }

    /** Before any change is stored: at the first start of this version, and the first after an older backup's restore. */
    private fun migrateOfferedLayouts() {
        if (!keyboard.storedOffered().isNullOrEmpty()) return
        runCatching { keyboard.setOfferedLayouts(keyboard.offeredLayouts()) }.onFailure { Timber.w(it, "the layouts offered not stored") }
    }

    /**
     * 0.5's long presses ([POPUP_OVERRIDES], [T9_SYMBOLS]; beta2's [KEY_POPUPS] no longer read) as [AppPrefs.Internal.keyLists]
     * (060-keys-unify §4.3), through `@1` to `@2` (060-row-unlock §5, its rows by the user's 按键字母):
     * run while it is neither `@2` nor later (never stored, a 0.5 or beta backup restored), once. A stored `@1` (a beta's) is not
     * kept: rebuilt from 0.5's as if none were stored. A later version's (`@4`) left as it is. The old ones kept as
     * they are, for a downgrade (§4.4).
     */
    private fun migrateKeyLists() {
        val sp = sharedPreferences
        // stored as another type (a bad backup): read as unset, never a crash at every start
        fun storedString(key: String) = runCatching { sp.getString(key, null) }.getOrNull()
        if (!KeyLists.needsMigration(prefs.storedKeyLists())) return
        // not migrated: as they are till a start that can
        val moved = KeyListsCache.migrated(KeyListsCache.Old(storedString(POPUP_OVERRIDES), storedString(T9_SYMBOLS)), storedString(T9_LETTERS)) ?: return
        moved.lost.forEach { Timber.i("long press not kept: %s", it) }
        sp.edit { putString(KEY_LISTS, moved.text) }
    }

    private fun copyOnce(copy: RustKeySettings.KeyCopy) {
        val swipes = runCatching { sharedPreferences.getString(KEY_SWIPES, null) }.getOrNull()
        val (lists, slots) = runCatching { RustKeySettings.copied(copy, prefs.storedKeyLists(), swipes) }
            .onFailure { Timber.w(it, "a renamed key's settings not copied") }.getOrNull() ?: return
        if (lists == null && slots == null) return
        sharedPreferences.edit {
            lists?.let { putString(KEY_LISTS, it) }
            // none stored: 0.5's swipes wait for a start that can migrate them, and one stored would drop them there
            slots?.takeIf { sharedPreferences.contains(KEY_SWIPES) }?.let { putString(KEY_SWIPES, it) }
        }
    }

    /**
     * 上滑图标位置 stored in 下滑图标位置's place, which the settings page never stores (an import, a
     * backup), stored as the keyboard reads it ([KeyMarks.settled]): 滑动图标位置's page shows where it is drawn.
     */
    private fun settleMarkPositions() {
        val up = keyboard.swipeUpPosition.getValue()
        val settled = settledUp(up, keyboard.swipeDownPosition.getValue())
        if (settled != up) keyboard.swipeUpPosition.setValue(settled)
    }

    /**
     * 0.5's 滑动 ([SWIPE_LAYERS]), the shortcuts set (`key_shortcuts`), 标点位置 and 快捷键图标位置 as
     * 0.6's slots, 上滑 and 下滑 and their places: what a swipe did on every key it
     * does after. Run while any of the old ones is stored (a 0.5 backup restored too) or the slots never
     * were; the old ones removed. 滑动 never set: 0.5's default on an upgrade ([PID] stored: a start ran
     * before), the new one on a new install, stored without the library: at the next start it would pass for an upgrade.
     */
    private fun migrateSwipeSlots() {
        val sp = sharedPreferences
        val old = OLD_SWIPE.any(sp::contains)
        if (!old && sp.contains(KEY_SWIPES)) return
        if (!old && !sp.contains(PID)) {
            sp.edit { putString(KEY_SWIPES, SwipeSlots.Default.serialize()) }
            return
        }
        // each read as unset where it is stored as another type (a bad backup): never a crash at every start
        fun storedString(key: String) = runCatching { sp.getString(key, null) }.getOrNull()
        fun storedPosition(key: String, default: KeyMarkPosition) =
            storedString(key)?.let { v -> KeyMarkPosition.entries.firstOrNull { it.name == v } }?.at ?: default.at
        val layers = storedString(SWIPE_LAYERS)?.let { v -> SwipeLayersChoice.entries.firstOrNull { it.name == v } }?.layers
        // the library not loaded, or its code panicked: the old ones wait for a start that can
        val moved = runCatching {
            RustKeySettings.swipes(
                layers,
                upgraded = sp.contains(PID),
                shortcuts = storedString(KEY_SHORTCUTS).orEmpty(),
                symbolAt = storedPosition(PUNCTUATION_POSITION, KeyMarkPosition.TopRight),
                shortcutAt = storedPosition(SHORTCUT_MARK_POSITION, KeyMarkPosition.TopLeft),
            )
        }.onFailure { Timber.e(it, "the old swipes not migrated") }.getOrNull() ?: return
        // a 0.6 setting already there (set, then a 0.5 backup's old ones merged in by hand) is the user's newer
        val keep = sp.contains(KEY_SWIPES)
        sp.edit {
            if (!keep) {
                putString(KEY_SWIPES, moved.slots)
                // one stored was set while the old ones waited: the user's newer
                if (!moved.up && !sp.contains(SWIPE_UP)) putBoolean(SWIPE_UP, false)
                if (!moved.down && !sp.contains(SWIPE_DOWN)) putBoolean(SWIPE_DOWN, false)
                if (moved.upAt != KeyMarks.At.TopRight && !sp.contains(SWIPE_UP_POSITION)) putString(SWIPE_UP_POSITION, KeyMarkPosition.of(moved.upAt).name)
                if (moved.downAt != KeyMarks.At.TopLeft && !sp.contains(SWIPE_DOWN_POSITION)) putString(SWIPE_DOWN_POSITION, KeyMarkPosition.of(moved.downAt).name)
            }
            OLD_SWIPE.forEach(::remove)
        }
    }

    /**
     * 0.5's 划动输入标点符号及数字 as 滑动 ([SwipeLayers.fromLegacy]): the symbol the way it was, the
     * shortcuts the other, off both off. A 滑动 set already is kept, the old one dropped all the same.
     */
    private fun migrateSwipe() {
        if (!sharedPreferences.contains(SWIPE_SYMBOL_BEHAVIOR)) return
        // stored as another type (a bad backup, edited by hand): read as unset, never a crash at every start
        val legacy = runCatching { sharedPreferences.getString(SWIPE_SYMBOL_BEHAVIOR, null) }.getOrNull()
        sharedPreferences.edit {
            if (!sharedPreferences.contains(SWIPE_LAYERS)) {
                putString(SWIPE_LAYERS, SwipeLayersChoice.of(SwipeLayers.fromLegacy(legacy)).name)
            }
            remove(SWIPE_SYMBOL_BEHAVIOR)
        }
    }

    /**
     * 0.5's two switches 滑行输入 and 笔画筛选 as 在键上划: glide if it was on, else the stroke filter if
     * that was, else off. Both on (the page never stored that: a backup, edited by hand) reads as glide, the
     * older and wider of the two. One set already is kept, the old two dropped all the same.
     */
    private fun migrateKeyDrawing() {
        if (!sharedPreferences.contains(GLIDE_TYPING) && !sharedPreferences.contains(STROKE_FILTER)) return
        // stored as another type: read as off, never a crash at every start
        fun on(key: String) = runCatching { sharedPreferences.getBoolean(key, false) }.getOrDefault(false)
        sharedPreferences.edit {
            if (!sharedPreferences.contains(KEY_DRAWING)) {
                val drawing = when {
                    on(GLIDE_TYPING) -> KeyDrawing.Glide
                    on(STROKE_FILTER) -> KeyDrawing.StrokeFilter
                    else -> KeyDrawing.Off
                }
                putString(KEY_DRAWING, drawing.name)
            }
            remove(GLIDE_TYPING)
            remove(STROKE_FILTER)
        }
    }

    /**
     * 0.6.0's 在键上划 = 键盘手写 as 关, the toolbar's 手写 pinned for it (061-handwriting-toolbar §6.2): not turned
     * on, as one that wrote on the keys only now and then would find the letters not typing. The stored name is
     * read as it is, not through [KeyDrawing], which no longer has it. Told once ([AppPrefs.Internal.keyHandwritingUnseen]).
     */
    private fun migrateKeyHandwriting() {
        val stored = runCatching { sharedPreferences.getString(KEY_DRAWING, null) }.getOrNull()
        if (stored != OLD_KEY_HANDWRITING) return
        sharedPreferences.edit {
            putString(KEY_DRAWING, KeyDrawing.Off.name)
            putBoolean(internal.keyHandwritingUnseen.key, true)
        }
        pinHandwriting()
    }

    /**
     * The toolbar's 手写 shown first at the bar's right, where the user arranged the bar ([AppPrefs.Internal.toolbarButtons]
     * stored); one never arranged has it so already (the crate's default).
     */
    fun pinHandwriting() {
        val stored = internal.toolbarButtons.getValue()
        if (stored.isEmpty()) return
        // the library's code panicked: left as it is rather than a crash at every start
        runCatching { RustBarRules.withHandwritingPinned(stored) }.onSuccess(internal.toolbarButtons::setValue)
    }

    /**
     * The toolbar's 手写 shown at the bar's right after 表情 where the user arranged the bar before it was there to
     * choose (RustBarRules.handwritingNeverOffered): at every start, a 0.6.0 backup restored too; one the user took
     * off since is left so.
     */
    private fun offerHandwriting() {
        val stored = internal.toolbarButtons.getValue()
        val firstLook = !internal.toolbarHandwritingLooked.getValue()
        // the list's own answer: asking would load the library on the main thread at every start
        val answered = stored.isEmpty() || (!firstLook && stored.split(',').any { it.removePrefix(HIDDEN_BUTTON) == ToolbarButton.Handwriting.key })
        if (!answered) {
            // unanswered (no library, or its code panicked), the first look is kept for a start that has it
            val offered = runCatching {
                RustBarRules.handwritingNeverOffered(stored, firstLook)?.let { never -> if (never) RustBarRules.withHandwritingOffered(stored) else stored }
            }.onFailure { Timber.w(it, "handwriting not offered on the toolbar") }.getOrNull() ?: return
            if (offered != stored) internal.toolbarButtons.setValue(offered)
        }
        if (firstLook) internal.toolbarHandwritingLooked.setValue(true)
    }

    private companion object {
        // 0.4's: English on the nine keys while 九键's 中/英 had brought it there, gone with the key (I1)
        const val ENGLISH_ON_NINE_KEYS = "english_on_nine_keys"
        val RETIRED = listOf(
            ENGLISH_ON_NINE_KEYS, "canvas_keyboard", "vivo_keypress_workaround", "expand_keypress_area", "voice_polish", "last_candidate_reading",
            "rust_engine", "rust_engine_off_by_panics", "stroke_page_hint_shown", "swipe_guard_hint_shown",
            "calculation_replaces_sum",
        )

        // before an unticked button's name in [Internal.toolbarButtons]
        const val HIDDEN_BUTTON = "-"

        // 0.5's swipe setting, and 0.5.1's that took its place
        const val SWIPE_SYMBOL_BEHAVIOR = "swipe_symbol_behavior"
        const val SWIPE_LAYERS = "swipe_layers"
        const val KEY_SHORTCUTS = "key_shortcuts"
        const val PUNCTUATION_POSITION = "punctuation_position"
        const val SHORTCUT_MARK_POSITION = "shortcut_mark_position"
        val OLD_SWIPE = listOf(SWIPE_LAYERS, KEY_SHORTCUTS, PUNCTUATION_POSITION, SHORTCUT_MARK_POSITION)

        // 0.5's two switches, and 0.6's one list that took their place
        const val GLIDE_TYPING = "glide_typing"
        const val STROKE_FILTER = "stroke_filter"

        // 0.6.0's 在键上划 = 键盘手写, now the toolbar's 手写 (migrateKeyHandwriting)
        const val OLD_KEY_HANDWRITING = "Handwriting"
    }
}

// where the up mark is drawn with the down one's at [down]: moved off it if it is there (KeyMarks.settled)
private fun settledUp(up: KeyMarkPosition, down: KeyMarkPosition) =
    KeyMarkPosition.of(KeyMarks.settled(up.at, down.at).symbol)
