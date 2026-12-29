/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.content.ClipData
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Canvas
import android.os.Looper
import android.os.PersistableBundle
import android.view.View
import android.widget.EditText
import android.widget.HorizontalScrollView
import android.widget.TextView
import androidx.core.view.accessibility.AccessibilityNodeInfoCompat
import androidx.lifecycle.lifecycleScope
import com.github.takahirom.roborazzi.RoborazziOptions
import com.github.takahirom.roborazzi.captureRoboImage
import kotlinx.coroutines.job
import kotlinx.coroutines.launch
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.comparesScreenshots
import org.fcitx.fcitx5.android.data.clipboard.ClipboardManager
import org.fcitx.fcitx5.android.data.clipboard.db.ClipFolderDao
import org.fcitx.fcitx5.android.data.clipboard.db.ClipboardDatabase
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.input.keyboard.KeyboardStyle
import org.fcitx.fcitx5.android.data.theme.TestThemes
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.clipboard.ClipboardFilterUi
import org.fcitx.fcitx5.android.input.floating.FloatingHandle
import org.fcitx.fcitx5.android.input.keyboard.OneHanded
import org.fcitx.fcitx5.android.input.menuPopup
import org.fcitx.fcitx5.android.input.menuTitles
import org.fcitx.fcitx5.android.input.onClipboard
import org.fcitx.fcitx5.android.ui.main.ClipFolderActivity
import org.fcitx.fcitx5.android.until
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import org.robolectric.shadows.ShadowToast

/** 收藏's folders on the keyboard: the row over the cards, the second menu, a folder's own menu and the window that names one. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "zh-rCN-w393dp-h851dp-port-440dpi")
class ClipFoldersUatTest {

    private val h = KeyboardHarness()

    @get:Rule
    val prefs = PrefsRule()

    @After
    fun close() = h.close()

    private fun s(id: Int, vararg args: Any) = h.service.getString(id, *args)

    private fun filter() = KeyboardHarness.find<ClipboardFilterUi>(h.inputView)!!

    private fun chips() = KeyboardHarness.all(filter()).filterIsInstance<TextView>().filter { h.shown(it) }.toList()

    private fun row() = chips().map { it.text.toString() }

    private fun chip(name: String) = chips().first { it.text.toString() == name }

    private fun waitForRow(vararg names: String) = h.waitFor("the row is ${names.toList()}") { h.relayout(); row() == names.toList() }

    private fun waitForCards(vararg shown: String) = h.waitFor("${shown.toList()} shown") {
        h.relayout()
        listOf(TOMORROW, LINK, PHONE, "后天见").filter { h.entry(it) != null }.toSet() == shown.toSet()
    }

    private fun long(view: View): List<String> {
        assertTrue(view.performLongClick())
        h.idle()
        return h.menuTitles()
    }

    /** Of the entry's menu, the line of its folders: the second menu's lines. */
    private fun second(entry: String, item: Int): List<String> {
        long(h.entry(entry)!!)
        h.menuPick(s(item) + " ▸")
        return h.menuTitles()
    }

    private fun into(entry: String, item: Int, target: String) {
        second(entry, item)
        h.menuPick(target)
    }

    private fun said(text: String) = until("said $text", { h.noticeTexts() }) {
        h.idle()
        h.notice()?.let { n -> KeyboardHarness.all(n.contentView).filterIsInstance<TextView>().any { it.text.toString() == text } } == true
    }

    private fun undo() = assertTrue(KeyboardHarness.all(h.notice()!!.contentView).filterIsInstance<TextView>().last { it.text.toString() == s(R.string.undo) }.performClick())

    private fun tab(page: Int) {
        h.tap(h.entry(s(page))!!)
        h.relayout()
    }

    private fun made(vararg names: String) = onClipboard { names.forEach { ClipboardManager.newFolder(it) } }

    private fun filed() = onClipboard {
        ClipboardManager.coroutineContext.job.children.forEach { it.join() }
        ClipboardManager.shelf().of.let { of -> ClipboardManager.entries(true).associate { it.text to of[it.id].orEmpty() } }
    }

    private fun waitForFiled(vararg of: Pair<String, String>) = h.waitFor("filed as ${of.toList()}, now ${filed()}") { filed() == of.toMap() }

    private fun copiedSensitive(text: String) {
        ClipboardManager.lastClipTimestamp = -1L
        ClipboardManager.lastEntry = null
        val clip = ClipData.newPlainText("", text)
        clip.description.extras = PersistableBundle().apply { putBoolean("android.content.extra.IS_SENSITIVE", true) }
        h.service.getSystemService(android.content.ClipboardManager::class.java).setPrimaryClip(clip)
        h.waitFor("$text stored") { ClipboardManager.lastEntry?.text == text }
        h.idle()
    }

    /** The window [intent] opens, [names] typed and OK pressed in turn; the error each left, null where it closed. */
    private fun named(intent: Intent, vararg names: String): List<String?> = Robolectric.buildActivity(ClipFolderActivity::class.java, intent).use { page ->
        page.setup()
        val box = page.get().findViewById<EditText>(R.id.clip_folder_name)
        val ok = page.get().findViewById<View>(R.id.clip_folder_ok)
        names.map { name ->
            box.error = null
            box.setText(name)
            ok.performClick()
            until("$name taken or refused", { box.error }) {
                h.idle()
                page.get().isFinishing || box.error != null
            }
            box.error?.toString()
        }
    }

    // opened once the entry is found still there, read off the main thread
    private fun opened(): Intent {
        val app = shadowOf(RuntimeEnvironment.getApplication())
        until("window opened") {
            h.idle()
            app.peekNextStartedActivity() != null
        }
        return app.nextStartedActivity.also { assertEquals(ClipFolderActivity::class.java.name, it.component!!.className) }
    }

    private fun threeFiled() {
        made("工作", "家")
        for (text in listOf(TOMORROW, LINK, PHONE)) h.copied(text)
        h.clipboard(PHONE)
        into(TOMORROW, R.string.clipboard_favorite_to, "工作")
        said("已收藏到「工作」")
        into(LINK, R.string.clipboard_favorite_to, "家")
        said("已收藏到「家」")
        long(h.entry(PHONE)!!)
        h.menuPick(s(R.string.clipboard_favorite))
        said(s(R.string.clipboard_favorited))
        waitForFiled(TOMORROW to "工作", LINK to "家", PHONE to "")
    }

    @Test
    @Uat("TB-435")
    fun keptStraightIntoAFolderWhichShowsItsOwn() {
        h.start()
        made("工作", "家")
        for (text in listOf(TOMORROW, LINK, PHONE)) h.copied(text)
        h.clipboard(PHONE)
        val first = long(h.entry(TOMORROW)!!)
        h.menuPick("收藏到… ▸")
        val targets = h.menuTitles()
        shot("second_menu")
        h.menuPick("工作")
        said("已收藏到「工作」")
        into(LINK, R.string.clipboard_favorite_to, "家")
        said("已收藏到「家」")
        long(h.entry(PHONE)!!)
        h.menuPick("收藏")
        said("已收藏")
        waitForRow("全部", "号码", "链接")
        tab(R.string.clipboard_favorites)
        waitForRow("全部", "工作", "家", "号码", "链接", "＋")
        waitForCards(TOMORROW, LINK, PHONE)
        val left = h.box(filter())
        h.capture("ClipFoldersUatTest/folders")
        h.tap(chip("工作"))
        waitForCards(TOMORROW)
        assertTrue(chip("工作").isSelected && !chip("全部").isSelected)
        assertEquals("the row stays as it was", left, h.box(filter()))
        h.tap(chip("号码"))
        waitForCards(PHONE)
        h.tap(chip("家"))
        waitForCards(LINK)
        h.tap(h.entry(LINK)!!)
        assertEquals(LINK, h.field.text.toString())
        h.clipboard()
        tab(R.string.clipboard_favorites)
        waitForCards(TOMORROW, LINK, PHONE)
        assertRows(
            "收藏到… right after 收藏" to { assertEquals(listOf("收藏", "收藏到… ▸"), first.take(2)) },
            "its folders and a new one, no 未分类" to { assertEquals(listOf("工作", "家", "新建分类"), targets) },
            "opened again: 全部" to { assertTrue(chip("全部").isSelected) },
        )
    }

    @Test
    @Uat("TB-436")
    fun withNoFoldersOneTapKeepsAndANewOneTakesTheEntry() {
        h.start()
        h.copied(TOMORROW)
        h.copied("后天见")
        h.clipboard("后天见")
        long(h.entry(TOMORROW)!!)
        h.menuPick("收藏")
        said("已收藏")
        tab(R.string.clipboard_favorites)
        waitForCards(TOMORROW)
        waitForRow("全部", "＋")
        tab(R.string.clipboard_recent)
        waitForCards(TOMORROW, "后天见")
        assertEquals(listOf("新建分类"), second("后天见", R.string.clipboard_favorite_to))
        h.menuPick("新建分类")
        h.idle()
        assertEquals(listOf(null), named(opened(), "工作"))
        assertEquals("已收藏到「工作」", ShadowToast.getTextOfLatestToast())
        waitForFiled(TOMORROW to "", "后天见" to "工作")

        tab(R.string.clipboard_favorites)
        waitForRow("全部", "工作", "＋")
        h.tap(chip("工作"))
        waitForCards("后天见")
        h.tap(h.described("新建分类"))
        val intent = opened()
        Robolectric.buildActivity(ClipFolderActivity::class.java, intent).use { page ->
            page.setup().get().findViewById<View>(R.id.clip_folder_cancel).performClick()
            assertTrue(page.get().isFinishing)
        }
        val errors = named(intent, "工作", "链接", " ", "长".repeat(21), " 家 ")
        waitForRow("全部", "工作", "家", "＋")
        h.tap(chip("家"))
        h.waitFor("the folder says it has nothing") { "这个分类里还没有收藏" in h.texts(h.inputView) }
        h.capture("ClipFoldersUatTest/folder_empty")
        val short = "分类名不能为空，最多 20 个字"
        assertEquals(listOf("已经有这个分类了", "「链接」是固定的分类，换个名字", short, short, null), errors)
    }

    @Test
    @Uat("TB-455")
    fun aFolderIsMadeBeforeAnyFavouriteAndNothingInTheRowMoves() {
        h.start()
        h.copied(TOMORROW)
        h.clipboard(TOMORROW)
        assertFalse("最近 has its row for kinds alone", h.shown(filter()))
        tab(R.string.clipboard_favorites)
        waitForRow("全部", "＋")
        assertTrue(chip("全部").isSelected)
        val hint = "${s(R.string.favorites_empty)}\n${s(R.string.favorites_empty_long_press)}"
        assertTrue(h.texts(h.inputView).toString(), hint in h.texts(h.inputView))
        h.capture("ClipFoldersUatTest/nothing_kept")
        val (all, plus) = h.box(chip("全部")) to h.box(chip("＋"))
        h.tap(h.described("新建分类"))
        assertEquals(listOf(null), named(opened(), "工作"))
        waitForRow("全部", "工作", "＋")
        h.tap(chip("工作"))
        h.waitFor("the folder says it has nothing") { "这个分类里还没有收藏" in h.texts(h.inputView) }
        tab(R.string.clipboard_recent)
        waitForCards(TOMORROW)
        into(TOMORROW, R.string.clipboard_favorite_to, "工作")
        said("已收藏到「工作」")
        tab(R.string.clipboard_favorites)
        waitForCards(TOMORROW)
        val kept = h.box(chip("全部")) to h.box(chip("＋"))
        long(h.entry(TOMORROW)!!)
        h.menuPick(s(R.string.clipboard_unfavorite))
        h.waitFor("nothing kept") { h.relayout(); hint in h.texts(h.inputView) }
        waitForRow("全部", "工作", "＋")
        assertTrue("its folders are still there, 全部 chosen", chip("全部").isSelected)
        h.capture("ClipFoldersUatTest/folders_alone")
        assertEquals("as the first favourite comes", all to plus, kept)
        assertEquals("as the last one goes", all to plus, h.box(chip("全部")) to h.box(chip("＋")))
        onClipboard { ClipboardManager.nukeTable() }
        waitForRow("全部", "＋")
    }

    @Test
    @Uat("TB-437")
    fun movedToAnotherFolderAndOutOfOne() {
        h.start()
        threeFiled()
        tab(R.string.clipboard_favorites)
        waitForRow("全部", "工作", "家", "号码", "链接", "＋")
        waitForCards(TOMORROW, LINK, PHONE)
        val order = onClipboard { ClipboardManager.entries(true).map { it.text } }
        val targets = second(TOMORROW, R.string.clipboard_move_to)
        val ticked = ticked()
        shot("move_menu")
        h.menuPick("家")
        said("已移到「家」")
        into(TOMORROW, R.string.clipboard_move_to, "未分类")
        said("已移出分类")
        tab(R.string.clipboard_recent)
        waitForCards(TOMORROW, LINK, PHONE)
        into(TOMORROW, R.string.clipboard_favorite_to, "工作")
        said("已移到「工作」")
        tab(R.string.clipboard_favorites)
        waitForRow("全部", "工作", "家", "号码", "链接", "＋")
        h.tap(chip("工作"))
        waitForCards(TOMORROW)
        into(TOMORROW, R.string.clipboard_move_to, "家")
        h.waitFor("gone from 工作") { h.relayout(); h.entry(TOMORROW) == null }
        assertTrue("still 工作", chip("工作").isSelected)
        h.tap(chip("家"))
        waitForCards(TOMORROW, LINK)
        long(h.entry(TOMORROW)!!)
        h.menuPick(s(R.string.clipboard_unfavorite))
        waitForCards(LINK)
        // told after the cards change: the notice before it has no undo
        said("已取消收藏")
        undo()
        waitForCards(TOMORROW, LINK)
        assertRows(
            "未分类 first" to { assertEquals(listOf("未分类", "工作", "家", "新建分类"), targets) },
            "where it is ticked" to { assertEquals(listOf("工作"), ticked) },
            "none moved among them, none more" to { assertEquals(order, onClipboard { ClipboardManager.entries(true).map { it.text } }) },
        )
    }

    /** Of the menu up, as a screen reader hears them. */
    private fun ticked(): List<String> {
        val list = checkNotNull(h.menuPopup()).listView!!
        val titles = h.menuTitles()
        return titles.filterIndexed { i, _ -> list.adapter.getView(i, null, list).let { row -> KeyboardHarness.all(row).any { AccessibilityNodeInfoCompat.wrap(it.createAccessibilityNodeInfo()).isChecked } } }
    }

    @Test
    fun aFolderDeletedAsItsMenuIsOpenIsSaidGone() {
        h.start()
        made("工作")
        h.copied(TOMORROW)
        h.clipboard(TOMORROW)
        second(TOMORROW, R.string.clipboard_favorite_to)
        onClipboard { ClipboardManager.deleteFolder("工作") }
        h.menuPick("工作")
        said("没有这个分类了")
        assertEquals(emptyMap<String, String>(), filed())
    }

    @Test
    @Uat("TB-438")
    fun aFoldersOwnMenuRenamesMovesDeletesAndUndoes() {
        h.start()
        made("一", "二", "三")
        h.copied(TOMORROW)
        h.copied(LINK)
        h.clipboard(LINK)
        for (text in listOf(TOMORROW, LINK)) {
            into(text, R.string.clipboard_favorite_to, "二")
            h.waitFor("$text in 二") { filed()[text] == "二" }
        }
        tab(R.string.clipboard_favorites)
        waitForRow("全部", "一", "二", "三", "链接", "＋")
        val menus = listOf("一", "二", "三").map { long(chip(it)).also { h.inputView.dismissMenu() } }
        long(chip("二"))
        shot("folder_menu")
        h.menuPick("左移")
        waitForRow("全部", "二", "一", "三", "链接", "＋")
        long(chip("二"))
        h.menuPick("右移")
        waitForRow("全部", "一", "二", "三", "链接", "＋")
        long(chip("二"))
        h.menuPick("右移")
        waitForRow("全部", "一", "三", "二", "链接", "＋")
        h.tap(chip("二"))
        waitForCards(TOMORROW, LINK)
        long(chip("二"))
        h.menuPick("改名")
        val errors = named(opened(), "三", "第二")
        // the window took the keyboard's place: the panel is opened anew, at 全部
        h.tap(h.described(s(R.string.back_to_keyboard)))
        h.clipboard()
        waitForRow("全部", "一", "三", "第二", "链接", "＋")
        val openedAtAll = chip("全部").isSelected
        waitForCards(TOMORROW, LINK)
        h.tap(chip("第二"))
        h.waitFor("第二 chosen") { h.relayout(); chip("第二").isSelected }
        waitForCards(TOMORROW, LINK)
        long(chip("第二"))
        h.menuPick("删除分类")
        said("已删除分类「第二」，内容还在收藏里")
        waitForRow("全部", "一", "三", "链接", "＋")
        waitForCards(TOMORROW, LINK)
        val fellBack = chip("全部").isSelected
        undo()
        waitForRow("全部", "一", "三", "第二", "链接", "＋")
        waitForFiled(TOMORROW to "第二", LINK to "第二")
        long(chip("第二"))
        h.menuPick("删除分类")
        waitForRow("全部", "一", "三", "链接", "＋")
        into(LINK, R.string.clipboard_move_to, "一")
        waitForFiled(TOMORROW to "", LINK to "一")
        onClipboard { ClipboardManager.nukeTable() }
        waitForRow("全部", "＋")
        assertRows(
            "the first goes no further left" to { assertEquals(listOf("改名", "右移", "删除分类"), menus[0]) },
            "one between" to { assertEquals(listOf("改名", "左移", "右移", "删除分类"), menus[1]) },
            "the last goes no further right" to { assertEquals(listOf("改名", "左移", "删除分类"), menus[2]) },
            "another's name refused, the new one taken" to { assertEquals(listOf("已经有这个分类了", null), errors) },
            "after the rename the panel opens at 全部" to { assertTrue(openedAtAll) },
            "deleted as it was shown: 全部" to { assertTrue(fellBack) },
        )
    }

    // the folder's own menu up, or its undo, as the folder goes, the clipboard is cleared or the storage is full
    @Test
    fun aFoldersMoveDeletionAndUndoSayWhyTheyDidNothing() {
        h.start()
        made("一", "二", "三")
        h.clipboard()
        tab(R.string.clipboard_favorites)
        waitForRow("全部", "一", "二", "三", "＋")
        fun pick(name: String, action: String, meanwhile: suspend () -> Unit) {
            long(chip(name))
            onClipboard { meanwhile() }
            h.menuPick(action)
        }
        pick("二", "右移") { ClipboardManager.moveFolder("二", 1) }
        waitForRow("全部", "一", "三", "二", "＋")
        onClipboard { ClipboardManager.coroutineContext.job.children.forEach { it.join() } }
        h.idle()
        assertNull("at the end already", h.notice())
        pick("二", "左移") { ClipboardManager.deleteFolder("二") }
        said("没有这个分类了")
        waitForRow("全部", "一", "三", "＋")
        pick("三", "删除分类") { ClipboardManager.deleteFolder("三") }
        until("said again", { h.noticeTexts() }) { h.idle(); "没有这个分类了" in h.noticeTexts().toString() }
        waitForRow("全部", "一", "＋")
        made("四")
        waitForRow("全部", "一", "四", "＋")
        val db = ClipboardManager::class.java.getDeclaredField("clbDb").apply { isAccessible = true }.get(ClipboardManager) as ClipboardDatabase
        val store = db.openHelper.writableDatabase
        store.execSQL("CREATE TRIGGER full BEFORE UPDATE ON ${ClipFolderDao.FOLDERS} BEGIN SELECT RAISE(ABORT, 'full'); END")
        pick("四", "左移") {}
        said(s(R.string.clipboard_not_written))
        store.execSQL("DROP TRIGGER full")
        pick("四", "删除分类") {}
        said("已删除分类「四」，内容还在收藏里")
        onClipboard { ClipboardManager.nukeTable() }
        undo()
        said("已经撤销不了了")
        assertEquals(emptyList<String>(), onClipboard { ClipboardManager.shelf().folders })
    }

    @Test
    @Uat("TB-440")
    fun aSensitiveOneStaysDottedAndAllOfItIsRead() {
        h.start()
        made("工作", "家")
        copiedSensitive("hunter2")
        h.copied(TOMORROW)
        h.clipboard(TOMORROW)
        long(h.described(s(R.string.a11y_sensitive_hidden)))
        h.menuPick("收藏到… ▸")
        h.menuPick("工作")
        said("已收藏到「工作」（敏感内容不进备份）")
        into(TOMORROW, R.string.clipboard_favorite_to, "工作")
        waitForFiled("hunter2" to "工作", TOMORROW to "工作")
        tab(R.string.clipboard_favorites)
        waitForRow("全部", "工作", "家", "＋")
        h.tap(chip("工作"))
        h.waitFor("工作 chosen") { h.relayout(); chip("工作").isSelected }
        waitForCards(TOMORROW)
        assertNotNull(h.described(s(R.string.a11y_sensitive_hidden)))
        assertTrue("hunter2" !in h.texts(h.inputView))

        fun node(v: View) = AccessibilityNodeInfoCompat.wrap(v.createAccessibilityNodeInfo())
        fun actions(v: View) = node(v).actionList.mapNotNull { it.label?.toString() }
        val work = chip("工作")
        val entry = h.entry(TOMORROW)!!
        assertRows(
            "a folder: what it does, chosen" to { assertEquals("筛选：工作" to true, work.contentDescription to node(work).isSelected) },
            "its long press says what for" to { assertTrue(actions(work).toString(), "改名、移动或删除" in actions(work)) },
            "全部 has none" to { assertFalse(node(chip("全部")).isLongClickable) },
            "＋" to { assertEquals("新建分类", chip("＋").contentDescription) },
            "the card's actions" to { assertTrue(actions(entry).toString(), "移到分类" in actions(entry)) },
        )
        // the action itself opens the second menu, at its first line
        node(entry).actionList.first { it.label == "移到分类" }.let { entry.performAccessibilityAction(it.id, null) }
        h.idle()
        assertEquals("未分类", h.menuTitles().first())
        h.inputView.dismissMenu()
    }

    private fun shot(name: String) {
        h.idle()
        val list = checkNotNull(h.menuPopup()).listView!!.rootView
        if (list.width == 0 || !comparesScreenshots) return
        val bitmap = Bitmap.createBitmap(list.width, list.height, Bitmap.Config.ARGB_8888)
        list.draw(Canvas(bitmap))
        bitmap.captureRoboImage("src/test/screenshots/ClipFoldersUatTest/$name.png", RoborazziOptions(recordOptions = RoborazziOptions.RecordOptions(resizeScale = 0.5)))
    }

    private val many = List(20) { if (it % 6 == 1) "第${it}个名字有二十个字那么长的一个分类的名字".take(20) else "分类$it" }

    private fun withMany() {
        h.start()
        made(*many.toTypedArray())
        for (text in listOf(TOMORROW, LINK, PHONE)) h.copied(text)
        onClipboard { ClipboardManager.entries(false).forEach { ClipboardManager.favoriteTo(it.id, many.last()) } }
        h.clipboard(PHONE)
        tab(R.string.clipboard_favorites)
        h.waitFor("the row with everything") { h.relayout(); row().size == many.size + 4 }
    }

    /** ＋ at the row's end wherever the others are scrolled, the last one chosen in sight, each name cut and not wrapped. */
    private fun assertManyFit(name: String) {
        val scroll = KeyboardHarness.all(filter()).filterIsInstance<HorizontalScrollView>().first()
        val plus = h.box(h.described("新建分类"))
        scroll.scrollTo(100_000, 0)
        h.relayout()
        h.tap(chip(many.last()))
        h.waitFor("the last chosen") { h.relayout(); chip(many.last()).isSelected }
        waitForCards(TOMORROW, LINK, PHONE)
        val last = h.box(chip(many.last()))
        val room = h.box(scroll)
        h.capture("ClipFoldersUatTest/$name")
        assertEquals("$name: ＋ stays", plus, h.box(h.described("新建分类")))
        assertTrue("$name: $last in $room", last.left >= room.left && last.right <= room.right)
        assertTrue("$name: beside ＋", room.right <= plus.left)
        assertTrue("$name: one line, cut", chips().all { it.lineCount == 1 } && chip(many[1]).layout.getEllipsisCount(0) > 0)
        assertEquals("$name: the whole name read", "筛选：${many[1]}", chip(many[1]).contentDescription)
        assertTrue("$name: its words all of their height", chips().all { it.layout.height <= it.height - it.paddingBottom })
    }

    @Test
    @Uat("TB-439")
    fun manyFoldersOnAPhoneUpright() {
        withMany()
        h.capture("ClipFoldersUatTest/many_first")
        assertManyFit("many")
        assertEquals(many.size + 2, second(TOMORROW, R.string.clipboard_move_to).size)
        shot("many_menu")
        h.inputView.dismissMenu()
        assertEquals(many.last(), filed()[TOMORROW])
    }

    @Test
    @Uat("TB-439")
    @Config(qualifiers = "zh-rCN-w393dp-h851dp-port-440dpi", fontScale = 2f)
    fun manyFoldersInTheLargestFont() {
        withMany()
        assertManyFit("many_large_font")
    }

    @Test
    @Uat("TB-439")
    @Config(qualifiers = "zh-rCN-w851dp-h393dp-land-440dpi")
    fun manyFoldersOnItsSide() {
        withMany()
        assertManyFit("many_landscape")
    }

    @Test
    @Uat("TB-439")
    fun manyFoldersOneHanded() {
        prefs.setStyle(KeyboardStyle.ONE_HANDED, side = OneHanded.Right)
        withMany()
        assertManyFit("many_one_handed")
    }

    @Test
    @Uat("TB-439")
    fun manyFoldersOnTheSmallestFloating() {
        floatSmallest()
        withMany()
        assertManyFit("many_floating_smallest")
    }

    private fun floatSmallest() {
        prefs.setStyle(KeyboardStyle.FLOATING)
        h.start()
        val handle = KeyboardHarness.find<FloatingHandle>(h.inputView)!!.resizeButton!!
        val smaller = AccessibilityNodeInfoCompat.wrap(handle.createAccessibilityNodeInfo()).actionList.first { it.label == s(R.string.floating_keyboard_smaller) }.id
        repeat(20) { handle.performAccessibilityAction(smaller, null) }
        h.relayout()
    }

    @Test
    @Uat("TB-439")
    @Config(qualifiers = "zh-rCN-w393dp-h851dp-port-night-440dpi")
    fun manyFoldersInADarkTheme() {
        val was = ThemeManager.prefs.normalModeTheme.getValue()
        prefs.set(ThemeManager.prefs.followSystemDayNightTheme, false)
        prefs.later { ThemeManager.setNormalModeTheme(was) }
        ThemeManager.setNormalModeTheme(TestThemes.PixelDark)
        withMany()
        assertManyFit("many_dark")
        second(TOMORROW, R.string.clipboard_move_to)
        shot("menu_dark")
    }

    /** An empty folder's hint, all of it in sight under the row. */
    private fun assertEmptyFits(name: String) {
        // the longest of 收藏's own hints
        prefs.set(AppPrefs.getInstance().clipboard.clipboardHistoryLimit, 0)
        h.clipboard()
        tab(R.string.clipboard_favorites)
        waitForRow("全部", "＋")
        assertHintFits("nothing_kept_$name", "${s(R.string.favorites_empty)}\n${s(R.string.favorites_empty_limit_zero)}")
        made("工作", "家")
        waitForRow("全部", "工作", "家", "＋")
        h.tap(chip("家"))
        assertHintFits("folder_empty_$name", "这个分类里还没有收藏")
    }

    private fun assertHintFits(name: String, hint: String) {
        h.waitFor("said: $hint") { h.relayout(); hint in h.texts(h.inputView) }
        h.capture("ClipFoldersUatTest/$name")
        val words = KeyboardHarness.all(h.inputView).filterIsInstance<TextView>().first { h.shown(it) && it.text.toString() == hint }
        val box = h.box(words)
        val room = h.box(filter().parent as View)
        assertTrue("$name: $box in $room", box.top >= h.box(chip("全部")).bottom - 1 && box.bottom <= room.bottom && box.left >= room.left && box.right <= room.right)
        assertTrue("$name: all its lines", words.layout.height <= words.height)
    }

    @Test
    @Uat("TB-439", "TB-455")
    @Config(qualifiers = "zh-rCN-w851dp-h393dp-land-440dpi")
    fun anEmptyFolderOnItsSide() {
        h.start()
        assertEmptyFits("landscape")
    }

    @Test
    @Uat("TB-439", "TB-455")
    fun anEmptyFolderOnTheSmallestFloating() {
        floatSmallest()
        assertEmptyFits("floating_smallest")
    }

    @Test
    @Uat("TB-439", "TB-455")
    @Config(qualifiers = "zh-rCN-w393dp-h851dp-port-440dpi", fontScale = 2f)
    fun anEmptyFolderInTheLargestFont() {
        h.start()
        assertEmptyFits("large_font")
    }

    // 收藏 told again as something is copied: the row does not jump back to the chosen one under a finger scrolling it
    @Test
    fun theRowStaysWhereItIsScrolledAsThePageIsReadAgain() {
        withMany()
        val scroll = KeyboardHarness.all(filter()).filterIsInstance<HorizontalScrollView>().first()
        scroll.scrollTo(500, 0)
        val held = chip("分类0")
        val drawn = held.background
        made("又一个")
        h.waitFor("one more") { h.relayout(); row().size == many.size + 5 }
        assertEquals(500, scroll.scrollX)
        assertTrue("the same button, not drawn anew", held === chip("分类0") && drawn === held.background)
    }

    @Test
    fun aWindowLeftForAnotherAppClosesAndAnEntryGoneIsSaid() {
        h.start()
        val gone = Intent(h.service, ClipFolderActivity::class.java).putExtra(ClipFolderActivity.KEEP, Int.MAX_VALUE)
        assertEquals(listOf(null), named(gone, "工作"))
        assertEquals("这一条已经删除", ShadowToast.getTextOfLatestToast())
        assertEquals(listOf("工作"), onClipboard { ClipboardManager.shelf().folders })
        Robolectric.buildActivity(ClipFolderActivity::class.java, Intent()).use { page ->
            page.setup().pause().stop()
            assertTrue(page.get().isFinishing)
        }
        assertNull(shadowOf(RuntimeEnvironment.getApplication()).nextStartedActivity)
    }

    @Test
    fun aRefusalAfterTheWindowClosedIsAToast() {
        h.start()
        made("工作")
        Robolectric.buildActivity(ClipFolderActivity::class.java, Intent()).use { page ->
            page.setup().get().findViewById<EditText>(R.id.clip_folder_name).setText("工作")
            page.get().findViewById<View>(R.id.clip_folder_ok).performClick()
            page.pause().stop()
            assertTrue(page.get().isFinishing)
            until("the refusal said") { h.idle(); ShadowToast.getTextOfLatestToast() == "已经有这个分类了" }
        }
    }

    /** What a test's last tap set writing holds the clipboard's lock till the main thread takes it on: the end once blocked that thread for good. */
    @Test
    fun aWriteUnderWayAtTheEndIsLetFinish() {
        h.start()
        h.copied("公园")
        h.idle()
        h.service.lifecycleScope.launch { ClipboardManager.favorite(ClipboardManager.lastEntry!!.id) }
        until("the write back for the main thread") { !shadowOf(Looper.getMainLooper()).isIdle }
        h.close()
        assertEquals(0, ClipboardManager.favoriteCount)
    }

    private companion object {
        const val TOMORROW = "明天见"
        const val LINK = "https://example.com/a"
        const val PHONE = "13800000001"
    }
}
