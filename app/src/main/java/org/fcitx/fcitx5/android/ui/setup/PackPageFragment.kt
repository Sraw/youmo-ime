/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.setup

import android.content.res.ColorStateList
import android.os.Bundle
import android.view.Gravity
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import androidx.activity.result.ActivityResultLauncher
import androidx.activity.result.contract.ActivityResultContracts
import androidx.appcompat.app.AlertDialog
import androidx.core.view.isVisible
import androidx.fragment.app.Fragment
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.repeatOnLifecycle
import com.google.android.material.button.MaterialButton
import kotlinx.coroutines.launch
import org.fcitx.fcitx5.android.BuildConfig
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.pack.PackDownloads
import org.fcitx.fcitx5.android.data.pack.PackImports
import org.fcitx.fcitx5.android.data.pack.PackStore
import org.fcitx.fcitx5.android.databinding.GuideHeadingBinding
import org.fcitx.fcitx5.android.engine.rs.RustGuide
import org.fcitx.fcitx5.android.pack.PackKind
import org.fcitx.fcitx5.android.pack.PackStatus
import org.fcitx.fcitx5.android.utils.openUrl
import org.fcitx.fcitx5.android.utils.styledColor
import org.fcitx.fcitx5.android.utils.toast
import splitties.dimensions.dp

/** The guide's 导入文字包: the resource packs page's import, its progress and results said on the page. */
class PackPageFragment : Fragment() {

    private lateinit var picker: ActivityResultLauncher<Array<String>>

    private lateinit var status: TextView
    private lateinit var progress: TextView
    private lateinit var results: TextView
    private lateinit var note: TextView

    private var replaceDialog: AlertDialog? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        picker = registerForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { uris ->
            if (uris.isEmpty()) return@registerForActivityResult
            PackImports.busy()?.let { return@registerForActivityResult requireContext().toast(it) }
            PackImports.start(requireContext(), uris)
        }
    }

    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?, savedInstanceState: Bundle?): View {
        val ctx = requireContext()
        val title = GuideHeadingBinding.inflate(inflater).apply { titleText.setText(R.string.guide_pack_title) }.root
        val body = ctx.guideText().apply { text = getString(R.string.guide_pack_body, getString(R.string.pack_text_use)) }
        val primary = styledColor(androidx.appcompat.R.attr.colorPrimary)
        status = ctx.guideText(size = 18f).apply {
            setTextColor(primary)
            compoundDrawablePadding = ctx.dp(8)
            compoundDrawableTintList = ColorStateList.valueOf(primary)
        }
        val pick = MaterialButton(ctx).apply {
            setText(R.string.guide_pack_pick)
            minHeight = ctx.dp(48)
            setOnClickListener {
                PackImports.busy()?.let(ctx::toast) ?: picker.launch(arrayOf("*/*"))
            }
        }
        val downloads = if (BuildConfig.PLAY) emptyList() else PackDownloads.entries.map { from ->
            MaterialButton(ctx, null, com.google.android.material.R.attr.materialButtonOutlinedStyle).apply {
                setText(from.label)
                minHeight = ctx.dp(48)
                setOnClickListener { ctx.openUrl(from.url) }
            }
        }
        progress = ctx.guideText()
        results = ctx.guideText()
        note = ctx.guideText(R.string.guide_pack_skip_note, 14f)
        val column = LinearLayout(ctx).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER_HORIZONTAL
            setPadding(ctx.dp(24), ctx.dp(24), ctx.dp(24), ctx.dp(24))
            (listOf(title, body, status) + downloads + listOf(pick, progress, results, note)).forEach { addView(it) }
        }
        return ScrollView(ctx).apply { addView(column) }
    }

    // on screen: the results it says are seen, unlike those of a page the pager made ahead
    override fun onResume() {
        super.onResume()
        show()
    }

    override fun onViewCreated(view: View, savedInstanceState: Bundle?) {
        viewLifecycleOwner.lifecycleScope.launch {
            viewLifecycleOwner.repeatOnLifecycle(Lifecycle.State.STARTED) {
                launch { PackStore.state.collect { show() } }
                launch { PackImports.running.collect { show() } }
                launch { PackImports.results.collect { show() } }
                launch { PackImports.replaceQuestion.collect { it?.let(::askReplace) } }
            }
        }
    }

    private fun show() {
        val ctx = context ?: return
        val now = PackStore.status(PackKind.TEXT)
        status.text = when (now) {
            PackStatus.Missing -> null
            is PackStatus.Ready -> ctx.getString(R.string.guide_pack_ready, now.manifest.version)
            else -> PackImports.describe(ctx, now)
        }
        status.setCompoundDrawablesRelativeWithIntrinsicBounds(if (now is PackStatus.Ready) R.drawable.ic_baseline_check_circle_24 else 0, 0, 0, 0)
        status.isVisible = !status.text.isNullOrEmpty()
        note.isVisible = RustGuide.warns(now)
        val running = PackImports.running.value
        progress.text = running?.takeIf { it.file.isNotEmpty() }?.let { ctx.getString(R.string.pack_importing, it.file, it.percent) }
        progress.isVisible = !progress.text.isNullOrEmpty()
        results.text = PackImports.results.value?.filterNot { RustGuide.restates(it.result, now) }
            ?.joinToString("\n\n") { PackImports.describe(ctx, it) }
        results.isVisible = !results.text.isNullOrEmpty()
        val guide = activity as? SetupActivity
        if (isResumed && PackImports.results.value != null) guide?.packResultsSaid()
        guide?.updateBar()
    }

    // as the resource packs page asks; unanswered and gone with the view, asked again by the page made anew
    private fun askReplace(question: PackImports.ReplaceQuestion) {
        val ctx = context ?: return
        if (replaceDialog?.isShowing == true) return
        replaceDialog = AlertDialog.Builder(ctx)
            .setTitle(PackImports.name(ctx, question.manifest))
            .setMessage(question.file + "\n\n" + PackImports.ask(ctx, question))
            .setPositiveButton(R.string.pack_replace) { _, _ -> PackImports.answer(question, true) }
            .setNegativeButton(R.string.pack_keep_newer) { _, _ -> PackImports.answer(question, false) }
            .setOnCancelListener { PackImports.answer(question, false) }
            .show()
    }

    override fun onDestroyView() {
        replaceDialog?.run {
            setOnCancelListener(null)
            dismiss()
        }
        replaceDialog = null
        super.onDestroyView()
    }
}
