/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.setup

import android.content.Context
import android.content.Intent
import android.os.Bundle
import android.view.View
import androidx.activity.addCallback
import androidx.activity.enableEdgeToEdge
import androidx.activity.viewModels
import androidx.annotation.VisibleForTesting
import androidx.appcompat.app.AppCompatActivity
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.isVisible
import androidx.fragment.app.Fragment
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.repeatOnLifecycle
import androidx.viewpager2.adapter.FragmentStateAdapter
import androidx.viewpager2.widget.ViewPager2
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.pack.PackImports
import org.fcitx.fcitx5.android.data.pack.PackStore
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.databinding.ActivitySetupBinding
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.rs.RustGuide
import org.fcitx.fcitx5.android.guide.GuidePage
import org.fcitx.fcitx5.android.guide.GuidePolicy
import org.fcitx.fcitx5.android.guide.GuidePolicy.ENABLE
import org.fcitx.fcitx5.android.guide.GuidePolicy.FEATURE
import org.fcitx.fcitx5.android.guide.GuidePolicy.IMS
import org.fcitx.fcitx5.android.guide.GuidePolicy.PACK
import org.fcitx.fcitx5.android.guide.GuidePolicy.SELECT
import org.fcitx.fcitx5.android.guide.GuidePolicy.WELCOME
import org.fcitx.fcitx5.android.guide.Uses
import org.fcitx.fcitx5.android.pack.PackKind
import org.fcitx.fcitx5.android.pack.PackStatus
import org.fcitx.fcitx5.android.ui.guide.IntroPages
import org.fcitx.fcitx5.android.ui.main.MainActivity
import org.fcitx.fcitx5.android.utils.InputMethodUtil
import timber.log.Timber

/**
 * The full guide, a version's intros (after the two system steps where they are not done), those two alone, or a version's
 * intros opened from 关于. Its pages by [GuidePolicy]'s ids; what opens it, and where, MainActivity decides.
 */
class SetupActivity : AppCompatActivity() {

    enum class Mode { GUIDE, INTRO, SYSTEM, VIEW }

    private lateinit var binding: ActivitySetupBinding
    private val model: GuideModel by viewModels()

    private val mode: Mode get() = intent.getStringExtra(EXTRA_MODE)?.let { m -> Mode.entries.firstOrNull { it.name == m } } ?: Mode.SYSTEM

    /** The pages shown, by id; the guide's feature pages follow what the input method page has ticked. */
    @VisibleForTesting
    internal var pages: List<String> = emptyList()
        private set

    private val adapter = Adapter()

    // a feature page to resume on, which the input methods not yet read may not show: landed on once they are
    private var landing: String? = null

    // left by 跳过: what is ticked is not written
    private var imsSkipped = false

    private var shown: String? = null

    private val internal get() = AppPrefs.getInstance().internal

    // read once: the pages are worked out again at each read and tick, on the main thread
    private val chosen by lazy { AppPrefs.getInstance().keyboard.imKeyboards() }

    // the guide's pack page said the import's results: the resource packs page need not again
    private var packResultsSaid = false

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        binding = ActivitySetupBinding.inflate(layoutInflater)
        ViewCompat.setOnApplyWindowInsetsListener(binding.root) { _, windowInsets ->
            val sysBars = windowInsets.getInsets(WindowInsetsCompat.Type.systemBars())
            binding.root.setPadding(sysBars.left, sysBars.top, sysBars.right, sysBars.bottom)
            windowInsets
        }
        setContentView(binding.root)
        packResultsSaid = savedInstanceState?.getBoolean(KEY_PACK_SAID) ?: false
        if (mode == Mode.GUIDE) model.read()
        pages = try {
            initialPages()
        } catch (e: LinkageError) {
            // back from a process's death the system makes this page first, not MainActivity, whose guard skips the guide
            Timber.w(e, "guide: left, the engine did not load")
            null
        } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
            // a panic is uniffi's InternalException, a kotlin.Exception
            Timber.w(e, "guide: left, the engine failed")
            null
        } ?: run {
            finish()
            return
        }
        // back is 上一步; on the first page it leaves, and nothing comes back in this process
        onBackPressedDispatcher.addCallback(this) {
            if (current > 0) back() else leave()
        }
        binding.prevButton.setOnClickListener { back() }
        binding.skipButton.setOnClickListener { skip() }
        binding.nextButton.setOnClickListener { next() }
        binding.neverCheck.isChecked = internal.introNever.getValue()
        binding.neverCheck.setOnCheckedChangeListener { _, checked -> internal.introNever.setValue(checked) }
        binding.viewpager.apply {
            adapter = this@SetupActivity.adapter
            registerOnPageChangeCallback(object : ViewPager2.OnPageChangeCallback() {
                override fun onPageSelected(position: Int) = selected(position)

                // a page the user went to is kept when the input methods are read
                override fun onPageScrollStateChanged(state: Int) {
                    if (state == ViewPager2.SCROLL_STATE_DRAGGING) landing = null
                }
            })
        }
        // recreated or back from a process's death: the pager has its page
        if (savedInstanceState == null) start()
        selected(current)
        if (mode == Mode.GUIDE) {
            lifecycleScope.launch {
                repeatOnLifecycle(Lifecycle.State.STARTED) {
                    launch { combine(model.read, model.picks) { _, _ -> guidePages() }.collect(::showPages) }
                    combine(model.read, model.writing) { _, _ -> }.collect { updateBar() }
                }
            }
        }
        updateBar()
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        if (mode == Mode.GUIDE) model.read()
        showPages(initialPages())
        start()
    }

    private fun start() {
        val at = intent.getStringExtra(EXTRA_START)
        landing = at.takeIf { mode == Mode.GUIDE && it?.startsWith(FEATURE) == true && model.read.value is GuideModel.Read.Reading }
        binding.viewpager.setCurrentItem(startAt(), false)
    }

    private val current get() = binding.viewpager.currentItem

    private fun initialPages(): List<String> = when (mode) {
        Mode.GUIDE -> guidePages()
        Mode.INTRO -> (if (intent.getBooleanExtra(EXTRA_SYSTEM, false)) SYSTEM_PAGES else emptyList()) + extraPages()
        Mode.SYSTEM -> SYSTEM_PAGES
        Mode.VIEW -> IntroPages.whole(intent.getStringExtra(EXTRA_VERSION)).map { FEATURE + it }
    }

    private fun extraPages(): List<String> = intent.getStringArrayExtra(EXTRA_PAGES).orEmpty().map { FEATURE + it }

    private fun versionOf(id: String): String? {
        if (mode != Mode.INTRO) return null
        val at = extraPages().indexOf(id).takeIf { it >= 0 } ?: return null
        return intent.getStringArrayExtra(EXTRA_VERSIONS)?.getOrNull(at)?.takeIf { it.isNotEmpty() }
    }

    private fun guidePages(): List<String> = GuidePolicy.SETUP + shownTo(IntroPages.guide(), uses()).map { FEATURE + it.id }

    /** As ticked on the input method page; before it is read, a new install's pinyin. */
    private fun uses(): Uses {
        val now = (model.read.value as? GuideModel.Read.Done)?.now ?: return Uses(listOf(InputMethodCatalog.PINYIN), chosen)
        return model.picks.value?.uses(now, chosen) ?: now.uses(chosen)
    }

    private fun showPages(shown: List<String>) {
        if (shown != pages) {
            val on = pages.getOrNull(current)
            pages = shown
            adapter.notifyDataSetChanged()
            on?.let { binding.viewpager.setCurrentItem(RustGuide.landOn(it, shown, IntroPages.guide()), false) }
            updateBar()
        }
        if (model.read.value is GuideModel.Read.Reading) return
        landing?.let {
            landing = null
            binding.viewpager.setCurrentItem(RustGuide.landOn(it, pages, IntroPages.guide()), false)
            selected(current)
        }
    }

    private fun startAt(): Int = when (mode) {
        Mode.GUIDE -> RustGuide.landOn(intent.getStringExtra(EXTRA_START) ?: WELCOME, pages, IntroPages.guide())
        // the system steps, alone or before an intro: one already enabled starts on 选为默认
        Mode.SYSTEM, Mode.INTRO -> if (pages.firstOrNull() == ENABLE && InputMethodUtil.isEnabled()) pages.indexOf(SELECT) else 0
        else -> 0
    }.coerceAtLeast(0)

    private fun selected(position: Int) {
        val id = pages.getOrNull(position) ?: return
        val left = shown
        shown = id
        if (left == IMS && position > pages.indexOf(IMS)) keepPicks()
        when (mode) {
            // not before landing: the step resumed on is kept
            Mode.GUIDE -> if (landing == null) internal.guideStep.setValue(id)
            // seen once one is on screen; leaving on the system steps before is not
            Mode.INTRO -> if (id.startsWith(FEATURE)) intent.getStringExtra(EXTRA_NEWEST)?.let(internal.introSeen::setValue)
            else -> {}
        }
        ViewCompat.setAccessibilityPaneTitle(binding.viewpager, getString(R.string.guide_page_of, position + 1, pages.size, titleOf(id)))
        updateBar()
    }

    /** The input method page swiped past, as with 下一步 (which has written them already); not written, back to it, which says why. */
    private fun keepPicks() {
        val skipped = imsSkipped
        imsSkipped = false
        if (skipped || mode != Mode.GUIDE) return
        lifecycleScope.launch {
            // the list still being read, or a write under way: back at once it would say nothing
            combine(model.read, model.writing) { read, writing -> !writing && read !is GuideModel.Read.Reading }.first { it }
            if (!model.write()) binding.viewpager.setCurrentItem(pages.indexOf(IMS), false)
        }
    }

    internal fun titleOf(id: String): String = when (id) {
        WELCOME -> getString(R.string.guide_welcome_title, getString(R.string.app_name))
        ENABLE -> SetupPage.Enable.getTitle(this)
        SELECT -> SetupPage.Select.getTitle(this)
        PACK -> getString(R.string.guide_pack_title)
        IMS -> getString(R.string.guide_ims_title)
        else -> IntroPages.page(id.removePrefix(FEATURE))?.let { getString(it.title) } ?: id
    }

    private fun skippable(id: String): Int? = when {
        id == WELCOME -> R.string.guide_skip_guide
        id.startsWith(FEATURE) -> R.string.guide_skip_intro.takeIf { mode != Mode.VIEW }
        id == ENABLE -> R.string.skip.takeIf { !InputMethodUtil.isEnabled() }
        id == SELECT -> R.string.skip.takeIf { !InputMethodUtil.isSelected() }
        id == PACK -> R.string.skip.takeIf { PackStore.status(PackKind.TEXT) !is PackStatus.Ready }
        id == IMS -> R.string.skip
        else -> null
    }

    internal fun updateBar() {
        val id = pages.getOrNull(current) ?: return
        val last = current == pages.lastIndex
        binding.prevButton.visibility = if (current == 0) View.INVISIBLE else View.VISIBLE
        // the list being written: nothing else meanwhile; 下一步 waits for it to be read too
        val writing = mode == Mode.GUIDE && model.writing.value
        binding.prevButton.isEnabled = !writing
        binding.skipButton.isEnabled = !writing
        val skip = skippable(id)
        binding.skipButton.visibility = if (skip == null) View.INVISIBLE else View.VISIBLE
        skip?.let(binding.skipButton::setText)
        binding.nextButton.setText(
            when {
                last -> R.string.done
                id == WELCOME -> R.string.guide_start
                else -> R.string.next
            },
        )
        binding.nextButton.isEnabled = !writing && !(id == IMS && model.read.value is GuideModel.Read.Reading)
        binding.neverCheck.isVisible = mode == Mode.INTRO && id.startsWith(FEATURE)
        val version = versionOf(id)
        binding.versionLabel.isVisible = version != null
        binding.versionLabel.text = version?.let { getString(R.string.intro_version_new, it) }
        binding.pageDots.text = pages.indices.joinToString(" ") { if (it == current) "●" else "○" }
        // a guide ended with the keyboard not yet usable says so on its last page
        val notReady = when {
            mode != Mode.GUIDE || !last -> null
            !InputMethodUtil.isEnabled() -> getString(R.string.guide_not_enabled)
            !InputMethodUtil.isSelected() -> getString(R.string.guide_not_selected)
            PackImports.running.value != null -> null
            !PackStore.unloaded && PackStore.status(PackKind.TEXT) is PackStatus.Missing -> getString(R.string.guide_no_text_pack)
            else -> PackImports.textNeeded(this)
        }
        binding.warningText.isVisible = notReady != null
        binding.warningText.text = notReady
    }

    private fun skip() {
        val id = pages.getOrNull(current) ?: return
        when {
            id == WELCOME || id.startsWith(FEATURE) -> end()
            // the two steps alone: skipped as before, asked again in the next process
            mode == Mode.SYSTEM -> leave()
            else -> {
                imsSkipped = id == IMS
                forward()
            }
        }
    }

    private fun next() {
        val id = pages.getOrNull(current) ?: return
        if (id != IMS) return forward()
        binding.nextButton.isEnabled = false
        lifecycleScope.launch {
            val written = model.write()
            updateBar()
            if (written && pages.getOrNull(current) == IMS) forward()
        }
    }

    private fun back() {
        landing = null
        binding.viewpager.currentItem = current - 1
    }

    private fun forward() {
        landing = null
        if (current < pages.lastIndex) binding.viewpager.currentItem = current + 1 else end()
    }

    /** 完成, 跳过引导, 跳过介绍: the guide's end sees the newest intro; the steps not done are asked again in the next process. */
    private fun end() {
        if (mode != Mode.VIEW && (!InputMethodUtil.isEnabled() || !InputMethodUtil.isSelected())) skipped = true
        if (mode == Mode.GUIDE) {
            internal.guidePending.setValue(false)
            internal.introSeen.setValue(IntroPages.newest)
            startActivity(Intent(this, MainActivity::class.java).putExtra(MainActivity.EXTRA_HOME, true))
        }
        finish()
    }

    private fun leave() {
        if (mode != Mode.VIEW) skipped = true
        finish()
    }

    /** The pack page on screen with an import's results. */
    internal fun packResultsSaid() {
        packResultsSaid = true
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putBoolean(KEY_PACK_SAID, packResultsSaid)
    }

    override fun onDestroy() {
        // left before the pack page: the results stay for the resource packs page
        if (isFinishing && packResultsSaid && PackImports.results.value != null) PackImports.seen()
        super.onDestroy()
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (!hasFocus) return
        supportFragmentManager.fragments.forEach {
            if (it.isVisible) (it as? SetupFragment)?.sync()
        }
        updateBar()
    }

    private inner class Adapter : FragmentStateAdapter(this) {
        override fun getItemCount(): Int = pages.size

        // by id: the guide's feature pages change with the input methods ticked
        override fun getItemId(position: Int): Long = itemIdOf(pages[position])

        override fun containsItem(itemId: Long): Boolean = pages.any { itemIdOf(it) == itemId }

        override fun createFragment(position: Int): Fragment = when (val id = pages[position]) {
            WELCOME -> GuidePageFragment.welcome()
            ENABLE -> SetupFragment.of(SetupPage.Enable)
            SELECT -> SetupFragment.of(SetupPage.Select)
            PACK -> PackPageFragment()
            IMS -> ImPicksFragment()
            else -> GuidePageFragment.feature(id.removePrefix(FEATURE))
        }
    }

    // only GUIDE calls RustGuide, first for its pages in onCreate, which leaves for MainActivity where the library did not load
    // (a process's death brings this page back first); later calls find it loaded. VIEW, INTRO and SYSTEM call no Rust
    companion object {
        private const val EXTRA_MODE = "guide_mode"
        private const val EXTRA_START = "guide_start"
        private const val EXTRA_PAGES = "guide_pages"
        private const val EXTRA_VERSIONS = "guide_versions"
        private const val EXTRA_SYSTEM = "guide_system"
        private const val EXTRA_NEWEST = "guide_newest"
        private const val EXTRA_VERSION = "guide_version"

        private const val KEY_PACK_SAID = "guide_pack_said"

        private val SYSTEM_PAGES = listOf(ENABLE, SELECT)

        // every page there is, each its own place: two ids' hashes may be one, and the pager would keep the wrong page
        private val ITEM_IDS: Map<String, Long> =
            (GuidePolicy.SETUP + IntroPages.PAGES.map { FEATURE + it.id }).withIndex().associate { (at, id) -> id to at.toLong() }

        internal fun itemIdOf(page: String): Long = ITEM_IDS[page] ?: -1L

        // skipped in this process: shown once was not enough, a user back from the system's settings had nothing to select it
        internal var skipped = false

        // a JVM test's library always loads: one throwing as a missing library's would
        @VisibleForTesting
        internal var shownTo: (List<GuidePage>, Uses) -> List<GuidePage> = RustGuide::shownTo

        fun guide(context: Context, startAt: String): Intent = of(context, Mode.GUIDE).putExtra(EXTRA_START, startAt)

        fun intro(context: Context, intro: GuidePolicy.Decision.Intro): Intent = of(context, Mode.INTRO)
            .putExtra(EXTRA_PAGES, intro.pages.map { it.id }.toTypedArray())
            .putExtra(EXTRA_VERSIONS, intro.pages.map { it.version.orEmpty() }.toTypedArray())
            .putExtra(EXTRA_SYSTEM, intro.system)
            .putExtra(EXTRA_NEWEST, intro.newest)

        fun system(context: Context): Intent = of(context, Mode.SYSTEM)

        /** A version's intro opened from 关于: every page, none for a version this one does not know. */
        fun view(context: Context, version: String): Intent = of(context, Mode.VIEW).putExtra(EXTRA_VERSION, version)

        private fun of(context: Context, mode: Mode) = Intent(context, SetupActivity::class.java).putExtra(EXTRA_MODE, mode.name)
    }
}
