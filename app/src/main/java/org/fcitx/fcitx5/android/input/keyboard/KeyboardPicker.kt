/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import android.content.Context
import android.view.View
import android.widget.PopupMenu
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.core.EngineState
import org.fcitx.fcitx5.android.data.layout.CustomKeyboards
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.prefs.EnglishKeyboard
import org.fcitx.fcitx5.android.data.prefs.PinyinKeyboard
import org.fcitx.fcitx5.android.data.prefs.ShuangpinKeyboard
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.engine.rs.RustImKeyboards

/** The input view is made anew for a pick. [im] is asked as it opens: the input method as the keyboard last heard. */
class KeyboardPicker(private val context: Context, private val im: () -> String) {

    data class Offered(val keyboard: ImKeyboard, val layout: CustomChoice? = null)

    /** The one in use second; null where it has no choice. */
    fun offered(): Pair<List<Offered>, Offered>? {
        val name = im()
        val scheme = EngineState.shuangpinScheme
        val prefs = AppPrefs.getInstance().keyboard
        val chosen = prefs.imKeyboards()
        // listed now, a file or two read where changed
        val all = prefs.offeredLayouts(chosen).listed(name, chosen, CustomKeyboards.all())
        if (RustImKeyboards.choices(name, scheme).isEmpty() && !(onlyOwn(name, scheme) && RustImKeyboards.offers(name, scheme, all))) return null
        val customs = RustImKeyboards.customs(name, scheme, all)
        val builtIn = RustImKeyboards.choices(name, scheme).ifEmpty { listOf(ImKeyboard.FULL) }
        val custom = chosen.customOf(name)
        val current = when (val k = RustImKeyboards.effective(name, chosen.of(name), scheme, custom)) {
            ImKeyboard.CUSTOM -> Offered(k, custom)
            else -> Offered(k)
        }
        return builtIn.map { Offered(it) } + customs.map { Offered(ImKeyboard.CUSTOM, it) } to current
    }

    /** The user's layouts asked only for a table, as last listed: no file read on the main thread as an input starts. */
    fun offers(): Boolean {
        val name = im()
        val scheme = EngineState.shuangpinScheme
        if (RustImKeyboards.choices(name, scheme).isNotEmpty()) return true
        if (!onlyOwn(name, scheme)) return false
        val prefs = AppPrefs.getInstance().keyboard
        val chosen = prefs.imKeyboards { null }
        return RustImKeyboards.offers(name, scheme, prefs.offeredLayouts(chosen).listed(name, chosen, CustomKeyboards.listed()))
    }

    // a table, or 双拼 under 乱序17: no keyboard of the app's to choose, only the user's layouts it may be typed on
    private fun onlyOwn(name: String, scheme: ShuangpinScheme) = InputMethodCatalog.hasTableKeys(name) || own17(name, scheme)

    private fun own17(name: String, scheme: ShuangpinScheme) = name == InputMethodCatalog.SHUANGPIN && RustImKeyboards.ownKeyboard(scheme)

    /** Null where the input method has no choice. The caller dismisses it. */
    fun show(anchor: View): PopupMenu? {
        val (choices, current) = offered() ?: return null
        val name = im()
        return PopupMenu(context, anchor).apply {
            for ((i, offered) in choices.withIndex()) {
                // as each page lists them; a layout of the user's, 「17 键（自定义）」
                val label = offered.layout?.let { KeyboardLabels.custom(context, it) }
                    ?: context.getString(R.string.shuangpin_luan17).takeIf { own17(name, EngineState.shuangpinScheme) }
                    ?: KeyboardLabels.label(context, name, offered.keyboard, context.getString(labelOf(name, offered.keyboard)))
                menu.add(GROUP, i, i, label).apply {
                    isCheckable = true
                    isChecked = offered.keyboard == current.keyboard && offered.layout?.id == current.layout?.id
                }
            }
            menu.setGroupCheckable(GROUP, true, true)
            setOnMenuItemClickListener { item ->
                pick(choices[item.itemId], current)
                true
            }
            show()
        }
    }

    /** [picked] from the list, [current] ticked. */
    fun pick(picked: Offered, current: Offered) {
        val name = im()
        // the base ticked in place of a layout of the user's that does not read: picking it stores it; not 乱序17's own,
        // which stands for a layout waiting for another scheme
        val stored = AppPrefs.getInstance().keyboard.imKeyboards { null }.of(name)
        val unread = picked.layout == null && stored == ImKeyboard.CUSTOM && !own17(name, EngineState.shuangpinScheme)
        if (picked != current || unread) {
            AppPrefs.getInstance().keyboard.setImKeyboard(name, picked.keyboard, picked.layout?.id)
        }
    }

    private companion object {
        const val GROUP = 1

        // each input method's preference names its own
        fun labelOf(im: String, keyboard: ImKeyboard): Int = when (im) {
            InputMethodCatalog.SHUANGPIN -> ShuangpinKeyboard.of(keyboard).stringRes
            InputMethodCatalog.ENGLISH -> EnglishKeyboard.of(keyboard).stringRes
            InputMethodCatalog.PINYIN -> PinyinKeyboard.of(keyboard).stringRes
            else -> R.string.pinyin_keyboard_full
        }
    }
}
