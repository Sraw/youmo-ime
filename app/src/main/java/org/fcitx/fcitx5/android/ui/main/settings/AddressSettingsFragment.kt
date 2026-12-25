/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings

import android.content.Context
import android.os.Bundle
import android.view.Menu
import android.view.MenuInflater
import android.view.MenuItem
import android.view.View
import android.view.ViewGroup
import androidx.appcompat.app.AlertDialog
import androidx.core.os.bundleOf
import androidx.core.view.MenuProvider
import androidx.core.widget.addTextChangedListener
import androidx.fragment.app.Fragment
import androidx.fragment.app.activityViewModels
import androidx.lifecycle.Lifecycle
import androidx.preference.Preference
import androidx.preference.PreferenceCategory
import androidx.preference.SwitchPreferenceCompat
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.rs.RustAddressLists
import org.fcitx.fcitx5.android.input.address.AddressLists
import org.fcitx.fcitx5.android.input.address.AddressStore
import org.fcitx.fcitx5.android.ui.common.BaseDynamicListUi
import org.fcitx.fcitx5.android.ui.common.HoldsTyped
import org.fcitx.fcitx5.android.ui.common.OnItemChangedListener
import org.fcitx.fcitx5.android.ui.common.PaddingPreferenceFragment
import org.fcitx.fcitx5.android.ui.common.PageDialogs
import org.fcitx.fcitx5.android.ui.main.MainViewModel
import org.fcitx.fcitx5.android.ui.main.settings.search.PageEntry
import org.fcitx.fcitx5.android.ui.main.settings.search.SearchHighlight
import org.fcitx.fcitx5.android.ui.main.settings.search.SearchablePage
import org.fcitx.fcitx5.android.utils.lazyRoute
import org.fcitx.fcitx5.android.utils.navigateWithAnim
import org.fcitx.fcitx5.android.utils.onPositiveButtonClick
import org.fcitx.fcitx5.android.utils.str
import splitties.views.dsl.core.add
import splitties.views.dsl.core.editText
import splitties.views.dsl.core.lParams
import splitties.views.dsl.core.matchParent
import splitties.views.dsl.core.verticalLayout
import splitties.views.dsl.core.wrapContent
import splitties.views.setPaddingDp

/** What the endings counted stays: it only orders them. */
class AddressSettingsFragment : PaddingPreferenceFragment() {

    private val dialogs = PageDialogs(this)

    private fun AlertDialog.Builder.owned() = dialogs.own(show())

    private val remember = AppPrefs.getInstance().keyboard.rememberAddresses

    private lateinit var email: Preference
    private lateinit var url: Preference
    private lateinit var remembered: PreferenceCategory

    override fun onCreatePreferences(savedInstanceState: Bundle?, rootKey: String?) {
        val ctx = requireContext()
        val screen = preferenceManager.createPreferenceScreen(ctx)
        preferenceScreen = screen
        screen.addPreference(Preference(ctx).apply {
            setSummary(R.string.address_suffixes_summary)
            isIconSpaceReserved = false
            isSelectable = false
        })
        email = row(R.string.email_suffixes, EMAIL_KEY) { navigateWithAnim(SettingsRoute.AddressSuffixes(AddressSuffixesFragment.EMAIL)) }
        url = row(R.string.url_suffixes, URL_KEY) { navigateWithAnim(SettingsRoute.AddressSuffixes(AddressSuffixesFragment.URL)) }
        // not kept by this screen: the app's preference is
        screen.addPreference(SwitchPreferenceCompat(ctx).apply {
            key = REMEMBER_KEY
            isPersistent = false
            isIconSpaceReserved = false
            isChecked = remember.getValue()
            setTitle(R.string.remember_addresses)
            setSummary(R.string.remember_addresses_summary)
            setOnPreferenceChangeListener { _, value ->
                remember.setValue(value as Boolean)
                true
            }
        })
        remembered = PreferenceCategory(ctx).apply {
            key = REMEMBERED_KEY
            setTitle(R.string.remembered_addresses)
            isIconSpaceReserved = false
            screen.addPreference(this)
        }
    }

    private fun row(title: Int, key: String, open: () -> Unit) = Preference(requireContext()).apply {
        this.key = key
        setTitle(title)
        isIconSpaceReserved = false
        setOnPreferenceClickListener {
            open()
            true
        }
        preferenceScreen.addPreference(this)
    }

    override fun onResume() {
        super.onResume()
        val lists = AddressStore.lists()
        email.summary = lists.email.joinToString("  ") { AddressLists.EMAIL_MARK + it }
        url.summary = lists.url.joinToString("  ")
        listRemembered()
    }

    override fun onDestroyView() {
        dialogs.dismiss()
        super.onDestroyView()
    }

    private fun listRemembered() {
        val ctx = requireContext()
        remembered.removeAll()
        val addresses = AddressStore.book().addresses
        if (addresses.isEmpty()) {
            remembered.addPreference(Preference(ctx).apply {
                setTitle(R.string.remembered_addresses_none)
                isIconSpaceReserved = false
                isSelectable = false
            })
            return
        }
        for (a in addresses) {
            remembered.addPreference(Preference(ctx).apply {
                title = a.address
                isIconSpaceReserved = false
                setOnPreferenceClickListener {
                    AlertDialog.Builder(ctx)
                        .setTitle(a.address)
                        .setPositiveButton(R.string.delete) { _, _ ->
                            AddressStore.forget { it.forget(a.address) }
                            listRemembered()
                        }
                        .setNegativeButton(android.R.string.cancel, null)
                        .owned()
                    true
                }
            })
        }
        remembered.addPreference(Preference(ctx).apply {
            setTitle(R.string.forget_all_addresses)
            isIconSpaceReserved = false
            setOnPreferenceClickListener {
                AlertDialog.Builder(ctx)
                    .setTitle(R.string.forget_all_addresses)
                    .setMessage(getString(R.string.forget_all_addresses_message, addresses.size))
                    .setPositiveButton(R.string.delete) { _, _ ->
                        AddressStore.forget { it.forgetAddresses() }
                        listRemembered()
                    }
                    .setNegativeButton(android.R.string.cancel, null)
                    .owned()
                true
            }
        })
    }

    companion object : SearchablePage {
        // the rows settings search points at: not stored
        const val EMAIL_KEY = "address_email_suffixes_row"
        const val URL_KEY = "address_url_suffixes_row"
        const val REMEMBER_KEY = "address_remember_row"
        const val REMEMBERED_KEY = "address_remembered_row"

        override fun searchEntries(context: Context) = listOf(
            Triple(R.string.email_suffixes, EMAIL_KEY, 0),
            Triple(R.string.url_suffixes, URL_KEY, 0),
            Triple(R.string.remember_addresses, REMEMBER_KEY, R.string.remember_addresses_summary),
            // 全部清空 exists only while an address is remembered: found by the group's result
            Triple(R.string.remembered_addresses, REMEMBERED_KEY, R.string.forget_all_addresses),
        ).map { (title, key, summary) ->
            PageEntry(context.getString(title), SearchHighlight.PREF + key, summary = if (summary == 0) "" else context.getString(summary))
        }
    }
}

/** Saved as each change is made. */
class AddressSuffixesFragment : Fragment(), OnItemChangedListener<String>, HoldsTyped {

    private val dialogs = PageDialogs(this)

    private fun AlertDialog.Builder.owned() = dialogs.own(show())

    override val typed get() = dialogs.typed

    // the one the dialog edits; null while one is added
    private var editing: String? = null

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putBundle(ASKED, dialogs.kept()?.let { bundleOf(OF to editing, TYPED to it) })
    }

    private val viewModel: MainViewModel by activityViewModels()

    private val args by lazyRoute<SettingsRoute.AddressSuffixes>()

    private val isEmail get() = args.kind == EMAIL

    // internal: tests drag as the touch helper would
    internal lateinit var ui: BaseDynamicListUi<String>

    override fun onCreateView(inflater: android.view.LayoutInflater, container: ViewGroup?, savedInstanceState: Bundle?): View {
        val ctx = requireContext()
        val lists = AddressStore.lists()
        val read: (String) -> String? = if (isEmail) RustAddressLists::emailEntry else RustAddressLists::urlEntry
        ui = object : BaseDynamicListUi<String>(
            ctx,
            Mode.FreeAdd(hint = getString(if (isEmail) R.string.email_suffix_hint else R.string.url_suffix_hint), converter = { read(it)!! }),
            initialEntries = if (isEmail) lists.email else lists.url,
            enableOrder = true,
        ) {
            init {
                addTouchCallback()
            }

            override fun showEntry(x: String) = if (isEmail) AddressLists.EMAIL_MARK + x else x

            override fun showEditDialog(title: String, entry: String?, block: (String) -> Unit) = editSuffix(title, entry, read, block)
        }
        ui.addOnItemChangedListener(this)
        requireActivity().addMenuProvider(object : MenuProvider {
            override fun onCreateMenu(menu: Menu, menuInflater: MenuInflater) {
                menu.add(R.string.reset).setOnMenuItemClickListener {
                    confirmReset()
                    true
                }
            }

            override fun onMenuItemSelected(menuItem: MenuItem) = false
        }, viewLifecycleOwner, Lifecycle.State.STARTED)
        return ui.root
    }

    override fun onViewCreated(view: View, savedInstanceState: Bundle?) {
        super.onViewCreated(view, savedInstanceState)
        savedInstanceState?.getBundle(ASKED)?.let(::askAgain)
    }

    override fun onStart() {
        super.onStart()
        viewModel.setToolbarTitle(getString(if (isEmail) R.string.email_suffixes else R.string.url_suffixes))
    }

    override fun onDestroyView() {
        dialogs.dismiss()
        ui.removeItemChangedListener()
        super.onDestroyView()
    }

    private fun editSuffix(title: String, entry: String?, read: (String) -> String?, block: (String) -> Unit) {
        val ctx = requireContext()
        editing = entry
        val field = ctx.editText {
            hint = getString(if (isEmail) R.string.email_suffix_hint else R.string.url_suffix_hint)
            if (entry != null) setText(ui.showEntry(entry))
            addTextChangedListener { error = null }
        }
        val layout = ctx.verticalLayout {
            setPaddingDp(20, 0, 20, 0)
            add(field, lParams(matchParent, wrapContent))
        }
        AlertDialog.Builder(ctx)
            .setTitle(title)
            .setView(layout)
            .setPositiveButton(android.R.string.ok, null)
            .setNegativeButton(android.R.string.cancel, null)
            .owned()
            .onPositiveButtonClick {
                // each once, but the one edited may stay as it is
                val suffix = read(field.str)?.takeIf { it == entry || it !in ui.entries }
                if (suffix == null) field.error = getString(R.string.invalid_value) else block(suffix)
                suffix != null
            }
        field.requestFocus()
    }

    private fun askAgain(kept: Bundle) {
        val entry = kept.getString(OF)?.let { of -> ui.entries.firstOrNull { it == of } }
        if (entry == null) {
            ui.showEditDialog(getString(R.string.add)) { ui.addItem(item = it) }
        } else {
            ui.showEditDialog(getString(R.string.edit), entry) { if (it != entry) ui.updateItem(ui.indexItem(entry), it) }
        }
        dialogs.type(kept.getStringArrayList(TYPED).orEmpty())
    }

    private fun confirmReset() {
        AlertDialog.Builder(requireContext())
            .setTitle(R.string.reset)
            .setMessage(R.string.address_suffixes_reset_message)
            .setPositiveButton(android.R.string.ok) { _, _ ->
                // each step saved as it is made; no undo of half of it
                ui.enableUndo = false
                ui.removeItems(0, ui.entries.size)
                ui.addItems(if (isEmail) AddressLists.DEFAULT_EMAIL else AddressLists.DEFAULT_URL)
                ui.enableUndo = true
            }
            .setNegativeButton(android.R.string.cancel, null)
            .owned()
    }

    private fun save() = if (isEmail) AddressStore.setEmail(ui.entries) else AddressStore.setUrl(ui.entries)

    override fun onItemAdded(idx: Int, item: String) = save()
    override fun onItemRemoved(idx: Int, item: String) = save()
    override fun onItemUpdated(idx: Int, old: String, new: String) = save()
    override fun onItemSwapped(fromIdx: Int, toIdx: Int, item: String) = save()
    override fun onItemRemovedBatch(indexed: List<Pair<Int, String>>) = save()
    override fun onItemAddedBatch(indexed: List<Pair<Int, String>>) = save()

    companion object {
        const val EMAIL = "email"
        const val URL = "url"
        private const val ASKED = "asked"
        private const val OF = "of"
        private const val TYPED = "typed"
    }
}
