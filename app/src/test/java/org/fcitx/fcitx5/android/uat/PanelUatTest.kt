/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.text.InputType
import android.view.View
import android.widget.TextView
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.FcitxKeyMapping
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.core.KeyStates
import org.fcitx.fcitx5.android.data.RecentlyUsed
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.assertRows
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.scene.keys.KeyId
import org.fcitx.fcitx5.android.input.SceneShownKey
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneKeyCell
import org.fcitx.fcitx5.android.input.picker.EmojiSearchUi
import org.fcitx.fcitx5.android.input.popup.EmojiModifier
import org.fcitx.fcitx5.android.input.picker.PickerData
import org.fcitx.fcitx5.android.input.keyboard.canvas.PopupSceneView
import org.fcitx.fcitx5.android.input.picker.PickerGridView
import org.fcitx.fcitx5.android.input.picker.PickerLayout
import org.fcitx.fcitx5.android.input.picker.PickerSideUi
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class PanelUatTest {

    @get:Rule
    val prefs = PrefsRule()

    private val h = KeyboardHarness()

    @After
    fun close() {
        h.close()
        AppPrefs.getInstance().internal.symbolPanelLocked.setValue(false)
        // kept in the preferences, which outlive the test
        FcitxApplication.getInstance().directBootAwareContext
            .getSharedPreferences(RecentlyUsed.PREFERENCE_NAME, android.content.Context.MODE_PRIVATE).edit().clear().commit()
    }

    private fun categories(): List<String> = KeyboardHarness.all(KeyboardHarness.find<PickerSideUi>(h.inputView)!!)
        .filterIsInstance<TextView>().filter { h.shown(it) }.map { it.text.toString() }.toList()

    // the grid binds only the rows on screen: scrolled down a row at a time till the key is among them
    private fun scrolledTo(label: String): View {
        val grid = KeyboardHarness.find<PickerGridView>(h.inputView)!!
        repeat(30) {
            KeyboardHarness.cells(grid).firstOrNull { KeyboardHarness.cellText(it) == label }?.let { return it }
            grid.scrollBy(0, grid.height / 3)
            h.relayout()
        }
        error("no $label in the grid")
    }

    @Test
    @Uat("PAN-21")
    fun aSymbolHeldShowsItsBubble() {
        h.start()
        h.tap(h.key("符"))
        val first = KeyboardHarness.all(KeyboardHarness.find<PickerGridView>(h.inputView)!!)
            .filterIsInstance<SceneKeyCell>().first { h.shown(it) }
        val symbol = first.keyNode?.label.orEmpty()
        val finger = h.finger(first, h.at(first))
        h.after(AppPrefs.getInstance().keyboard.longPressDelay.getValue() + 100L)
        assertTrue(KeyboardHarness.all(h.inputView).any { it is PopupSceneView && h.shown(it) })
        finger.up(h.at(first))
        h.idle()
        assertEquals(symbol, h.field.text.toString())
    }

    @Test
    @Uat("PAN-04")
    fun symbolPanelTypesAndCloses() {
        h.start()
        h.tap(h.key("符"))
        val all = listOf("Common", "Chinese", "ASCII", "URL", "Brackets", "Arrows", "Math", "Numbering", "Shapes", "Full width", "Pinyin")
        assertEquals(all, categories())
        h.captureBoard("PanelUatTest/symbols")
        h.tap(KeyboardHarness.all(h.inputView).filterIsInstance<TextView>().first { h.shown(it) && it.text == "Chinese" })
        h.tap(scrolledTo("《"))
        assertEquals("《》", h.field.text.toString())
        assertTrue(h.texts().toString(), "q" in h.texts())
        h.tap(h.key("符"))
        assertEquals(listOf("Recent") + all, categories())
    }

    @Test
    @Uat("PAN-09")
    fun emojiPanelTabsAndTyping() {
        h.start()
        h.tap(h.described(h.service.getString(R.string.a11y_key_emoji)))
        val tabs = KeyboardHarness.find<PickerLayout>(h.inputView)!!.tabsUi.root
        val groups = PickerData.Emoji.map { h.service.getString(it.first.name) }
        assertEquals(9, groups.size)
        assertEquals(1 + groups.size, tabs.childCount)
        h.capture("PanelUatTest/emoji")
        h.tap(tabs.getChildAt(3))
        h.tap(scrolledTo("🐱"))
        assertEquals("🐱", h.field.text.toString())
        h.capture("PanelUatTest/emoji_nature")
    }

    private fun shown() = h.field.text.toString().let { t -> t.substring(0, h.field.selectionStart) + "|" + t.substring(h.field.selectionStart) }

    private fun picked(symbol: String) {
        h.tap(h.key("符"))
        h.tap(textView("Chinese"))
        h.tap(scrolledTo(symbol))
    }

    // fcitx hands Backspace back with nothing typed (the fake simulates no input): the service deletes
    private fun backspace() {
        h.tap(h.keyWithId(R.id.button_backspace)!!)
        h.emit(HostEvent.Key(FcitxKeyMapping.FcitxKey_BackSpace, KeyStates.Virtual.states.toInt(), 0, false, 0))
    }

    @Test
    @Uat("PAN-30")
    fun aBracketFromThePanelGoesInPairedAndBackspaceTakesBoth() {
        h.start()
        picked("《")
        assertEquals("《|》", shown())
        backspace()
        assertEquals("|", shown())
    }

    @Test
    @Uat("PAN-31")
    fun theClosingOneFromThePanelStepsOverTheOnePutIn() {
        h.start()
        picked("「")
        assertEquals("「|」", shown())
        picked("」")
        assertEquals("「」|", shown())
    }

    @Test
    @Uat("PAN-32")
    fun inAPhoneNumbersFieldThePadsBracketsAreAlone() {
        // a dialler formats the number as it is typed: a bracket put in for it would be in its way
        h.start(InputType.TYPE_CLASS_PHONE)
        h.tap(columnItem("("))
        assertEquals("(|", shown())
        h.tap(columnItem(")"))
        assertEquals("()|", shown())
    }

    private fun columnItem(text: String): TextView = KeyboardHarness.all(h.keyboard).filterIsInstance<android.widget.ScrollView>().first { h.shown(it) }
        .let { KeyboardHarness.all(it) }.filterIsInstance<TextView>().first { it.text.toString() == text }

    @Test
    @Uat("PAN-34")
    fun inAnAddressTheKeysClosingOneStepsOverThePanels() {
        prefs.setList("full/p", listOf(")"))
        h.start(InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_URI)
        h.tap(h.key("符"))
        h.tap(textView("ASCII"))
        h.tap(scrolledTo("("))
        assertEquals("(|)", shown())
        val p = h.keys().filterIsInstance<SceneShownKey>()
            .first { it.node.copy == 0 && it.node.shortcut?.let { s -> KeyId.of(s).name } == "full/p" }
        h.longPress(p, pick = ")")
        h.idle()
        assertEquals("()|", shown())
    }

    @Test
    @Uat("PAN-33")
    fun offOrInAPasswordThePanelsBracketIsAlone() {
        val keyboard = AppPrefs.getInstance().keyboard
        prefs.set(keyboard.autoPairs, false)
        h.start()
        picked("《")
        assertEquals("《|", shown())
        prefs.set(keyboard.autoPairs, true)
        h.start(InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD)
        picked("《")
        assertEquals("《|", shown())
    }

    private fun textView(text: String) =
        KeyboardHarness.all(h.inputView).filterIsInstance<TextView>().first { h.shown(it) && it.text.toString() == text }

    private fun letters() = "q" in h.texts() && "m" in h.texts()

    private fun back() = h.service.getString(R.string.picker_back)

    @Test
    @Uat("KB-92")
    fun everyWayBackSaysBack() = assertRows(
        listOf<Pair<String, () -> Any>>(
            "a number field's pad" to { h.start(InputType.TYPE_CLASS_NUMBER) },
            "a phone field's pad" to { h.start(InputType.TYPE_CLASS_PHONE) },
            "the 123 key's pad" to { h.start(); h.tap(h.key("123")) },
            "the emoji panel" to { h.start(); h.tap(h.described(h.service.getString(R.string.a11y_key_emoji))) },
            "the emoticon panel" to { h.start(); h.tap(h.described(h.service.getString(R.string.a11y_key_emoji))); h.tap(h.key(":-)")) },
            "the symbol panel, which said it already" to { h.start(); h.tap(h.key("符")) },
        ),
        { (where, _) -> where },
    ) { (_, open) ->
        // the keyboard opened anew each time: the 123 key's pad would be kept for the next field
        h.hide()
        open()
        assertEquals(back(), h.keyNamed("back").label)
        assertFalse(h.texts().toString(), "ABC" in h.texts())
    }

    @Test
    @Uat("PAN-02")
    fun numberAndPhoneFieldsOpenTheNumberPad() {
        for (type in listOf(InputType.TYPE_CLASS_NUMBER, InputType.TYPE_CLASS_PHONE)) {
            h.start(type)
            val keys = h.texts()
            assertTrue("$type: $keys", "5" in keys && back() in keys && "q" !in keys)
        }
    }

    @Test
    @Uat("PAN-03")
    fun numberPadSymbolsKeyOpensThePanel() {
        h.start()
        h.tap(h.key("123"))
        h.tap(h.key("符"))
        assertTrue(categories().toString(), "Common" in categories())
    }

    private fun shownCategory(of: KeyboardHarness = h): String = KeyboardHarness.all(KeyboardHarness.find<PickerSideUi>(of.inputView)!!)
        .filterIsInstance<TextView>().single { of.shown(it) && it.typeface?.isBold == true }.text.toString()

    // till a category is picked the panel opens on 最近 once a symbol was used, else on 常用; once one is, on the last
    @Test
    @Uat("PAN-29")
    fun thePanelOpensOnTheRecentlyUsedTillACategoryIsPicked() {
        h.start()
        h.tap(h.key("符"))
        assertEquals("Common", shownCategory())
        h.tap(scrolledTo("？"))
        h.tap(h.key("符"))
        assertEquals("nothing picked, a symbol used", "Recent", shownCategory())
        h.tap(textView("Arrows"))
        h.tap(scrolledTo("→"))
        h.tap(h.key("符"))
        assertEquals("picked, then reopened", "Arrows", shownCategory())
    }

    // the pick kept across a restart; one kept that is no longer a category as none picked
    @Test
    @Uat("PAN-29")
    fun theCategoryPickedIsKeptForTheNextStart() {
        val kept = AppPrefs.getInstance().internal.symbolPanelCategory
        h.start()
        h.tap(h.key("符"))
        h.tap(scrolledTo("？"))
        h.tap(h.key("符"))
        assertEquals("opened on the recently used, not picked: nothing kept", "", kept.getValue())
        h.tap(textView("Arrows"))
        h.tap(scrolledTo("→"))
        assertEquals("arrows", kept.getValue())
        h.close()
        KeyboardHarness().use { again ->
            again.start()
            again.tap(again.key("符"))
            assertEquals("the next start: the one picked", "Arrows", shownCategory(again))
        }
        prefs.set(kept, "gone")
        KeyboardHarness().use { again ->
            again.start()
            again.tap(again.key("符"))
            assertEquals("kept, but no such category: as none picked, a symbol used", "Recent", shownCategory(again))
        }
    }

    @Test
    @Uat("PAN-05")
    fun lockedPanelStaysForSeveral() {
        h.start()
        h.tap(h.key("符"))
        h.tap(h.describedKey(h.service.getString(R.string.picker_lock)))
        h.tap(textView("Arrows"))
        for (s in listOf("→", "←", "↑")) h.tap(scrolledTo(s))
        assertEquals("→←↑", h.field.text.toString())
        assertTrue(categories().toString(), "Arrows" in categories())
    }

    @Test
    @Uat("PAN-07")
    fun recentHasTheLastSymbolFirst() {
        h.start()
        h.tap(h.key("符"))
        h.tap(textView("Shapes"))
        h.tap(scrolledTo("★"))
        h.tap(h.key("符"))
        h.tap(textView("Recent"))
        val grid = KeyboardHarness.find<PickerGridView>(h.inputView)!!
        val first = KeyboardHarness.cells(grid).first { h.shown(it) && KeyboardHarness.cellText(it).isNotEmpty() }
        assertEquals("★", KeyboardHarness.cellText(first))
    }

    // a piece goes in whole, is kept whole in 最近, and goes a character at a time
    @Test
    @Uat("PAN-61")
    fun anAddressPieceGoesInWholeAndIsKeptWhole() {
        h.start()
        h.tap(h.key("符"))
        h.tap(textView("URL"))
        val kept = AppPrefs.getInstance().internal.symbolPanelCategory
        assertEquals("url", kept.getValue())
        h.tap(scrolledTo("www."))
        assertEquals("www.", h.field.text.toString())
        assertTrue("back on the letters", "q" in h.texts())
        h.tap(h.key("符"))
        assertEquals("URL", shownCategory())
        h.tap(h.describedKey(h.service.getString(R.string.picker_lock)))
        h.tap(scrolledTo(".com"))
        h.tap(textView("Recent"))
        val recent = KeyboardHarness.cells(KeyboardHarness.find<PickerGridView>(h.inputView)!!).filter { h.shown(it) }
            .sortedBy { h.box(it).left }.map { KeyboardHarness.cellText(it) }.toList()
        assertEquals(listOf(".com", "www."), recent)
        h.tap(scrolledTo("www."))
        assertEquals("www..comwww.", h.field.text.toString())
        backspace()
        assertEquals("www..comwww", h.field.text.toString())
    }

    @Test
    @Uat("PAN-08")
    fun panelsNumbersKeyAndBack() {
        h.start()
        h.tap(h.key("符"))
        h.tap(h.key("123"))
        assertTrue(h.texts().toString(), "=" in h.texts())
        h.tap(h.key(back()))
        h.tap(h.key("符"))
        h.tap(h.key(h.service.getString(R.string.picker_back)))
        assertTrue(h.texts().toString(), letters())
    }

    @Test
    @Uat("PAN-10")
    fun theDefaultSkinTone() {
        val tone = AppPrefs.getInstance().symbols.defaultEmojiSkinTone
        tone.setValue(EmojiModifier.SkinTone.Type_3)
        try {
            h.start()
            h.tap(h.described(h.service.getString(R.string.a11y_key_emoji)))
            val tabs = KeyboardHarness.find<PickerLayout>(h.inputView)!!.tabsUi.root
            h.tap(tabs.getChildAt(2))
            h.tap(scrolledTo("👍🏼"))
            assertEquals("👍🏼", h.field.text.toString())
        } finally {
            tone.setValue(tone.defaultValue)
        }
    }

    @Test
    @Uat("PAN-11")
    fun emojiPanelBackToLetters() {
        h.start()
        h.tap(h.described(h.service.getString(R.string.a11y_key_emoji)))
        h.tap(h.key(back()))
        assertTrue(h.texts().toString(), letters())
    }

    @Test
    @Uat("PAN-12")
    fun emojiSearchByPinyin() {
        h.start()
        h.tap(h.described(h.service.getString(R.string.a11y_key_emoji)))
        h.tap(h.describedKey(h.service.getString(R.string.emoji_search)))
        for (c in "xiao") h.tap(h.key(c.toString()))
        val row = { KeyboardHarness.find<EmojiSearchUi>(h.inputView)!!.let { ui -> h.texts(ui) } }
        assertTrue(row().toString(), "😄" in row())
        h.captureBoard("PanelUatTest/emoji_search_xiao")
        val search = KeyboardHarness.find<EmojiSearchUi>(h.inputView)!!
        val backspace = h.keys(search).first { it.description == "Backspace" }
        repeat(4) { h.tap(backspace) }
        for (c in "dz") h.tap(h.key(c.toString()))
        assertTrue(row().toString(), "👍" in row())
        h.tap(KeyboardHarness.all(search).filterIsInstance<TextView>().first { it.text.toString() == "👍" && it.hasOnClickListeners() })
        assertEquals("👍", h.field.text.toString())
        h.tap(h.keys(search).first { it.label == back() })
        val tabs = KeyboardHarness.find<PickerLayout>(h.inputView)!!.tabsUi.root
        h.tap(tabs.getChildAt(0))
        val grid = KeyboardHarness.find<PickerGridView>(h.inputView)!!
        val first = KeyboardHarness.cells(grid).first { h.shown(it) && KeyboardHarness.cellText(it).isNotEmpty() }
        assertEquals("👍", KeyboardHarness.cellText(first))
    }

    @Test
    @Uat("PAN-14")
    fun numberPadSpaceSlidesTheCursor() {
        h.start()
        h.field.setText("一段长长的文字在这里")
        h.field.setSelection(h.field.length())
        h.idle()
        h.tap(h.key("123"))
        val space = h.describedKey("Space")
        h.api.calls.clear()
        h.swipe(space, -space.width * 0.8f, 0f)
        val keys = h.api.calls.filter { it.startsWith("sendKey") && "up=false" in it }
        assertTrue(keys.toString(), keys.isNotEmpty() && keys.all { "sym=${FcitxKeyMapping.FcitxKey_Left}," in it })
        assertEquals("一段长长的文字在这里", h.field.text.toString())
        h.tap(h.key("1"))
        assertTrue(h.api.calls.last { it.startsWith("sendKey") && "up=false" in it }.contains("sym=${FcitxKeyMapping.FcitxKey_KP_1},"))
    }

    @Test
    @Uat("PAN-15")
    fun ownFieldsKeepNoRecentEmoji() {
        h.start(packageName = h.service.packageName)
        val open = { h.tap(h.described(h.service.getString(R.string.a11y_key_emoji))) }
        val nature = { h.tap(KeyboardHarness.find<PickerLayout>(h.inputView)!!.tabsUi.root.getChildAt(3)) }
        fun recent(): List<String> {
            h.tap(KeyboardHarness.find<PickerLayout>(h.inputView)!!.tabsUi.root.getChildAt(0))
            val grid = KeyboardHarness.find<PickerGridView>(h.inputView)!!
            return KeyboardHarness.cells(grid).filter { h.shown(it) }.map(KeyboardHarness::cellText).toList()
        }
        open(); nature(); h.tap(scrolledTo("🐱"))
        h.tap(h.key(back()))
        h.start()
        open()
        assertFalse(recent().toString(), "🐱" in recent())
        nature(); h.tap(scrolledTo("🐱"))
        h.tap(h.key(back()))
        open()
        assertEquals("🐱", recent().first { it.isNotEmpty() })
    }
}
