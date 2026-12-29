/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2023 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.setup

import android.os.Bundle
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import androidx.activity.result.ActivityResultLauncher
import androidx.activity.result.contract.ActivityResultContracts
import androidx.fragment.app.Fragment
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.daemon.HostConnection
import org.fcitx.fcitx5.android.daemon.HostDaemon
import org.fcitx.fcitx5.android.databinding.FragmentSetupBinding
import org.fcitx.fcitx5.android.ui.common.PageDialogs
import org.fcitx.fcitx5.android.ui.main.settings.LearningRestore
import org.fcitx.fcitx5.android.utils.InputMethodUtil
import org.fcitx.fcitx5.android.utils.serializable

class SetupFragment : Fragment() {

    private lateinit var binding: FragmentSetupBinding

    private val page: SetupPage by lazy { requireArguments().serializable(PAGE)!! }

    // a restore picked here, before the setup is done; fcitx run for it alone, until the page goes
    private var fcitx: HostConnection? = null

    // a name of this page's own: the page made anew connects before the old one goes and disconnects
    private val clientName = HostDaemon.clientName(this)
    private val dialogs = PageDialogs(this)
    private val restore = LearningRestore(this, dialogs, { fcitx ?: HostDaemon.connect(clientName).also { fcitx = it } })
    private lateinit var pickBackup: ActivityResultLauncher<Array<String>>

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        pickBackup = registerForActivityResult(ActivityResultContracts.OpenDocument()) { it?.let(restore::from) }
    }

    override fun onDestroyView() {
        dialogs.dismiss()
        super.onDestroyView()
    }

    override fun onDestroy() {
        if (fcitx != null) HostDaemon.disconnect(clientName)
        fcitx = null
        super.onDestroy()
    }

    // the pager makes the next page ahead: turned to after enabling in the system's settings, it reads again
    override fun onResume() {
        super.onResume()
        sync()
    }

    override fun onCreateView(
        inflater: LayoutInflater,
        container: ViewGroup?,
        savedInstanceState: Bundle?
    ): View {
        binding = FragmentSetupBinding.inflate(inflater)
        sync()
        return binding.root
    }

    // also on window focus: the system's picker closes with no resume
    fun sync() {
        val done = page.isDone()
        val ctx = requireContext()
        // nothing to select before it is enabled: said on the button rather than a picker without it
        val blocked = page == SetupPage.Select && !SetupPage.Enable.isDone()
        with(binding) {
            heading.titleText.text = page.getTitle(ctx)
            hintText.text = page.getHintText(ctx)
            actionButton.visibility = if (done) View.GONE else View.VISIBLE
            actionButton.isEnabled = !blocked
            actionButton.text = if (blocked) ctx.getString(R.string.guide_enable_first, ctx.getString(R.string.app_name)) else page.getButtonText(ctx)
            actionButton.setOnClickListener { page.getButtonAction(ctx) }
            doneText.setText(if (page == SetupPage.Enable) R.string.guide_enabled else R.string.guide_selected)
            doneText.visibility = if (done) View.VISIBLE else View.GONE
            restoreText.visibility = if (page == SetupPage.Enable) View.VISIBLE else View.GONE
            restoreText.setOnClickListener { pickBackup.launch(arrayOf("*/*")) }
            imeSettingsText.visibility = if (page == SetupPage.Select) View.VISIBLE else View.GONE
            imeSettingsText.setOnClickListener { InputMethodUtil.startSettingsActivity(ctx) }
        }
    }

    companion object {
        const val PAGE = "page"

        fun of(page: SetupPage) = SetupFragment().apply { arguments = Bundle().apply { putSerializable(PAGE, page) } }
    }

}