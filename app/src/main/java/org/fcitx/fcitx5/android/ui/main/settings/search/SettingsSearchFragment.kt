/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings.search

import android.content.Context
import android.os.Bundle
import android.os.SystemClock
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputMethodManager
import android.widget.TextView
import androidx.core.content.getSystemService
import androidx.core.view.isVisible
import androidx.core.widget.doAfterTextChanged
import androidx.fragment.app.Fragment
import androidx.fragment.app.activityViewModels
import androidx.fragment.app.viewModels
import androidx.lifecycle.lifecycleScope
import androidx.navigation.NavController
import androidx.navigation.NavDestination
import androidx.navigation.fragment.findNavController
import androidx.recyclerview.widget.DividerItemDecoration
import androidx.recyclerview.widget.LinearLayoutManager
import androidx.recyclerview.widget.RecyclerView
import com.google.android.material.snackbar.Snackbar
import com.google.android.material.textfield.TextInputLayout
import kotlinx.coroutines.launch
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.ui.main.MainViewModel
import org.fcitx.fcitx5.android.ui.main.settings.SettingsRoute
import org.fcitx.fcitx5.android.engine.rs.RustSettingsSearch
import org.fcitx.fcitx5.android.ui.search.SettingsSearch
import org.fcitx.fcitx5.android.utils.materialTextInput
import org.fcitx.fcitx5.android.utils.navigateWithAnim
import org.fcitx.fcitx5.android.utils.styledColor
import splitties.dimensions.dp
import splitties.views.backgroundColor
import splitties.views.dsl.core.add
import splitties.views.dsl.core.lParams
import splitties.views.dsl.core.matchParent
import splitties.views.dsl.core.textView
import splitties.views.dsl.core.verticalLayout
import splitties.views.dsl.core.wrapContent
import splitties.views.setPaddingDp
import timber.log.Timber

/** Finds a setting by name or by what it says, on any page; a result opens its page at it. */
class SettingsSearchFragment : Fragment() {

    // null until the index lands off the main thread: what is typed meanwhile is searched then
    private var search: RustSettingsSearch<SettingsIndex.Target>? = null

    // the engine's library did not load: no search, a line saying so
    private var failed = false

    private val index: SettingsIndexModel by viewModels()

    private val viewModel: MainViewModel by activityViewModels()

    // to note an input method not added; none noted until fcitx answers
    private var added: Set<String>? = null

    private var results: List<SettingsSearch.Found<SettingsIndex.Target>> = emptyList()

    // kept on the back stack: coming back shows the same results
    private var query = ""

    private var none: TextView? = null

    private var list: RecyclerView? = null

    private class ResultHolder(row: View, val title: TextView, val detail: TextView) : RecyclerView.ViewHolder(row)

    private val adapter = object : RecyclerView.Adapter<ResultHolder>() {
        override fun getItemCount() = results.size

        override fun onCreateViewHolder(parent: ViewGroup, viewType: Int): ResultHolder {
            val ctx = parent.context
            val title = ctx.textView {
                textSize = 16f
                setTextColor(ctx.styledColor(android.R.attr.textColorPrimary))
            }
            val detail = ctx.textView {
                textSize = 13f
                setTextColor(ctx.styledColor(android.R.attr.textColorSecondary))
            }
            val row = ctx.verticalLayout {
                setPaddingDp(20, 12, 20, 12)
                isClickable = true
                isFocusable = true
                background = ctx.obtainStyledAttributes(intArrayOf(android.R.attr.selectableItemBackground)).run {
                    getDrawable(0).also { recycle() }
                }
                add(title, lParams(matchParent))
                add(detail, lParams(matchParent))
                layoutParams = RecyclerView.LayoutParams(matchParent, wrapContent)
            }
            return ResultHolder(row, title, detail)
        }

        override fun onBindViewHolder(holder: ResultHolder, position: Int) {
            val found = results[position]
            val entry = found.entry
            holder.title.text = entry.title
            holder.detail.apply {
                // where and what it is, then what it says
                val where = (listOf(entry.path.joinToString(" › ")) + notes(found)).filter { it.isNotEmpty() }.joinToString(" · ")
                text = listOf(where, entry.summary).filter { it.isNotEmpty() }.joinToString("\n")
                isVisible = text.isNotEmpty()
            }
            holder.itemView.setOnClickListener { open(found.entry) }
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        query = savedInstanceState?.getString(QUERY).orEmpty()
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putString(QUERY, query)
    }

    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?, savedInstanceState: Bundle?): View {
        val ctx = requireContext()
        val (fieldLayout, field) = ctx.materialTextInput { hint = getString(R.string.search_settings_hint) }
        fieldLayout.endIconMode = TextInputLayout.END_ICON_CLEAR_TEXT
        field.apply {
            isSingleLine = true
            imeOptions = EditorInfo.IME_ACTION_SEARCH
            setText(query)
            doAfterTextChanged { show(it.toString()) }
        }
        val none = ctx.textView {
            setPaddingDp(20, 16, 20, 16)
            setText(R.string.search_settings_none)
            setTextColor(ctx.styledColor(android.R.attr.textColorSecondary))
            isVisible = false
        }.also { none = it }
        val list = RecyclerView(ctx).also { list = it }.apply {
            layoutManager = LinearLayoutManager(ctx)
            adapter = this@SettingsSearchFragment.adapter
            addItemDecoration(DividerItemDecoration(ctx, DividerItemDecoration.VERTICAL))
        }
        // the keyboard only the first time: back from a result, the list is wanted
        if (query.isEmpty()) field.post {
            field.requestFocus()
            ctx.getSystemService<InputMethodManager>()?.showSoftInput(field, 0)
        }
        show(query)
        return ctx.verticalLayout {
            backgroundColor = ctx.styledColor(android.R.attr.colorBackground)
            add(fieldLayout, lParams(matchParent) { setMargins(dp(16), dp(8), dp(16), 0) })
            add(none, lParams(matchParent))
            add(list, lParams(matchParent, 0) { weight = 1f })
        }
    }

    // the adapter and fields outlive the view on the back stack: drop the old views or they leak it
    override fun onDestroyView() {
        list?.adapter = null
        list = null
        none = null
        super.onDestroyView()
    }

    override fun onViewCreated(view: View, savedInstanceState: Bundle?) {
        super.onViewCreated(view, savedInstanceState)
        // built on Dispatchers.Default while the page slides in, kept over a rotation (SettingsIndexModel), which turns a
        // failed build into null
        if (search == null && !failed) viewLifecycleOwner.lifecycleScope.launch {
            val made = index.index(requireContext()).await()
            if (made == null) failed = true else search = made
            show(query)
        }
    }

    // an input method may have been added or removed on a result's page
    override fun onResume() {
        super.onResume()
        viewLifecycleOwner.lifecycleScope.launch {
            val now = viewModel.fcitx.runOnReady { enabledIme().map { it.uniqueName }.toSet() }
            if (now == added) return@launch
            added = now
            @Suppress("NotifyDataSetChanged") // a word added under some rows, any of them
            adapter.notifyDataSetChanged()
        }
    }

    private fun notes(found: SettingsSearch.Found<SettingsIndex.Target>) = notes(requireContext(), found, added)

    private fun show(query: String) {
        this.query = query
        if (failed) {
            none?.apply { setText(R.string.search_settings_engine_failed); isVisible = true }
            return
        }
        val search = search ?: return
        val start = SystemClock.elapsedRealtime()
        results = search.find(query)
        Timber.d("settings search %d ms, %d found", SystemClock.elapsedRealtime() - start, results.size)
        @Suppress("NotifyDataSetChanged") // a new list each key, nothing to diff against
        adapter.notifyDataSetChanged()
        none?.isVisible = results.isEmpty() && query.isNotBlank()
    }

    private fun open(entry: SettingsSearch.Entry<SettingsIndex.Target>) {
        val target = entry.target
        view?.let { requireContext().getSystemService<InputMethodManager>()?.hideSoftInputFromWindow(it.windowToken, 0) }
        val nav = findNavController()
        // the home page's own row: back to it, not one more of it
        if (target.route == SettingsRoute.Index) nav.popBackStack(SettingsRoute.Index, false) else navigateWithAnim(target.route)
        // before its fragment is made: its page reads the id there
        nav.currentBackStackEntry?.let { SearchHighlight.point(it, target.highlight, target.highlightVia) }
        if (entry.kind == SettingsSearch.Kind.COMMAND) {
            // a command is set on a key's swipe, which no row points at: said how instead
            val name = if (entry.id == SettingsIndex.STROKES) getString(R.string.search_strokes_one) else entry.title
            // stays until dismissed, but on android.R.id.content it would outlive the page: gone at the first page change too
            val shownOn = nav.currentBackStackEntry
            val bar = Snackbar.make(requireActivity().findViewById(android.R.id.content), getString(R.string.search_command_hint, name), Snackbar.LENGTH_INDEFINITE)
            val leave = object : NavController.OnDestinationChangedListener {
                override fun onDestinationChanged(controller: NavController, destination: NavDestination, arguments: Bundle?) {
                    // called at once when added, on its own page
                    if (controller.currentBackStackEntry === shownOn) return
                    controller.removeOnDestinationChangedListener(this)
                    bar.dismiss()
                }
            }
            bar.setAction(R.string.search_got_it) {}
                .addCallback(object : Snackbar.Callback() {
                    override fun onDismissed(transientBottomBar: Snackbar?, event: Int) = nav.removeOnDestinationChangedListener(leave)
                })
                .show()
            nav.addOnDestinationChangedListener(leave)
        }
    }

    companion object {
        private const val QUERY = "query"

        /** A choice, a command, an input method not in [added] (unsaid while unknown), the other name it was found by. */
        fun notes(context: Context, found: SettingsSearch.Found<SettingsIndex.Target>, added: Set<String>?): List<String> {
            val entry = found.entry
            val im = entry.target.im ?: (entry.target.route as? SettingsRoute.InputMethodConfig)?.uniqueName
            return listOfNotNull(
                when (entry.kind) {
                    SettingsSearch.Kind.VALUE -> context.getString(R.string.search_is_choice)
                    SettingsSearch.Kind.COMMAND -> context.getString(R.string.search_is_command)
                    else -> null
                },
                // a page action with no row to flash (↶, ⋮'s): where it is
                entry.target.where.takeIf { it != 0 }?.let(context::getString),
                context.getString(R.string.search_not_added).takeIf { im != null && added?.contains(im) == false },
                found.alias?.let { context.getString(R.string.search_also_called, it) },
            )
        }
    }
}
