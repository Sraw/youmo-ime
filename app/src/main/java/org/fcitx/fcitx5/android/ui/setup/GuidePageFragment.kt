/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.setup

import android.os.Bundle
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import android.widget.LinearLayout
import androidx.fragment.app.Fragment
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.databinding.FragmentGuidePageBinding
import org.fcitx.fcitx5.android.input.keyboard.KeyboardArea
import org.fcitx.fcitx5.android.ui.guide.IntroPages

/** The welcome page, or a feature page: its picture at most [IMAGE_SHARE] of the window, its words scrolled where they do not fit. */
class GuidePageFragment : Fragment() {

    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?, savedInstanceState: Bundle?): View {
        val binding = FragmentGuidePageBinding.inflate(inflater, container, false)
        val ctx = requireContext()
        val page = requireArguments().getString(PAGE)?.let(IntroPages::page)
        if (page == null) {
            binding.pageImage.setImageResource(R.mipmap.app_icon)
            binding.pageImage.importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
            binding.pageTitle.text = getString(R.string.guide_welcome_title, getString(R.string.app_name))
            binding.pageBody.setText(R.string.guide_welcome_body)
            binding.pageImage.layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT)
            return binding.root
        }
        binding.pageImage.setImageResource(page.drawable)
        binding.pageImage.contentDescription = getString(page.alt)
        binding.pageTitle.setText(page.title)
        binding.pageBody.setText(page.body)
        val config = ctx.resources.configuration
        val density = ctx.resources.displayMetrics.density
        // the app's one rule: 600 dp wide or turned is landscape
        if (KeyboardArea.landscape(ctx)) {
            binding.pageRoot.orientation = LinearLayout.HORIZONTAL
            binding.pageImage.layoutParams = LinearLayout.LayoutParams((config.screenWidthDp * density * IMAGE_SHARE).toInt(), ViewGroup.LayoutParams.MATCH_PARENT)
            binding.pageScroll.layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.MATCH_PARENT, 1f)
        } else {
            binding.pageImage.layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, (config.screenHeightDp * density * IMAGE_SHARE).toInt())
        }
        return binding.root
    }

    companion object {
        private const val PAGE = "page"
        const val IMAGE_SHARE = 0.45f

        fun welcome() = GuidePageFragment().apply { arguments = Bundle() }

        fun feature(id: String) = GuidePageFragment().apply { arguments = Bundle().apply { putString(PAGE, id) } }
    }
}
