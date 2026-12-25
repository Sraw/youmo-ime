/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2025 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.status

import android.view.View
import android.widget.ListPopupWindow
import androidx.annotation.VisibleForTesting
import androidx.core.view.ViewCompat
import androidx.core.view.accessibility.AccessibilityNodeInfoCompat.AccessibilityActionCompat
import androidx.core.view.isVisible
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.daemon.HostConnection
import org.fcitx.fcitx5.android.daemon.launchOnReady
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.engine.learn.control.LearningOp
import org.fcitx.fcitx5.android.engine.learn.control.LearningResult
import org.fcitx.fcitx5.android.host.StatusEntry
import org.fcitx.fcitx5.android.input.bar.BarIcons
import org.fcitx.fcitx5.android.input.bar.KawaiiBarComponent
import org.fcitx.fcitx5.android.input.bar.ToolbarButton
import org.fcitx.fcitx5.android.input.bar.ToolbarButtonLooks
import org.fcitx.fcitx5.android.input.bar.ui.ToolButton
import org.fcitx.fcitx5.android.input.broadcast.InputBroadcastReceiver
import org.fcitx.fcitx5.android.input.dependency.fcitx
import org.fcitx.fcitx5.android.input.dependency.imeScope
import org.fcitx.fcitx5.android.input.dependency.inputMethodService
import org.fcitx.fcitx5.android.input.dependency.theme
import org.fcitx.fcitx5.android.input.editorinfo.EditorInfoWindow
import org.fcitx.fcitx5.android.input.keyboard.KeyboardWindow
import org.fcitx.fcitx5.android.input.status.StatusAreaEntry.Android.Type.ClearRecent
import org.fcitx.fcitx5.android.input.status.StatusAreaEntry.Android.Type.FloatingToggle
import org.fcitx.fcitx5.android.input.status.StatusAreaEntry.Android.Type.HabitsToggle
import org.fcitx.fcitx5.android.input.status.StatusAreaEntry.Android.Type.InputMethod
import org.fcitx.fcitx5.android.input.status.StatusAreaEntry.Android.Type.Keyboard
import org.fcitx.fcitx5.android.input.status.StatusAreaEntry.Android.Type.KeyboardChoice
import org.fcitx.fcitx5.android.input.status.StatusAreaEntry.Android.Type.OneHandedToggle
import org.fcitx.fcitx5.android.input.status.StatusAreaEntry.Android.Type.ThemeList
import org.fcitx.fcitx5.android.input.theme.ThemeColors
import org.fcitx.fcitx5.android.input.wm.InputWindow
import org.fcitx.fcitx5.android.input.wm.InputWindowManager
import org.fcitx.fcitx5.android.utils.AppUtil
import org.mechdancer.dependency.manager.must
import splitties.dimensions.dp
import splitties.views.backgroundColor
import splitties.views.dsl.core.add
import splitties.views.dsl.core.horizontalLayout
import splitties.views.dsl.core.lParams
import splitties.views.dsl.core.matchParent
import splitties.views.dsl.core.textView
import splitties.views.dsl.core.verticalLayout
import splitties.views.dsl.core.wrapContent
import splitties.views.dsl.recyclerview.recyclerView
import splitties.views.recyclerview.gridLayoutManager
import timber.log.Timber

class StatusAreaWindow : InputWindow.ExtendedInputWindow<StatusAreaWindow>(),
    InputBroadcastReceiver {

    private val imeScope by manager.imeScope()
    private val fcitx: HostConnection by manager.fcitx()
    private val theme by manager.theme()
    private val windowManager: InputWindowManager by manager.must()
    private val bar: KawaiiBarComponent by manager.must()

    private val editorInfoInspector by AppPrefs.getInstance().internal.editorInfoInspector

    private val service by manager.inputMethodService()

    private var hostEntries = emptyList<StatusEntry>()

    // one told while the panel's own read was on its way is the newer
    private var statusesTold = 0

    private val actions by lazy { PanelActions(context, service, fcitx, imeScope, windowManager) }

    private val adapter: StatusAreaAdapter by lazy {
        object : StatusAreaAdapter() {
            override fun onItemClick(view: View, entry: StatusAreaEntry) {
                when (entry) {
                    is StatusAreaEntry.Host -> actions.activate(entry.action)
                    is StatusAreaEntry.Bar -> when (entry.button) {
                        ToolbarButton.KeySound, ToolbarButton.Vibration -> {
                            bar.press(entry.button, view)
                            show(hostEntries)
                        }
                        ToolbarButton.WordHint -> actions.toggleWordHint { show(hostEntries) }
                        // back on the letters, then as the bar's button: what it opens over them, what it types into the app
                        else -> {
                            windowManager.attachWindow(KeyboardWindow)
                            bar.press(entry.button, view)
                        }
                    }
                    is StatusAreaEntry.Android -> when (entry.type) {
                        InputMethod -> actions.inputMethodSettings()
                        Keyboard -> actions.keys()
                        ThemeList -> actions.themes()
                        OneHandedToggle -> actions.toggleOneHanded()
                        FloatingToggle -> actions.toggleFloating()
                        HabitsToggle -> {
                            actions.toggleHabits()
                            show(hostEntries)
                        }
                        ClearRecent -> actions.clearRecent(view)
                        KeyboardChoice -> actions.chooseKeyboard(view)
                    }
                }
            }

            override fun onItemLongClick(view: View, entry: StatusAreaEntry) =
                bar.buttonMenu.show(entry.button, view, actions) { show(hostEntries) }

            override val theme = this@StatusAreaWindow.theme
        }
    }

    // learning stopped reaching the disk: said on top of the panel while it lasts
    private val notSaving by lazy {
        context.textView {
            setText(R.string.learning_not_saving)
            textSize = 12f
            setTextColor(theme.keyTextColor)
            setPadding(dp(12), dp(8), dp(12), 0)
            isVisible = false
        }
    }

    val view by lazy {
        context.verticalLayout {
            ThemeColors.panel(ThemeManager.shownLook(theme).palette, ThemeManager.shownLook(theme).keys)?.let { backgroundColor = it }
            add(notSaving, lParams(matchParent, wrapContent))
            add(
                context.recyclerView {
                    layoutManager = gridLayoutManager(4)
                    adapter = this@StatusAreaWindow.adapter
                },
                lParams(matchParent, matchParent),
            )
        }
    }

    override fun onStatusAreaUpdate(entries: List<StatusEntry>) {
        statusesTold++
        show(entries)
    }

    private fun show(entries: List<StatusEntry>) {
        hostEntries = entries
        // an engine's own no bar can have (unikey's): always here, last
        val others = entries.filter { e -> ToolbarButton.entries.none { PanelActions.action(it) == e.name } }
        adapter.entries = (bar.panel(entries).mapNotNull(::entryOf) + others.map { StatusAreaEntry.fromEntry(context, it) }).toTypedArray()
    }

    private fun entryOf(button: ToolbarButton): StatusAreaEntry? {
        PanelActions.action(button)?.let { name ->
            return hostEntries.firstOrNull { it.name == name }?.let { StatusAreaEntry.fromEntry(context, it) }
        }
        val label = context.getString(ToolbarButtonLooks.of(button).label)
        return when (button) {
            ToolbarButton.Theme -> StatusAreaEntry.Android(label, ThemeList)
            ToolbarButton.InputMethodSettings -> StatusAreaEntry.Android(label, InputMethod)
            ToolbarButton.KeySettings -> StatusAreaEntry.Android(label, Keyboard)
            ToolbarButton.Keyboard -> StatusAreaEntry.Android(label, KeyboardChoice)
            ToolbarButton.OneHanded -> StatusAreaEntry.Android(label, OneHandedToggle, active = actions.oneHanded)
            ToolbarButton.Floating -> StatusAreaEntry.Android(label, FloatingToggle, active = actions.floating)
            // off, shown lit: the keyboard is not as the user left it
            ToolbarButton.Habits -> StatusAreaEntry.Android(
                if (actions.habitsOn) label else context.getString(R.string.learning_habits_on), HabitsToggle, active = !actions.habitsOn,
            )
            ToolbarButton.ClearRecent -> StatusAreaEntry.Android(label, ClearRecent)
            else -> {
                val available = bar.available(button)
                // greyed and said so, as on the bar
                val said = if (available || button != ToolbarButton.Handwriting) label else context.getString(R.string.handwriting_unavailable, label)
                StatusAreaEntry.Bar(button, said, active = bar.lit(button), available = available)
            }
        }
    }

    override fun onCreateView() = view

    private val editorInfoButton by lazy {
        ToolButton(context, R.drawable.ic_baseline_info_24, theme).apply {
            contentDescription = context.getString(R.string.editor_info_inspector)
            fitIcon()
            setOnClickListener { windowManager.attachWindow(EditorInfoWindow()) }
        }
    }

    private val settingsButton by lazy {
        ToolButton(context, BarIcons.APP_SETTINGS, theme).apply {
            contentDescription = context.getString(R.string.open_input_method_settings)
            fitIcon()
            setOnClickListener { AppUtil.launchMain(context) }
            setOnLongClickListener {
                AppUtil.launchMainToToolbar(context)
                true
            }
            ViewCompat.replaceAccessibilityAction(this, AccessibilityActionCompat.ACTION_LONG_CLICK, context.getString(R.string.toolbar_settings), null)
        }
    }

    private val barExtension by lazy {
        context.horizontalLayout {
            val width = dp(KawaiiBarComponent.buttonWidthDp(context))
            val height = dp(KawaiiBarComponent.heightDp(context))
            if (editorInfoInspector) {
                add(editorInfoButton, lParams(width, height))
            }
            add(settingsButton, lParams(width, height))
        }
    }

    override fun onCreateBarExtension() = barExtension

    override fun onAttached() {
        bar.handwriting.alsoChanged = { show(hostEntries) }
        val told = statusesTold
        fcitx.launchOnReady {
            val data = it.statusArea()
            // only whether it saves, not the overview (every list of the user's words counted on the fcitx thread before
            // the panel showed anything). One that fails leaves the notice off, the panel shown
            val saving = runCatching { (it.learning(LearningOp.Saving) as? LearningResult.Saving)?.saving }
                .onFailure { e -> if (e is CancellationException) throw e else Timber.w(e, "status panel: whether learning saves not read") }
                .getOrNull() ?: true
            imeScope.launch {
                notSaving.isVisible = !saving
                // a status sent after this read came first: shown last, the stale read left the toggles missing till the next status
                show(if (statusesTold == told) data else hostEntries)
            }
        }
    }

    override fun dismissMenu(): Boolean = actions.dismiss()

    override fun menuTakes(downTime: Long): Boolean = actions.menuTakes(downTime)

    // the keyboard hidden keeps the panel, not a menu over it
    override fun onFinishInput() {
        actions.dismiss()
    }

    override fun onDetached() {
        bar.handwriting.alsoChanged = null
        actions.dismiss()
    }

    @VisibleForTesting
    internal val shownMenu: ListPopupWindow? get() = actions.shownMenu
}
