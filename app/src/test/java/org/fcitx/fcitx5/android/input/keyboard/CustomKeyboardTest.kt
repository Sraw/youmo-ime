/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import android.text.InputType
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.widget.HorizontalScrollView
import android.widget.ScrollView
import android.widget.TextView
import androidx.core.view.children
import androidx.core.view.isVisible
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.LifecycleRegistry
import androidx.lifecycle.setViewTreeLifecycleOwner
import androidx.preference.ListPreference
import androidx.preference.PreferenceManager
import java.io.File
import kotlin.math.roundToInt
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.EngineState
import org.fcitx.fcitx5.android.core.FcitxKeyMapping
import org.fcitx.fcitx5.android.core.FormattedText
import org.fcitx.fcitx5.android.core.InputMethodEntry
import org.fcitx.fcitx5.android.core.KeyStates
import org.fcitx.fcitx5.android.core.KeySym
import org.fcitx.fcitx5.android.core.UNICODE
import org.fcitx.fcitx5.android.core.fixture
import org.fcitx.fcitx5.android.core.phoneStorage
import org.fcitx.fcitx5.android.data.layout.CustomKeyboards
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.prefs.EnglishKeyboard
import org.fcitx.fcitx5.android.data.prefs.PinyinKeyboard
import org.fcitx.fcitx5.android.data.prefs.ShuangpinKeyboard
import org.fcitx.fcitx5.android.data.theme.TestThemes
import org.fcitx.fcitx5.android.data.theme.materialPack
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.engine.pinyin.ZhuyinKeys
import org.fcitx.fcitx5.android.engine.rs.RustImKeyboards
import org.fcitx.fcitx5.android.engine.rs.TouchLibrary
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.SceneShownKey
import org.fcitx.fcitx5.android.input.keyboard.canvas.BuiltInLayouts
import org.fcitx.fcitx5.android.input.keyboard.canvas.KeyboardCanvasView
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneBoard
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneKeyCell
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneLayouts
import org.fcitx.fcitx5.android.input.popup.PopupAction
import org.fcitx.fcitx5.android.input.popup.PopupActionListener
import org.fcitx.fcitx5.android.input.sent
import org.fcitx.fcitx5.android.scene.KeyState
import org.fcitx.fcitx5.android.scene.Op
import org.fcitx.fcitx5.android.scene.engine.Env
import org.fcitx.fcitx5.android.scene.engine.Input
import org.fcitx.fcitx5.android.scene.engine.Texts
import org.fcitx.fcitx5.android.scene.keys.KeyId
import org.fcitx.fcitx5.android.scene.keys.KeyboardVariant
import org.fcitx.fcitx5.android.scene.keys.ScrollDefaults
import org.fcitx.fcitx5.android.scene.keys.ScrollItem
import org.fcitx.fcitx5.android.ui.main.settings.KeyCaps
import org.fcitx.fcitx5.android.ui.main.settings.PlaceholderStrings
import org.fcitx.fcitx5.android.ui.main.settings.im.InputMethodSettings
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config

/** A user's layout as an input method's keyboard: drawn in place of the app's, its base where its file is refused or gone, put back on its base when deleted. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class CustomKeyboardTest {

    @get:Rule
    val folder = TemporaryFolder()

    private val context = RuntimeEnvironment.getApplication()
    private val prefs = AppPrefs.getInstance().keyboard
    private val dirWas = CustomKeyboards.dir
    private val schemeWas = EngineState.shuangpinScheme
    private val dir by lazy { File(folder.root, "layouts").apply { mkdirs() } }

    private class Owner : LifecycleOwner {
        override val lifecycle = LifecycleRegistry(this)
    }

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
        prefs.pinyinKeyboard.setValue(prefs.pinyinKeyboard.defaultValue)
        prefs.englishKeyboard.setValue(prefs.englishKeyboard.defaultValue)
        prefs.shuangpinKeyboard.setValue(prefs.shuangpinKeyboard.defaultValue)
        listOf(prefs.pinyinKeyboardLayout, prefs.shuangpinKeyboardLayout, prefs.englishKeyboardLayout, prefs.tableKeyboardLayout).plus(prefs.eachTableKeyboard.values).plus(prefs.eachTableKeyboardLayout.values).forEach { it.setValue("") }
        prefs.keyboardLayoutsOffered.setValue("")
    }

    private fun own(id: String, base: String = "qwerty", edit: (String) -> String = { it }): CustomChoice? {
        val text = edit(BuiltInLayouts(context).text(base)!!.replaceFirst("id=\"$base\"", "id=\"$id\" based-on=\"$base\""))
        File(dir, "$id.xml").writeText(text)
        CustomKeyboards.forget(id)
        return CustomKeyboards.choice(id)
    }

    private fun swapped(t: String) = t.replace("<key id=\"q\" label=\"{case:q}\" send=\"q\"", "<key id=\"q\" label=\"{case:w}\" send=\"w\"")
        .replace("<key id=\"w\" label=\"{case:w}\" send=\"w\"", "<key id=\"w\" label=\"{case:q}\" send=\"q\"")

    private fun TextKeyboard.wired() = apply { setViewTreeLifecycleOwner(Owner()) }.laidOut()

    private fun labelOf(keyboard: BaseKeyboard, id: String) = keyboard.shownKeys().single { it.id == id }.label

    @Test
    fun aLayoutOfTheUsersIsDrawnInPlaceOfTheApps() {
        val mine = own("my-qwerty", edit = ::swapped)!!
        assertTrue(mine.drawn)
        val app = TextKeyboard(context, TestThemes.PixelDark).wired()
        val custom = TextKeyboard(context, TestThemes.PixelDark, custom = "${mine.id}@${mine.stamp}").wired()
        assertEquals(labelOf(app, "w"), labelOf(custom, "q"))
        assertEquals(labelOf(app, "q"), labelOf(custom, "w"))
        // another stamp (the file replaced) is another keyboard
        val name = KeyboardNames.of(TextKeyboard.Name, mine)
        assertEquals(TextKeyboard.Name, KeyboardNames.base(name))
        assertEquals("${mine.id}@${mine.stamp}", KeyboardNames.custom(name))
        assertTrue(KeyboardNames.sameLayout(name, "${mine.id}@other"))
    }

    // ST-350's layout: 大千 with ㄅ and ㄆ swapped; 注音九键 with a group key wider
    @Test
    @Uat("ST-350")
    fun aZhuyinLayoutIsDrawnOnTheZhuyinKeyboards() {
        File(dir, "uat-zhuyin.xml").writeText(fixture("layouts/uat-zhuyin-1.0.layout").readText())
        CustomKeyboards.forget("uat-zhuyin")
        val full = CustomKeyboards.choice("uat-zhuyin")!!
        assertTrue(full.drawn)
        prefs.setImKeyboard(InputMethodCatalog.PINYIN, ImKeyboard.CUSTOM, full.id)
        val name = lettersOf(InputMethodCatalog.PINYIN, prefs.imKeyboards())
        assertEquals(ZhuyinKeyboard.NameFull, KeyboardNames.base(name))
        assertEquals("${full.id}@${full.stamp}", KeyboardNames.custom(name))
        val drawn = ZhuyinKeyboard(context, TestThemes.PixelDark, nine = false, custom = KeyboardNames.custom(name)).laidOut()
        assertEquals("ㄆ", labelOf(drawn, "1"))
        assertEquals("ㄅ", labelOf(drawn, "q"))
        assertEquals("ㄅ", labelOf(ZhuyinKeyboard(context, TestThemes.PixelDark, nine = false).laidOut(), "1"))
        // a key types the symbol it shows
        fun typed(keyboard: ZhuyinKeyboard, id: String): KeyAction {
            val sent = ArrayList<KeyAction>()
            keyboard.keyActionListener = KeyActionListener { action, _ -> sent += action }
            keyboard.shownKeys().first { it.id == id }.click()
            return sent.single()
        }
        fun sym(code: Int) = KeyAction.SymAction(KeySym(UNICODE + code), KeyStates.Virtual)
        assertEquals(sym(Keyboard.zhuyinKey('ㄆ')), typed(drawn, "1"))
        // 注音九键's first two groups swapped: each key types the group it shows
        val nine = own("my-zhuyin-nine", base = "zhuyin-nine") {
            it.replace("<key id=\"r1c2\" label=\"ㄅㄉㄚ\"", "<key id=\"r1c2\" label=\"@\"").replace("<key id=\"r1c3\" label=\"ㄍㄐㄞ\"", "<key id=\"r1c3\" label=\"ㄅㄉㄚ\"")
                .replace("<key id=\"r1c2\" label=\"@\"", "<key id=\"r1c2\" label=\"ㄍㄐㄞ\"")
        }!!
        assertTrue(nine.drawn)
        val mine = ZhuyinKeyboard(context, TestThemes.PixelDark, nine = true, custom = "${nine.id}@${nine.stamp}").laidOut()
        assertEquals("ㄅㄉㄚ", labelOf(ZhuyinKeyboard(context, TestThemes.PixelDark, nine = true).laidOut(), "r1c2"))
        assertEquals(listOf("ㄍㄐㄞ", "ㄅㄉㄚ"), listOf(labelOf(mine, "r1c2"), labelOf(mine, "r1c3")))
        assertEquals(sym(Keyboard.zhuyinNineKey(ZhuyinKeys.GROUP_SYMBOLS.indexOf("ㄍㄐㄞ"))), typed(mine, "r1c2"))
    }

    // ST-360's layout: 乱序17 with its first two keys swapped, drawn on 乱序17's board under that scheme alone
    @Test
    @Uat("ST-360")
    fun aLuan17LayoutIsDrawnOnLuan17sBoard() {
        File(dir, "uat-luan17.xml").writeText(fixture("layouts/uat-luan17-1.0.layout").readText())
        CustomKeyboards.forget("uat-luan17")
        val mine = CustomKeyboards.choice("uat-luan17")!!
        assertTrue(mine.drawn)
        prefs.setImKeyboard(InputMethodCatalog.SHUANGPIN, ImKeyboard.CUSTOM, mine.id)
        val name = lettersOf(InputMethodCatalog.SHUANGPIN, prefs.imKeyboards(), ShuangpinScheme.LUAN17)
        assertEquals(TextKeyboard.NameLuan17, KeyboardNames.base(name))
        assertEquals("${mine.id}@${mine.stamp}", KeyboardNames.custom(name))
        fun firstRow(k: TextKeyboard) = k.wired().shownKeys().sortedWith(compareBy({ it.bounds.top }, { it.bounds.left })).take(2).map { it.label }
        assertEquals(listOf("HP", "Sh"), firstRow(TextKeyboard(context, TestThemes.PixelDark, board = TextKeyboard.LUAN17)))
        assertEquals(listOf("Sh", "HP"), firstRow(TextKeyboard(context, TestThemes.PixelDark, KeyboardNames.custom(name), board = TextKeyboard.LUAN17)))
        // under another scheme: the full keyboard, the app's
        assertEquals(TextKeyboard.Name, lettersOf(InputMethodCatalog.SHUANGPIN, prefs.imKeyboards(), ShuangpinScheme.XIAOHE))
    }

    // a board lacking keys is drawn as it is, never its base in its place
    @Test
    fun oneLackingKeysIsDrawnAsItIs() {
        val noBackspace = own("my-qwerty") { swapped(it).replace(Regex("<key id=\"backspace\"[^>]*?/>"), "") }!!
        assertTrue(noBackspace.drawn)
        val drawn = TextKeyboard(context, TestThemes.PixelDark, custom = "${noBackspace.id}@${noBackspace.stamp}").wired()
        assertEquals(labelOf(TextKeyboard(context, TestThemes.PixelDark).wired(), "q"), labelOf(drawn, "w"))
        assertTrue(drawn.shownKeys().none { it.id == "backspace" })
        // the nine keys without 0, their side slot under another id: the column in the slot of its kind
        val nine = own("my-nine", base = "nine") {
            it.replace(Regex("<key id=\"0\"[^>]*/>"), "<gap width=\"18\"/>").replace("<slot id=\"side\"", "<slot id=\"syllables\"")
        }!!
        assertTrue(nine.drawn)
        val t9 = T9Keyboard(context, TestThemes.PixelDark, semicolon = false, custom = "${nine.id}@${nine.stamp}").laidOut()
        assertTrue(t9.shownKeys().none { it.id == "0" })
        val slot = KeyboardHarness.all(t9).filterIsInstance<KeyboardCanvasView>().single().scene!!.slots.single { it.kind == "nine-side" }
        assertEquals("syllables", slot.id)
        val column = (0 until t9.childCount).map { t9.getChildAt(it) }.filterIsInstance<ScrollView>().single()
        assertEquals(View.VISIBLE, column.visibility)
        assertEquals(slot.bounds.width.roundToInt(), column.width)
    }

    @Test
    @Uat("SP-121")
    fun theNineKeysShowTheSchemesFinalsWhile双拼IsTyped() {
        val nine = own("my-nine", base = "nine") { it.replace("label=\"{nine-letters:2}\"", "label=\"{sp-keys:abc}\"") }!!
        val was = EngineState.shuangpinHints
        try {
            EngineState.shuangpinHints = mapOf("sp-hint:a" to "a", "sp-hint:b" to "in", "sp-hint:c" to "ao")
            val t9 = T9Keyboard(context, TestThemes.PixelDark, shuangpin = true, semicolon = false, custom = "${nine.id}@${nine.stamp}").laidOut()
            t9.onInputMethodUpdate(InputMethodEntry(InputMethodCatalog.SHUANGPIN, "", "", "", "zh_CN"))
            t9.catchUpMoment()
            assertEquals("ABC\na in ao", labelOf(t9, "2"))
        } finally {
            EngineState.shuangpinHints = was
        }
    }

    // ST-221's layout: a row of its own over the bottom one, the nine keys' list across it
    @Test
    @Uat("ST-221")
    fun aLetterLayoutsHorizontalColumnShowsTheFieldsListAndTypesIt() {
        File(dir, "uat-qwerty-scroll.xml").writeText(fixture("layouts/uat-qwerty-scroll.layout").readText())
        CustomKeyboards.forget("uat-qwerty-scroll")
        val mine = CustomKeyboards.choice("uat-qwerty-scroll")!!
        assertTrue(mine.drawn)
        prefs.setImKeyboard(InputMethodCatalog.PINYIN, ImKeyboard.CUSTOM, mine.id)
        val h = KeyboardHarness()
        try {
            fun column() = KeyboardHarness.all(h.keyboard).filterIsInstance<HorizontalScrollView>().single { h.shown(it) && it.parent is BaseKeyboard }
            fun items() = (column().getChildAt(0) as ViewGroup).children.filterIsInstance<TextView>().filter { it.isVisible }.toList()
            fun texts(id: String) = ScrollDefaults.of(id)!!.map { (it as ScrollItem.Text).text }
            h.start()
            val slot = KeyboardHarness.all(h.keyboard).filterIsInstance<KeyboardCanvasView>().single { h.shown(it) }.scene!!.slots.single { it.kind == "scroll" }
            val v = column()
            assertEquals(slot.bounds.width.roundToInt(), v.width)
            assertEquals(ScrollDefaults.of(ScrollDefaults.NINE)!!.size, items().size)
            // six in view across the row
            assertEquals((v.width - v.paddingLeft - v.paddingRight) / 6f, items().first().width.toFloat(), 1f)
            h.start(InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_URI)
            assertEquals(texts(ScrollDefaults.URL), items().map { it.text.toString() })
            h.tap(items().first { it.text.toString() == ".com" })
            assertEquals(".com", h.field.text.toString())
            // a phone field changes no list: the letters 返回 leads to show the layout's own
            h.start(InputType.TYPE_CLASS_PHONE)
            h.tap(h.keyNamed("back"))
            assertTrue(h.texts().toString(), "q" in h.texts())
            assertEquals(texts(ScrollDefaults.NINE), items().map { it.text.toString() })
        } finally {
            h.close()
        }
    }

    @Test
    @Uat("ST-221", "ST-721")
    fun aTouchInTheColumnIsItsAloneAndTheSpaceStillMovesTheCursor() {
        File(dir, "uat-qwerty-scroll.xml").writeText(fixture("layouts/uat-qwerty-scroll.layout").readText())
        CustomKeyboards.forget("uat-qwerty-scroll")
        prefs.setImKeyboard(InputMethodCatalog.PINYIN, ImKeyboard.CUSTOM, CustomKeyboards.choice("uat-qwerty-scroll")!!.id)
        val h = KeyboardHarness()
        try {
            h.start()
            val column = KeyboardHarness.all(h.keyboard).filterIsInstance<HorizontalScrollView>().single { h.shown(it) && it.parent is BaseKeyboard }
            val box = h.box(column)
            h.api.calls.clear()
            // a slide along it scrolls it: no key pressed, no glide read
            h.drag(box, box.left + box.width() * 0.1f, box.exactCenterY())
            assertTrue(column.scrollX > 0)
            assertEquals(emptyList<String>(), h.api.calls.filter { it.startsWith("sendKey") || it.startsWith("commit") })
            assertEquals("", h.field.text.toString())
            val space = h.keyNamed("space")
            h.swipe(space, -space.width * 0.6f, 0f)
            assertTrue(h.sent().toString(), h.sent().isNotEmpty() && h.sent().all { "sym=${FcitxKeyMapping.FcitxKey_Left}," in it })
        } finally {
            h.close()
        }
    }

    @Test
    fun theNineKeysColumnOnAnotherKeyboardShowsNoSyllablesAndEnglishsOwnList() {
        val text = fixture("layouts/uat-qwerty-scroll.layout").readText()
            .replace("id=\"uat-qwerty-scroll\"", "id=\"my-side\"")
            .replace("kind=\"scroll\" list=\"nine\" direction=\"horizontal\" show=\"6\"", "kind=\"nine-side\"")
        File(dir, "my-side.xml").writeText(text)
        CustomKeyboards.forget("my-side")
        val mine = CustomKeyboards.choice("my-side")!!
        assertTrue(mine.drawn)
        prefs.setImKeyboard(InputMethodCatalog.PINYIN, ImKeyboard.CUSTOM, mine.id)
        prefs.setImKeyboard(InputMethodCatalog.ENGLISH, ImKeyboard.CUSTOM, mine.id)
        val h = KeyboardHarness()
        try {
            fun shown() = KeyboardHarness.all(h.keyboard).filterIsInstance<ScrollView>().single { h.shown(it) && it.parent is BaseKeyboard }
                .let { it.getChildAt(0) as ViewGroup }.children.filterIsInstance<TextView>().filter { it.isVisible }.map { it.text.toString() }.toList()
            fun texts(id: String) = ScrollDefaults.of(id)!!.map { (it as ScrollItem.Text).text }
            h.start()
            assertEquals(texts(ScrollDefaults.NINE), shown())
            // typing pinyin on letters: the nine keys' syllables are theirs alone
            h.emit(HostEvent.InputPanel(FormattedText(arrayOf("ni"), intArrayOf(0), 2), FormattedText.Empty, FormattedText.Empty))
            assertEquals(texts(ScrollDefaults.NINE), shown())
            h.emit(HostEvent.InputPanel(FormattedText.Empty, FormattedText.Empty, FormattedText.Empty))
            h.api.inputMethodEntryCached = KeyboardHarness.ENGLISH
            h.emit(HostEvent.InputMethodChanged(KeyboardHarness.ENGLISH))
            // the scene made for English, as drawing it would
            h.keys()
            assertEquals(texts(ScrollDefaults.NINE_ENGLISH), shown())
        } finally {
            h.close()
        }
    }

    @Test
    fun oneRefusedAsItIsReadDrawsItsBaseTheChoiceKept() {
        // a command its base's key lacks: let in by an older build, refused as read now
        val mine = own("my-qwerty") { swapped(it).replace("send=\"w\" shortcut=\"full/q\"", "send=\"lang\" shortcut=\"full/q\"") }!!
        assertFalse(mine.drawn)
        val app = TextKeyboard(context, TestThemes.PixelDark).wired()
        val drawn = TextKeyboard(context, TestThemes.PixelDark, custom = "${mine.id}@${mine.stamp}").wired()
        assertEquals(labelOf(app, "q"), labelOf(drawn, "q"))
        prefs.setImKeyboard(InputMethodCatalog.PINYIN, ImKeyboard.CUSTOM, mine.id)
        val chosen = prefs.imKeyboards()
        assertEquals(ImKeyboard.CUSTOM, chosen.of(InputMethodCatalog.PINYIN))
        assertEquals(ImKeyboard.FULL, RustImKeyboards.effective(InputMethodCatalog.PINYIN, ImKeyboard.CUSTOM, EngineState.shuangpinScheme, chosen.customOf(InputMethodCatalog.PINYIN)))
        assertEquals(ImKeyboards.Shown(ImKeyboards.Layout.TEXT), RustImKeyboards.shown(InputMethodCatalog.PINYIN, chosen, EngineState.shuangpinScheme))
    }

    private fun pinyinList(): ListPreference {
        val ctx = PlaceholderStrings(context)
        val screen = InputMethodSettings.create(PreferenceManager(ctx), InputMethodSettings.of(InputMethodCatalog.PINYIN)!!, mutableMapOf(), {}, open = {})
        return screen.findPreference(AppPrefs.PINYIN_KEYBOARD)!!
    }

    @Test
    fun theKeyboardsListAndTheSettingsOfferItAndSayWhereItIsGone() {
        val mine = own("my-k18", base = "k18")!!
        prefs.setImKeyboard(InputMethodCatalog.PINYIN, ImKeyboard.CUSTOM, mine.id)
        val (offered, current) = KeyboardPicker(context) { InputMethodCatalog.PINYIN }.offered()!!
        assertEquals(KeyboardPicker.Offered(ImKeyboard.CUSTOM, mine), offered.last())
        assertEquals(KeyboardPicker.Offered(ImKeyboard.CUSTOM, mine), current)
        val shown = RustImKeyboards.shown(InputMethodCatalog.PINYIN, prefs.imKeyboards(), EngineState.shuangpinScheme)
        assertEquals(ImKeyboards.Layout.PINYIN18, shown.layout)
        assertEquals(mine, shown.custom)
        // English cannot type on grouped keys
        assertTrue(KeyboardPicker(context) { InputMethodCatalog.ENGLISH }.offered()!!.first.none { it.layout != null })
        val list = pinyinList()
        assertEquals("Custom:my-k18", list.entryValues.last())
        assertEquals("Custom:my-k18", list.value)
        File(dir, "my-k18.xml").delete()
        CustomKeyboards.forget()
        val gone = prefs.imKeyboards()
        assertEquals("my-k18", gone.layoutOf(InputMethodCatalog.PINYIN))
        assertNull(gone.customOf(InputMethodCatalog.PINYIN))
        assertEquals(ImKeyboards.Shown(ImKeyboards.Layout.TEXT), RustImKeyboards.shown(InputMethodCatalog.PINYIN, gone, EngineState.shuangpinScheme))
        val after = pinyinList()
        assertEquals("Custom:my-k18", after.value)
        assertTrue(after.entries.last().toString(), after.entries.size == after.entryValues.size)
        // 全键盘 picked over it is stored: in the settings, and in ⋯ where 全键盘 is ticked in its place
        assertTrue(after.callChangeListener(PinyinKeyboard.Full.name))
        assertEquals(ImKeyboard.FULL, prefs.imKeyboards().of(InputMethodCatalog.PINYIN))
        prefs.setImKeyboard(InputMethodCatalog.PINYIN, ImKeyboard.CUSTOM, mine.id)
        val picker = KeyboardPicker(context) { InputMethodCatalog.PINYIN }
        val ticked = picker.offered()!!.second
        assertEquals(KeyboardPicker.Offered(ImKeyboard.FULL), ticked)
        picker.pick(ticked, ticked)
        assertEquals(ImKeyboard.FULL, prefs.imKeyboards().of(InputMethodCatalog.PINYIN))
    }

    // 双拼 under 乱序17 with a layout chosen under another scheme: ⋯ ticks 乱序17's own, and picking it keeps the layout
    @Test
    @Uat("SP-94")
    fun underLuan17ALayoutWaitingForAnotherSchemeIsKeptWhenLuan17IsPicked() {
        File(dir, "uat-luan17.xml").writeText(fixture("layouts/uat-luan17-1.0.layout").readText())
        CustomKeyboards.forget("uat-luan17")
        val luan17 = CustomKeyboards.choice("uat-luan17")!!
        val mine = own("my-qwerty")!!
        prefs.setImKeyboard(InputMethodCatalog.SHUANGPIN, ImKeyboard.CUSTOM, mine.id)
        prefs.keyboardLayoutsOffered.setValue("@1\nshuangpin my-qwerty uat-luan17")
        EngineState.shuangpinScheme = ShuangpinScheme.LUAN17
        val picker = KeyboardPicker(context) { InputMethodCatalog.SHUANGPIN }
        val (offered, current) = picker.offered()!!
        assertEquals(listOf(KeyboardPicker.Offered(ImKeyboard.FULL), KeyboardPicker.Offered(ImKeyboard.CUSTOM, luan17)), offered)
        assertEquals(KeyboardPicker.Offered(ImKeyboard.FULL), current)
        picker.pick(current, current)
        assertEquals(mine.id, prefs.imKeyboards().layoutOf(InputMethodCatalog.SHUANGPIN))
        // the user's 乱序17 picked, then 乱序17's own: that is stored over it
        picker.pick(offered[1], current)
        picker.pick(offered[0], picker.offered()!!.second)
        assertEquals(ImKeyboard.FULL, prefs.imKeyboards().of(InputMethodCatalog.SHUANGPIN))
    }

    @Test
    fun anImportedLayoutIsOfferedOnlyWhereTurnedOn() {
        val mine = own("my-qwerty")!!
        prefs.keyboardLayoutsOffered.setValue(OfferedLayouts.NONE.serialize())
        fun listed(im: String) = KeyboardPicker(context) { im }.offered()!!.first.mapNotNull { it.layout?.id }
        assertEquals(emptyList<String>(), listed(InputMethodCatalog.PINYIN))
        assertFalse("not in the settings' list either", "Custom:${mine.id}" in pinyinList().entryValues)
        prefs.setOfferedLayouts(prefs.offeredLayouts().with(InputMethodCatalog.PINYIN, mine.id))
        assertEquals(listOf(mine.id), listed(InputMethodCatalog.PINYIN))
        assertTrue("Custom:${mine.id}" in pinyinList().entryValues)
        assertEquals("on for pinyin only", emptyList<String>(), listed(InputMethodCatalog.ENGLISH))
        // choosing it is turning it on
        prefs.setImKeyboard(InputMethodCatalog.ENGLISH, ImKeyboard.CUSTOM, mine.id)
        prefs.setImKeyboard(InputMethodCatalog.ENGLISH, ImKeyboard.FULL)
        assertEquals(listOf(mine.id), listed(InputMethodCatalog.ENGLISH))
    }

    // a pref no layout may have (a backup's, edited by hand): its base drawn, nothing thrown (the fcitx thread asks too)
    @Test
    fun anIdNoLayoutMayHaveInAPrefDrawsTheBase() {
        val wubi = InputMethodCatalog.TABLES.keys.first { InputMethodCatalog.hasTableKeys(it) }
        for (bad in listOf("X/Y", "../x", "Upper", "a--b", "")) {
            prefs.pinyinKeyboard.setValue(PinyinKeyboard.Custom)
            prefs.shuangpinKeyboard.setValue(ShuangpinKeyboard.Custom)
            prefs.englishKeyboard.setValue(EnglishKeyboard.Custom)
            listOf(prefs.pinyinKeyboardLayout, prefs.shuangpinKeyboardLayout, prefs.englishKeyboardLayout, prefs.tableKeyboardLayout).forEach { it.setValue(bad) }
            assertNull(bad, CustomKeyboards.choice(bad))
            val chosen = prefs.imKeyboards()
            assertTrue(bad, chosen.customs.isEmpty())
            for (im in listOf(InputMethodCatalog.PINYIN, InputMethodCatalog.SHUANGPIN, InputMethodCatalog.ENGLISH, wubi)) {
                assertEquals("$bad $im", ImKeyboards.Shown(RustImKeyboards.layoutOf(im, chosen, EngineState.shuangpinScheme)), RustImKeyboards.shown(im, chosen, EngineState.shuangpinScheme))
                assertEquals("$bad $im", null, RustImKeyboards.shown(im, chosen, EngineState.shuangpinScheme).custom)
            }
            assertEquals(bad, ImKeyboards.Layout.TEXT, RustImKeyboards.layoutOf(InputMethodCatalog.PINYIN, chosen, EngineState.shuangpinScheme))
            assertEquals(bad, ImKeyboards.Layout.TEXT, RustImKeyboards.layoutOf(wubi, chosen, EngineState.shuangpinScheme))
        }
    }

    // refused here, grouped keys based on the full keyboard draw their own family's base, never the full keyboard with
    // dead group keys; theme styles and key data are the based-on board's, the key shape's defaults its family's
    @Test
    @Uat("ST-192")
    fun oneBasedOnABoardOfAnotherFamilyFallsBackToItsOwnFamilys() {
        val mine = own("my-k18", base = "k18") { it.replace("based-on=\"k18\"", "based-on=\"qwerty\"") }!!
        assertTrue(mine.drawn)
        assertEquals("k18", mine.basedOn)
        assertEquals(ImKeyboard.KEYS18, ImKeyboards.baseOf(mine))
        val drawn = SceneLayouts.custom(mine.id, mine.stamp)!!
        assertEquals("styles and marks of, styles of, drawn in its place", listOf("qwerty", "qwerty", "k18"), listOf(drawn.base, drawn.stylesOf, drawn.fallback))
        // 18 keys typed; the 11th group's corner is the 18 keys' `(`, not 14's `~`, on the keyboard and in the editor alike
        assertEquals(KeyboardVariant.Form.Grouped18, KeyboardVariants.of(drawn.form, "", ShuangpinScheme.ZIRANMA).form)
        val h = KeyId.of("g18/h")
        assertEquals("(", SceneBoard.resolver(drawn, InputMethodCatalog.PINYIN).defaultOf(h)?.first?.text)
        assertEquals("(", KeyCaps.resolver(context, mine.id)!!.defaultOf(h)?.first?.text)
        assertEquals("grouped", SceneLayouts.builtIn(context, drawn.fallback)!!.layout.family)
        // replaced by one of another family since made: not drawn by a stamp it no longer has
        File(dir, "my-k18.xml").writeText(BuiltInLayouts(context).text("qwerty")!!.replaceFirst("id=\"qwerty\"", "id=\"my-k18\""))
        assertNull(SceneLayouts.custom(mine.id, mine.stamp + "x"))
    }

    // the main thread waits for the engine once a layout: chosen, drawn and drawn again by one answer, its rows by another
    @Test
    fun aLayoutIsAskedOfTheEngineOnce() {
        own("mine")
        SceneLayouts.invalidate()
        CustomKeyboards.forget("mine")
        var asked = 0
        TouchLibrary.answerInTests = { asked++; true }
        try {
            val stamp = CustomKeyboards.choice("mine")!!.stamp
            assertEquals(1, asked)
            val drawn = SceneLayouts.custom("mine", stamp)!!
            assertSame(drawn, SceneLayouts.custom("mine", stamp))
            assertEquals(1, asked)
            val env = Env(1080.0, 720.0, 2.625, input = Input())
            assertEquals(4.0, drawn.rowUnits(env), 0.0)
            assertEquals(2, asked)
            // what the keys show changed: its rows are the same
            drawn.rowUnits(env.copy(texts = Texts(imeName = "双拼"), states = mapOf("shift" to setOf(KeyState.Shifted))))
            assertEquals(2, asked)
        } finally {
            TouchLibrary.answerInTests = null
        }
    }

    // a settings cap of the user's layout takes its base's theme styles, as SceneBoard does, not only its own id's
    @Test
    fun aCapOfTheUsersLayoutTakesTheStylesOfItsBaseAsTheKeyboardDoes() {
        phoneStorage()
        val pack = materialPack("based", "<style select=\"qwerty/q\" fill=\"#ff0000\"/>")
        val mine = own("my-qwerty")!!
        fun red(layout: String): Boolean {
            val cell = SceneKeyCell(context, pack).apply { board = KeyCaps.board(context, "full/q", layout) }
            cell.measure(View.MeasureSpec.makeMeasureSpec(CAP, View.MeasureSpec.EXACTLY), View.MeasureSpec.makeMeasureSpec(CAP, View.MeasureSpec.EXACTLY))
            cell.layout(0, 0, CAP, CAP)
            return cell.keyNode!!.ops(false).filterIsInstance<Op.Fill>().any { it.color.value == 0xFFFF0000.toInt() }
        }
        assertEquals("the app's qwerty, the user's on it", listOf(true, true), listOf(red("qwerty"), red(mine.id)))
    }

    @Test
    fun aNineKeysLayoutOfTheUsersShowsTheNineKeysSettings() {
        fun nineShown(im: String) = InputMethodSettings.of(im)!!.filterIsInstance<InputMethodSettings.Section>()
            .single { it.title == R.string.keyboard_nine }.shown(emptyMap())
        assertFalse(nineShown(InputMethodCatalog.PINYIN))
        assertFalse(nineShown(InputMethodCatalog.ENGLISH))
        val mine = own("my-nine", base = "nine")!!
        prefs.setImKeyboard(InputMethodCatalog.PINYIN, ImKeyboard.CUSTOM, mine.id)
        prefs.setImKeyboard(InputMethodCatalog.ENGLISH, ImKeyboard.CUSTOM, mine.id)
        assertTrue(nineShown(InputMethodCatalog.PINYIN))
        assertTrue(nineShown(InputMethodCatalog.ENGLISH))
        val letters = own("my-qwerty")!!
        prefs.setImKeyboard(InputMethodCatalog.PINYIN, ImKeyboard.CUSTOM, letters.id)
        assertFalse(nineShown(InputMethodCatalog.PINYIN))
    }

    // an input start asks the layouts as last listed: no file read for it
    @Test
    fun anInputStartAsksTheLayoutsAsLastListed() {
        assertTrue("五笔's own four", KeyboardPicker(context) { InputMethodCatalog.WUBI }.offers())
        // 双拼 under 乱序17, whose keyboard is one: the user's alone
        EngineState.shuangpinScheme = ShuangpinScheme.LUAN17
        val picker = KeyboardPicker(context) { InputMethodCatalog.SHUANGPIN }
        File(dir, "uat-luan17.xml").writeText(fixture("layouts/uat-luan17-1.0.layout").readText())
        CustomKeyboards.forget("uat-luan17")
        // listed off the main thread; an earlier test's listing drained first, so none lands late
        CustomKeyboards.awaitListed()
        CustomKeyboards.relist()
        CustomKeyboards.awaitListed()
        prefs.setOfferedLayouts(OfferedLayouts.NONE)
        assertFalse("listed but not turned on for 双拼", picker.offers())
        prefs.setOfferedLayouts(prefs.offeredLayouts().with(InputMethodCatalog.SHUANGPIN, "uat-luan17"))
        assertTrue(picker.offers())
        File(dir, "uat-luan17.xml").delete()
        assertTrue("as last listed", picker.offers())
        // the main thread's own listing (⋯ opened) is not what an input start asks
        assertTrue(CustomKeyboards.all().isEmpty())
        assertTrue("the main thread's listing not kept", picker.offers())
        CustomKeyboards.changed(dir)
        CustomKeyboards.awaitListed()
        assertFalse(picker.offers())
        assertNull(picker.offered())
    }

    @Test
    fun deletedWhileInUseEachInputMethodGoesBackToItsBase() {
        val mine = own("my-k18", base = "k18")!!
        prefs.setImKeyboard(InputMethodCatalog.PINYIN, ImKeyboard.CUSTOM, mine.id)
        prefs.setImKeyboard(InputMethodCatalog.SHUANGPIN, ImKeyboard.CUSTOM, mine.id)
        val after = RustImKeyboards.afterDelete(prefs.imKeyboards(), mine.id, mine, EngineState.shuangpinScheme)
        assertEquals(mapOf(InputMethodCatalog.PINYIN to ImKeyboard.KEYS18, InputMethodCatalog.SHUANGPIN to ImKeyboard.KEYS18), after)
        // as 删除 does: the file, then each one's preference
        File(dir, "my-k18.xml").delete()
        CustomKeyboards.forget(mine.id)
        after.forEach { (slot, k) -> prefs.setImKeyboard(slot, k) }
        val chosen = prefs.imKeyboards()
        assertEquals(ImKeyboard.KEYS18, chosen.of(InputMethodCatalog.PINYIN))
        assertEquals(ImKeyboard.KEYS18, chosen.of(InputMethodCatalog.SHUANGPIN))
        assertTrue(RustImKeyboards.usedBy(chosen, mine.id).isEmpty())
    }

    // the bubble over a key of two rows is over its first row (KeyNode.head), for both previews
    @Test
    fun aKeyOfTwoRowsBubblesOverItsFirstRow() {
        for (mark in listOf("", " mark=\"false\"")) {
            SceneBoard.forgetScenes()
            val mine = own("my-tall") { t ->
                t.replace("<key id=\"p\" label=\"{case:p}\" send=\"p\"", "<key id=\"p\" label=\"{case:p}\" send=\"p\" rows=\"2\"$mark")
            }
            assertNotNull(mine)
            assertTrue(mine!!.drawn)
            val keyboard = TextKeyboard(context, TestThemes.PixelDark, custom = "${mine.id}@${mine.stamp}").wired()
            val previews = ArrayList<PopupAction.PreviewAction>()
            keyboard.popupActionListener = PopupActionListener { (it as? PopupAction.PreviewAction)?.let(previews::add) }
            val p = keyboard.shownKeys().filterIsInstance<SceneShownKey>().single { it.id == "p" }
            val node = p.node
            assertTrue(mark, node.head.bottom < node.bounds.bottom)
            val x = p.canvas.left + node.anchor.x.toFloat()
            val y = p.canvas.top + (node.head.top + node.head.bottom).toFloat() / 2
            MotionEvent.obtain(1_000L, 1_000L, MotionEvent.ACTION_DOWN, x, y, 0).also { keyboard.dispatchTouchEvent(it) }.recycle()
            MotionEvent.obtain(1_000L, 1_010L, MotionEvent.ACTION_UP, x, y, 0).also { keyboard.dispatchTouchEvent(it) }.recycle()
            val at = IntArray(2).also(p.canvas::getLocationInWindow)
            val bubble = previews.single().bounds
            assertEquals(mark, at[1] + node.head.bottom.roundToInt(), bubble.bottom)
            assertEquals(mark, at[1] + node.head.top.roundToInt(), bubble.top)
        }
    }

    private fun quick(h: KeyboardHarness, on: Boolean) {
        val aux = if (on) FormattedText(arrayOf("快速输入: "), intArrayOf(0), -1) else FormattedText.Empty
        h.emit(HostEvent.InputPanel(FormattedText.Empty, aux, FormattedText.Empty, quickPhrase = on))
    }

    /** 快速输入 types letters: over [im]'s own board, the app's or the user's [file] made from it, the full keyboard stands in. */
    private fun quickInputStandsIn(file: String, im: String, own: ImKeyboard?, mark: String) {
        val text = fixture("layouts/$file-1.0.layout").readText()
        for (custom in listOf(false, true)) {
            File(dir, "$file.xml").writeText(text)
            CustomKeyboards.forget(file)
            if (custom) prefs.setImKeyboard(im, ImKeyboard.CUSTOM, file) else own?.let { prefs.setImKeyboard(im, it) }
            val h = KeyboardHarness(im = KeyboardHarness.PINYIN.copy(uniqueName = im))
            try {
                h.start()
                assertTrue("custom $custom: ${h.texts()}", mark in h.texts())
                quick(h, true)
                assertTrue("custom $custom, in quick input: ${h.texts()}", "q" in h.texts() && mark !in h.texts())
                quick(h, false)
                assertTrue("custom $custom, after: ${h.texts()}", mark in h.texts())
            } finally {
                h.close()
            }
        }
    }

    @Test
    fun quickInputOverALuan17LayoutOfTheUsersShowsTheFullKeyboard() {
        EngineState.shuangpinScheme = ShuangpinScheme.LUAN17
        quickInputStandsIn("uat-luan17", InputMethodCatalog.SHUANGPIN, null, "Sh")
    }

    @Test
    fun quickInputOverAZhuyinLayoutOfTheUsersShowsTheFullKeyboard() {
        quickInputStandsIn("uat-zhuyin", InputMethodCatalog.PINYIN, ImKeyboard.ZHUYIN_FULL, "ㄅ")
    }

    private companion object {
        const val CAP = 120
    }
}
