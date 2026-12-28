/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings

import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RectF
import android.widget.TextView
import androidx.appcompat.app.AlertDialog
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.runBlocking
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.EngineState
import org.fcitx.fcitx5.android.core.InputMethodEntry
import org.fcitx.fcitx5.android.core.InputMethodNames
import org.fcitx.fcitx5.android.core.TinyEngine
import org.fcitx.fcitx5.android.core.putPunctuationTable
import org.fcitx.fcitx5.android.core.startedHost
import org.fcitx.fcitx5.android.data.layout.CustomKeyboards
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.punctuation.PunctuationMapEntry
import org.fcitx.fcitx5.android.data.punctuation.PunctuationStartKeys
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.host.ChinesePunctuation
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboard
import org.fcitx.fcitx5.android.input.keyboard.KeyboardStyle
import org.fcitx.fcitx5.android.input.keyboard.canvas.BuiltInLayouts
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneBoard
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneKeyCell
import org.fcitx.fcitx5.android.input.keyboard.forgetTheTestsLayouts
import org.fcitx.fcitx5.android.input.keys.KeyLists
import org.fcitx.fcitx5.android.input.shortcut.KeyShortcutPages
import org.fcitx.fcitx5.android.input.theme.KeyNames
import org.fcitx.fcitx5.android.scene.Op
import org.fcitx.fcitx5.android.scene.keys.KeyId
import org.fcitx.fcitx5.android.uat.SettingsHarness
import org.fcitx.fcitx5.android.ui.main.settings.cards.KeyboardGlyphView
import org.fcitx.fcitx5.android.utils.appContext
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import org.robolectric.shadows.ShadowDialog
import splitties.dimensions.dp
import java.io.File

/** A user layout's tab: its name the card's, its own keys, a key another tab shares marked 共用 (none when not in use). */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class PopupOverridesLayoutTabTest : PopupOverridesFragmentTest.EditorDialog() {

    @get:Rule
    val folder = TemporaryFolder()

    private val dirWas = CustomKeyboards.dir
    private val schemeWas = EngineState.shuangpinScheme
    private val dir by lazy { File(folder.root, "layouts").apply { mkdirs() } }
    private val keyboard get() = AppPrefs.getInstance().keyboard

    @Before
    fun theTestsFolder() {
        CustomKeyboards.dir = { dir }
        EngineState.shuangpinScheme = ShuangpinScheme.ZIRANMA
        SceneBoard.forgetScenes()
    }

    @After
    fun asItWas() {
        forgetTheTestsLayouts(dirWas)
        EngineState.shuangpinScheme = schemeWas
        SceneBoard.forgetScenes()
    }

    // the 18 keys made 17 (HJK one key of its own name) plus a key typing 哈 with a long press; [changed] edits the file further
    private fun k17(changed: (String) -> String = { it }) {
        val text = BuiltInLayouts(st.activity).text("k18")!!.replaceFirst("id=\"k18\" name=\"18 键\"", "id=\"my-k17\" name=\"我的 17 键\" based-on=\"k18\"")
            .replace(Regex("<key id=\"r2c4\"[^>]*/>\\s*<key id=\"r2c5\"[^>]*/>"), "<key id=\"hjk\" width=\"fill\" label=\"HJK\" letters=\"hjk\" lean=\"off\" shortcut=\"my-k17/hjk\"/>")
            .replace("<include src=\"grouped-bottom\"/>", "<row><key id=\"ha\" label=\"哈\" send=\"commit:哈\" shortcut=\"my-k17/ha\" swipe-up=\"commit:哈哈\"><popup from=\"list\"><item text=\"嘿\"/></popup></key></row>\n  <include src=\"grouped-bottom\"/>")
        File(dir, "my-k17.xml").writeText(changed(text))
        CustomKeyboards.forget("my-k17")
        assertTrue(CustomKeyboards.choice("my-k17")!!.drawn)
    }

    private fun openPage(lists: String = KeyLists.HEADER) {
        prefs.set(AppPrefs.getInstance().internal.keyLists, lists)
        st.activity
        st.open(SettingsRoute.PopupOverrides)
    }

    private fun texts() = KeyboardHarness.all(st.activity.window.decorView).filterIsInstance<TextView>().map { it.text.toString() }.toList()

    // tap the card a text names
    private fun clickName(name: String) {
        var v: android.view.View = KeyboardHarness.all(st.activity.window.decorView).filterIsInstance<TextView>().first { it.text.toString() == name }
        while (!v.hasOnClickListeners()) v = v.parent as android.view.View
        v.performClick()
        st.idle()
    }

    @Test
    @Uat("ST-185")
    fun aLayoutInUseHasATabOfItsOwnKeys() {
        k17()
        prefs.set(keyboard.pinyinKeyboard, keyboard.pinyinKeyboard.getValue())
        prefs.set(keyboard.pinyinKeyboardLayout, "")
        keyboard.setImKeyboard(InputMethodCatalog.PINYIN, ImKeyboard.CUSTOM, "my-k17")
        openPage()
        clickName("我的 17 键")
        // the tab's title and own keys; the 18 keys' WE shared, its HJK and 哈 not
        assertTrue(texts().count { it == "我的 17 键" } >= 2)
        val shared = st.s(R.string.shortcut_shared_tag)
        assertTrue(keyCalled("WE").contentDescription.toString(), keyCalled("WE").contentDescription.endsWith(", $shared"))
        assertFalse(keyCalled("HJK").contentDescription.toString().endsWith(", $shared"))
        val we = dialogOf("WE")
        assertTrue(KeyboardHarness.all(we.window!!.decorView).filterIsInstance<TextView>().any { it.text.startsWith(st.s(R.string.shortcut_shared_with, st.s(R.string.shortcut_page_g18))) })
        we.dismiss()
        st.idle()
        // what the layout writes held or swiped is not the key's: it is set here alone
        val ha = dialogOf("哈")
        assertTrue(ha.isShowing)
        ha.dismiss()
        st.idle()
        val list = KeyCaps.resolver(st.activity, "my-k17")!!.edit(KeyId("my-k17/ha"))
        assertEquals(emptyList<String>(), list.items)
        assertNull(list.first)
    }

    @Test
    @Uat("KB-491")
    fun aLettersLayoutsOwnKeysMayBeAnothersTap() {
        File(dir, "uat-wubi3.xml").writeText(File("../uat/fixtures/layouts/uat-wubi3.layout").readText())
        CustomKeyboards.forget("uat-wubi3")
        val name = CustomKeyboards.choice("uat-wubi3")!!.name
        k17()
        keyboard.setImKeyboard(InputMethodCatalog.PINYIN, ImKeyboard.CUSTOM, "uat-wubi3")
        keyboard.setImKeyboard(InputMethodCatalog.SHUANGPIN, ImKeyboard.CUSTOM, "my-k17")
        openPage()
        fun offered(tab: String, key: String): Boolean {
            clickName(tab)
            val dialog = dialogOf(key)
            return KeyboardHarness.all(dialog.window!!.decorView).any { it.id == R.id.swipe_slot_press }.also {
                dialog.dismiss()
                st.idle()
            }
        }
        assertTrue(offered(name, "X"))
        assertFalse("three letters' key", offered("我的 17 键", "HJK"))
    }

    // the keyboard drawn over has no such key as it is typed on there: the items in their own order, not an empty card
    @Test
    @Uat("ST-544")
    fun aKeyItsOwnWhenHidesIsEditedInAFlatList() {
        k17 { it.replace("<key id=\"ha\"", "<key id=\"ha\" when=\"ime=english\"") }
        assertTrue("ha\" when=\"ime=english\"" in File(dir, "my-k17.xml").readText())
        keyboard.setImKeyboard(InputMethodCatalog.PINYIN, ImKeyboard.CUSTOM, "my-k17")
        openPage("@2\nmy-k17/ha\tset\t*\t哈哈\t嘿")
        clickName("我的 17 键")
        val d = dialogOf("哈")
        fun views() = KeyboardHarness.all(d.window!!.decorView)
        assertTrue(views().filterIsInstance<MenuStage>().none())
        val items = views().filter { it.hasOnClickListeners() }.mapNotNull { it.contentDescription?.toString()?.substringBefore(", ") }.toList()
        assertTrue("$items", listOf("哈哈", "嘿").all { it in items })
        d.dismiss()
        st.idle()
    }

    // an app-named key is the app's: letters and swipes the layout's own, the long press and editor the 18 keys'; the layout
    // let go, its tab goes and 全键盘 is picked
    @Test
    fun aSharedKeyIsTheAppsKeyAndItsTabGoesWithItsLayout() {
        k17 { it.replace("letters=\"we\" shortcut=\"g18/we\"", "letters=\"ew\" shortcut=\"g18/we\" swipe-down=\"commit:我们\"") }
        assertTrue("letters=\"ew\" shortcut=\"g18/we\" swipe-down" in File(dir, "my-k17.xml").readText())
        keyboard.setImKeyboard(InputMethodCatalog.PINYIN, ImKeyboard.CUSTOM, "my-k17")
        openPage()
        val app = KeyCaps.resolver(st.activity, "k18")!!.defaultOf(KeyId("g18/we"))
        assertEquals(app, KeyCaps.resolver(st.activity, "my-k17")!!.defaultOf(KeyId("g18/we")))
        // what EW would give: e before w
        assertTrue(app.toString(), app!!.items.indexOfFirst { it.text == "w" } < app.items.indexOfFirst { it.text == "e" })
        clickName("我的 17 键")
        val we = dialogOf("WE")
        val items = we.characters()
        assertTrue(items.toString(), "w" in items && "e" in items && items.none { "我们" in it })
        we.dismiss()
        st.idle()
        // let go: the page remade on the tab it had, which is gone
        keyboard.setImKeyboard(InputMethodCatalog.PINYIN, ImKeyboard.KEYS18)
        st.recreate()
        assertFalse(texts().toString(), "我的 17 键" in texts())
        val full = KeyboardHarness.all(st.activity.window.decorView).first { it.tag == "view:keys/board/${KeyShortcutPages.Full.form}" }
        assertTrue(full.isSelected)
    }

    // a key name two layouts share is 共用, edited on its layout with what the user set (嘿), not on the app board, which lacks it
    @Test
    fun aKeyOfItsOwnNameTwoLayoutsShareIsEditedOnItsLayout() {
        k17()
        val qwerty = BuiltInLayouts(st.activity).text("qwerty")!!.replaceFirst("id=\"qwerty\" name=\"26 键\"", "id=\"my-qw\" name=\"我的 26 键\" based-on=\"qwerty\"")
            .replaceFirst("  <row>\n    <key id=\"symbols\"", "  <row><key id=\"ha\" label=\"哈\" send=\"commit:哈\" shortcut=\"my-k17/ha\"/></row>\n  <row>\n    <key id=\"symbols\"")
        assertTrue("my-k17/ha" in qwerty)
        File(dir, "my-qw.xml").writeText(qwerty)
        CustomKeyboards.forget("my-qw")
        assertTrue(CustomKeyboards.choice("my-qw")!!.drawn)
        // put back after (PrefsRule)
        prefs.set(keyboard.pinyinKeyboard, keyboard.pinyinKeyboard.getValue())
        prefs.set(keyboard.pinyinKeyboardLayout, "")
        prefs.set(keyboard.englishKeyboard, keyboard.englishKeyboard.getValue())
        prefs.set(keyboard.englishKeyboardLayout, "")
        keyboard.setImKeyboard(InputMethodCatalog.PINYIN, ImKeyboard.CUSTOM, "my-k17")
        keyboard.setImKeyboard(InputMethodCatalog.ENGLISH, ImKeyboard.CUSTOM, "my-qw")
        openPage("@2\nmy-k17/ha\tset\t*\t嘿")
        clickName("我的 17 键")
        val shared = st.s(R.string.shortcut_shared_tag)
        assertTrue(keyCalled("哈").contentDescription.toString(), keyCalled("哈").contentDescription.endsWith(", $shared"))
        val ha = dialogOf("哈")
        val items = ha.characters()
        assertTrue(items.toString(), "嘿" in items)
        ha.dismiss()
        st.idle()
    }

    // one name breaking makes every card's name two lines high so a row is even. Native graphics: legacy Paint measures a
    // character a pixel, so no name would break
    @Test
    @GraphicsMode(GraphicsMode.Mode.NATIVE)
    fun aLongNameMakesEveryCardTwoLinesHigh() {
        val long = "我的十七键布局名字长得一行写不下的那种样子"
        assertTrue(long.length <= 24)
        k17 { it.replace("name=\"我的 17 键\"", "name=\"$long\"") }
        prefs.set(keyboard.pinyinKeyboard, keyboard.pinyinKeyboard.getValue())
        prefs.set(keyboard.pinyinKeyboardLayout, "")
        keyboard.setImKeyboard(InputMethodCatalog.PINYIN, ImKeyboard.CUSTOM, "my-k17")
        openPage()
        // the cards' names: the layout's, and one of the app's
        val cells = KeyboardHarness.all(st.activity.window.decorView).filter { it.tag?.toString()?.startsWith("view:keys/board/") == true }
        val names = cells.flatMap { KeyboardHarness.all(it).filterIsInstance<TextView>() }
            .filter { it.text.toString() == long || it.text.toString() == st.s(R.string.shortcut_page_g18) }.toList()
        assertEquals(names.map { it.text }.toString(), 2, names.size)
        assertTrue(names.all { it.minLines == 2 })
    }

    @Test
    @Uat("ST-186")
    fun aLayoutNotInUseHasNoTab() {
        k17()
        openPage()
        assertFalse(texts().toString(), "我的 17 键" in texts())
        assertNull((ShadowDialog.getLatestDialog() as? AlertDialog)?.takeIf { it.isShowing })
    }

    // 乱序17's keys are its own (luan17/d, U among D's): without its tab nothing could edit them; none under another
    // scheme, nor with 双拼 off
    @Test
    @Uat("SP-76")
    fun luan17HasATabOfItsOwnKeysWhileShuangpinIsOnWithIt() {
        fun ims(vararg names: String) {
            st.api.enabledIme = names.map { InputMethodEntry(it, it, "", it, "zh_CN") }.toTypedArray()
        }
        ims(InputMethodCatalog.SHUANGPIN, InputMethodCatalog.ENGLISH)
        openPage()
        val name = st.s(R.string.shuangpin_luan17)
        assertFalse(texts().toString(), name in texts())
        EngineState.shuangpinScheme = ShuangpinScheme.LUAN17
        ims(InputMethodCatalog.PINYIN, InputMethodCatalog.ENGLISH)
        st.recreate()
        assertFalse(texts().toString(), name in texts())
        ims(InputMethodCatalog.SHUANGPIN, InputMethodCatalog.ENGLISH)
        st.recreate()
        clickName(name)
        val d = dialogOf("D")
        val items = d.characters()
        assertTrue(items.toString(), listOf("+", "D", "ð", "U").all { it in items })
        d.dismiss()
        st.idle()
        assertEquals(listOf("+", "D", "ð", "U"), KeyCaps.resolver(st.activity, "luan17")!!.edit(KeyId("luan17/d")).items)
    }

    @Test
    fun aKeyEnglishAloneShowsIsDrawnWithEnglishsMarks() {
        st.api.chinesePunctuationCached = ChinesePunctuation.map
        fun comma(vararg names: String): List<String> {
            st.api.enabledIme = names.map { InputMethodEntry(it, it, "", it, "zh_CN") }.toTypedArray()
            openPage()
            clickName(st.s(R.string.shortcut_page_function))
            return KeyboardHarness.all(st.activity.window.decorView).filterIsInstance<SceneKeyCell>().mapNotNull { it.keyNode }.single { it.shortcut == "fn/comma" }
                .ops(false).filterIsInstance<Op.Text>().map { it.text }
        }
        assertEquals("，", comma(InputMethodCatalog.PINYIN, InputMethodCatalog.ENGLISH).first())
        assertEquals(",", comma(InputMethodCatalog.ENGLISH).first())
    }

    // 滑动列's and 宠物's cards hold no keys, and what is on decides how a page's keys are drawn
    @Test
    @Uat("KB-552")
    fun everyCardOfThePageOpensWithInputMethodsOn() {
        val on = listOf(InputMethodCatalog.PINYIN, InputMethodCatalog.SHUANGPIN, InputMethodCatalog.STROKE, InputMethodCatalog.ENGLISH)
        st.api.enabledIme = on.map { InputMethodEntry(it, it, "", it, "zh_CN") }.toTypedArray()
        openPage()
        fun cards() = KeyboardHarness.all(st.activity.window.decorView).filter { (it.tag as? String)?.startsWith("view:keys/board/") == true }
        val tags = cards().map { it.tag as String }.toList()
        assertTrue(tags.toString(), listOf("scroll", "pet").all { "view:keys/board/$it" in tags })
        tags.forEach { tag ->
            val card = cards().first { it.tag == tag }
            KeyboardHarness.all(card).first { it.hasOnClickListeners() }.performClick()
            st.idle()
            assertTrue(tag, cards().any { it.tag == tag })
        }
        st.recreate()
        assertEquals(tags, cards().map { it.tag as String }.toList())
    }

    // the marks the host itself tells: its next start's first keyboard is English's, with none
    @Test
    @Uat("TBL-69")
    fun withEnglishTheFirstTheChineseKeyboardsKeysAreDrawnWithTheHostsMarks() {
        val home = File(folder.root, "home")
        val host = startedHost(TinyEngine(home))
        try {
            runBlocking {
                // the built-in table is not among the test's assets
                host.putPunctuationTable(home, listOf(PunctuationMapEntry(",", "，", ""), PunctuationMapEntry(".", "。", ""), PunctuationMapEntry(";", "；", "")))
                host.setEnabledIme(arrayOf(InputMethodNames.KEYBOARD, InputMethodCatalog.PINYIN, InputMethodCatalog.STROKE))
                host.reloadConfig()
            }
            assertEquals("the next start's", emptyMap<String, String>(), PunctuationStartKeys.known)
            SettingsHarness(host = host).use { page ->
                page.open(SettingsRoute.PopupOverrides)
                fun drawn(tab: Int, shortcut: String): String {
                    var v: android.view.View = KeyboardHarness.all(page.activity.window.decorView).filterIsInstance<TextView>().first { it.text.toString() == page.s(tab) }
                    while (!v.hasOnClickListeners()) v = v.parent as android.view.View
                    v.performClick()
                    page.idle()
                    return KeyboardHarness.all(page.activity.window.decorView).filterIsInstance<SceneKeyCell>().mapNotNull { it.keyNode }.first { it.shortcut == shortcut }
                        .ops(false).filterIsInstance<Op.Text>().first().text
                }
                assertEquals("，", drawn(R.string.im_stroke, "stroke/8"))
                assertEquals("，", drawn(R.string.shortcut_page_function, "fn/comma"))
                page.open(SettingsRoute.T9Letters)
                val one = KeyboardHarness.all(page.activity.window.decorView).filterIsInstance<SceneKeyCell>().first().keyNode!!.ops(false).filterIsInstance<Op.Text>().map { it.text }
                assertTrue(one.toString(), one.any { "；" in it })
            }
        } finally {
            host.stop()
            PunctuationStartKeys.forget(appContext)
        }
    }

    // 笔画's 3×3 and 0 are its own (stroke/1 … 9, stroke/0): a tab only while 笔画 is added, its keys as built in the nine keys' of their places
    @Test
    @Uat("TBL-69")
    fun strokeHasATabOfItsOwnKeysWhileItIsAdded() {
        fun ims(vararg names: String) {
            st.api.enabledIme = names.map { InputMethodEntry(it, it, "", it, "zh_CN") }.toTypedArray()
        }
        ims(InputMethodCatalog.PINYIN, InputMethodCatalog.ENGLISH)
        openPage()
        val name = st.s(R.string.im_stroke)
        assertFalse(texts().toString(), name in texts())
        ims(InputMethodCatalog.PINYIN, InputMethodCatalog.STROKE)
        st.recreate()
        clickName(name)
        for (label in listOf("一", "丨", "丿", "丶", "乛", "*", "、", "，", "。", "0")) keyCalled(label)
        // drawn as the keyboard's keys
        st.api.chinesePunctuationCached = ChinesePunctuation.map
        st.recreate()
        clickName(name)
        fun drawn(label: String) = KeyboardHarness.all(keyCalled(label)).filterIsInstance<SceneKeyCell>().single().keyNode!!.ops(false).filterIsInstance<Op.Text>().map { it.text }
        assertEquals(listOf("，", "。"), listOf("，", "。").map { drawn(it).first() })
        // each row in the keyboard's columns, not centred alone: 、 under 一, 。 under 丿, the 0 in the column right of them
        fun left(label: String) = IntArray(2).also { keyCalled(label).getLocationOnScreen(it) }[0].toFloat()
        fun right(label: String) = left(label) + keyCalled(label).width
        assertEquals(left("一"), left("、"), 1f)
        assertEquals(right("丿"), right("。"), 1f)
        assertTrue("${left("0")} ${right("丿")}", left("0") > right("丿"))
        // the tab's picture as drawn: the third row's 、 under 一, its 0 in the column right of 丿, which rows 1 and 2 lack
        val (glyph, picture) = KeyboardHarness.all(st.activity.window.decorView).filterIsInstance<KeyboardGlyphView>().map { g ->
            val keys = mutableListOf<RectF>()
            g.draw(object : Canvas() {
                override fun drawRoundRect(rect: RectF, rx: Float, ry: Float, paint: Paint) {
                    keys += RectF(rect)
                }
            })
            g to keys.groupBy { it.top }.toSortedMap().values.toList()
        }.single { (_, rows) -> rows.map { it.size } == listOf(3, 3, 4) }
        // in px: half of one is nothing to see
        val gap = st.activity.dp(2).toFloat()
        assertEquals(picture[0][0].left, picture[2][0].left, 0.5f)
        assertEquals(picture[0][2].right + gap, picture[2][3].left, 0.5f)
        assertTrue(picture.toString(), picture[0][2].right < picture[2][3].left)
        // the 0 ends at the picture's right edge
        assertEquals((glyph.width * (1 + KeyboardGlyphView.WIDTH_PART) - gap) / 2, picture[2][3].right, 0.5f)
        val d = dialogOf("丨")
        val items = d.characters()
        assertTrue(items.toString(), listOf("A", "2", "a", "c").all { it in items })
        d.dismiss()
        st.idle()
        for (n in 1..9) {
            assertEquals("$n", KeyCaps.resolver(st.activity, "nine")!!.edit(KeyId("t9/$n")).items, KeyCaps.resolver(st.activity, "stroke")!!.edit(KeyId("stroke/$n")).items)
        }
        // the 0 as the nine keys' by default: nothing held
        assertEquals(emptyList<Any>(), KeyCaps.resolver(st.activity, "stroke")!!.edit(KeyId("stroke/0")).items)
        assertEquals("stroke", KeyCaps.defaultBoard("stroke/2"))
    }

    // each card's board laid out once per view: a tap's rebuild takes the places made before
    @Test
    fun aBoardIsLaidOutOncePerViewNotAtEveryRebuild() {
        openPage()
        val page = st.page as PopupOverridesFragment
        val name = KeyShortcutPages.Full.names.first()
        // the cards' boards were laid out through the cache, a board each, and none again by the tap's rebuild
        assertTrue("${page.boardPlaces.laidOut}", page.boardPlaces.laidOut > 1)
        val made = page.boardPlaces.of(st.activity, KeyCaps.defaultBoard(name), name)
        val laidOut = page.boardPlaces.laidOut
        clickName(st.s(R.string.shortcut_page_g14))
        assertEquals(laidOut, page.boardPlaces.laidOut)
        assertSame(made, page.boardPlaces.of(st.activity, KeyCaps.defaultBoard(name), name))
    }

    // split on a tablet, the card is still one board: no gap between g and h
    @Test
    fun aSplitKeyboardsCardIsOneBoard() {
        prefs.setStyle(KeyboardStyle.SPLIT)
        assertTrue(KeyCaps.board(st.activity, "full/g").split)
        val places = KeyCaps.places(st.activity, KeyNames.QWERTY, "full/g")
        assertEquals(places.getValue("full/g").endInclusive, places.getValue("full/h").start, 1e-6)
    }

    // remade while fcitx starts, 笔画's tab is not there yet: it is the one shown again once fcitx tells 笔画 is on
    @Test
    fun strokesTabRestoredWhileFcitxStartsComesBackOnceItIsUp() {
        val on = arrayOf(InputMethodEntry(InputMethodCatalog.STROKE, "笔画", "", "笔画", "zh_CN"))
        st.api.enabledIme = on
        openPage()
        clickName(st.s(R.string.im_stroke))
        keyCalled("丨")
        val starting = CompletableDeferred<Unit>()
        st.api.starting = starting
        st.api.enabledIme = emptyArray()
        st.recreate()
        assertFalse(texts().toString(), st.s(R.string.im_stroke) in texts())
        st.api.enabledIme = on
        starting.complete(Unit)
        st.idle()
        keyCalled("丨")
    }

    // up without 笔画 the restored tab is dropped: added again later, it is not jumped to
    @Test
    fun aRestoredStrokesTabIsDroppedOnceFcitxIsUpWithoutIt() {
        val on = arrayOf(InputMethodEntry(InputMethodCatalog.STROKE, "笔画", "", "笔画", "zh_CN"))
        st.api.enabledIme = on
        openPage()
        clickName(st.s(R.string.im_stroke))
        keyCalled("丨")
        val starting = CompletableDeferred<Unit>()
        st.api.starting = starting
        st.api.enabledIme = emptyArray()
        st.recreate()
        st.api.enabledIme = arrayOf(InputMethodEntry(InputMethodCatalog.PINYIN, "拼音", "", "拼", "zh_CN"))
        starting.complete(Unit)
        st.idle()
        st.api.starting = null
        st.api.enabledIme = on
        st.recreate()
        assertTrue(texts().toString(), st.s(R.string.im_stroke) in texts())
        assertFalse(KeyboardHarness.all(st.activity.window.decorView).any { it.contentDescription?.toString()?.substringBefore(',') == "丨" })
    }

    // fcitx starting tells nothing on: 乱序17's tab is shown till it does, then remade by what is on
    @Test
    fun luan17sTabWhileFcitxStartsIsRemadeOnceItTellsWhatIsOn() {
        EngineState.shuangpinScheme = ShuangpinScheme.LUAN17
        val starting = CompletableDeferred<Unit>()
        st.api.starting = starting
        openPage()
        val name = st.s(R.string.shuangpin_luan17)
        assertTrue(texts().toString(), name in texts())
        st.api.enabledIme = arrayOf(InputMethodCatalog.PINYIN, InputMethodCatalog.ENGLISH).map { InputMethodEntry(it, it, "", it, "zh_CN") }.toTypedArray()
        starting.complete(Unit)
        st.idle()
        assertFalse(texts().toString(), name in texts())
    }
}
