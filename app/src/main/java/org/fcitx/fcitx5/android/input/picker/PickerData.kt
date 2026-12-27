/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2025 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.picker

import androidx.annotation.StringRes
import androidx.annotation.VisibleForTesting
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.rs.RustEmojiWords
import org.fcitx.fcitx5.android.utils.appContext
import timber.log.Timber
import java.io.IOException

object PickerData {

    /** [id]: the symbol panel's pick kept by it across restarts, never changed once released (a label changes, a resource's name is shrunk away) */
    data class Category(
        val label: String = "",
        val icon: Int = 0,
        @StringRes val name: Int = 0,
        @StringRes val short: Int = 0,
        val id: String = ""
    )

    val RecentlyUsedCategory = Category("⟳", R.drawable.ic_baseline_access_time_24, R.string.picker_recent, R.string.picker_short_recent, id = "recent")

    val Symbol: List<Pair<Category, Array<String>>> = listOf(
        // the picker opens here
        Category("，。", R.drawable.symbol_common, R.string.picker_common, id = "common") to arrayOf(
            "，", "。", "？", "！", "、", "：", "；", "……", "——", "·",
            "“", "”", "‘", "’", "（", "）", "《", "》", "【", "】",
            "～", "@", "#", "%", "&", "*", "+", "-", "=", "/",
            ",", ".", "?", "!", ":", ";", "\"", "'", "(", ")",
            "_", "\\", "|", "<", ">", "[", "]", "{", "}", "^",
            "$", "¥", "€", "£", "°", "℃", "×", "÷", "√", "±"
        ),
        Category("中", 0, R.string.picker_chinese, R.string.picker_short_chinese, id = "chinese") to arrayOf(
            "，", "。", "？", "！", "、", "：", "；", "……", "——", "·",
            "“", "”", "‘", "’", "（", "）", "《", "》", "〈", "〉",
            "【", "】", "「", "」", "『", "』", "〔", "〕", "〖", "〗",
            "～", "—", "－", "﹏", "＿", "￥", "＃", "％", "＆", "＊",
            "＠", "｜", "／", "＼", "々", "〃", "〇", "※", "§", "№"
        ),
        // no digits (the keyboard's row and the number pad have them)
        Category("!?#", R.drawable.symbol_ascii, R.string.picker_ascii, R.string.picker_short_ascii, id = "ascii") to arrayOf(
            "!", "@", "#", "$", "%", "^", "&", "*", "(", ")",
            ",", ".", "'", "\"", "=", "_", "`", ":", ";", "?",
            "~", "|", "+", "-", "\\", "/", "[", "]", "{", "}",
            "<", ">", "“", "”", "·", "‘", "’", "¡", "¿", "¥",
            "€", "£", "¢", "©", "®", "℗", "™", "℠",
            "°", "§", "№", "†", "‡", "‥", "…", "‰", "※", "‾",
            "⁄", "‼", "⁇", "⁈", "⁉", "√", "π", "±", "×", "÷",
            "¶", "∆", "¤", "µ", "‹", "›", "«", "»"
        ),
        // whole pieces, then an address's marks; in this order its rows fill, the long ones two cells wide
        Category("://", 0, R.string.picker_url, id = "url") to arrayOf(
            "www.", "https://", "http://", ".com", ".cn", ".com.cn", ".net", ".org", ".edu.cn", ".gov.cn",
            ".io", ".ai", ".app", ".dev", ".cc", ".top", ".me", ".tv", ".xyz", ".html",
            "@qq.com", "@163.com", "@gmail.com", "@outlook.com",
            "/", ".", ":", "-", "_", "~", "?", "&", "=", "#", "%", "@", "+"
        ),
        Category("( )", R.drawable.symbol_bracket, R.string.picker_brackets, id = "brackets") to arrayOf(
            "(", ")", "[", "]", "{", "}", "（", "）", "［", "］",
            "｛", "｝", "❨", "❩", "❲", "❳", "❴", "❵", "‘", "’",
            "“", "”", "❛", "❜", "❝", "❞", "<", ">",
            "〈", "〉", "《", "》", "〔", "〕", "【", "】", "〘", "〙",
            "「", "」", "『", "』", "︵", "︶", "︷", "︸", "︹", "︺",
            "︻", "︼", "︽", "︾", "︿", "﹀", "﹁", "﹂",
        ),
        Category("⇄", R.drawable.symbol_arrow, R.string.picker_arrows, id = "arrows") to arrayOf(
            "←", "↑", "→", "↓", "↔", "↕", "↖", "↗", "↘", "↙",
            "↚", "↛", "↜", "↝", "↞", "↟", "↠", "↡", "↢", "↣",
            "↤", "↥", "↦", "↧", "↨", "↩", "↪", "↫",
            "↬", "↭", "↮", "↯", "↰", "↱", "↲", "↳", "↴", "↵",
            "↶", "↷", "↸", "↹", "↺", "↻", "↼", "↽", "↾", "↿",
            "⇀", "⇁", "⇂", "⇃", "⇄", "⇅", "⇆", "⇇",
            "⇈", "⇉", "⇊", "⇋", "⇌", "⇍", "⇎", "⇏", "⇐", "⇑",
            "⇒", "⇓", "⇔", "⇕", "⇖", "⇗", "⇘", "⇙", "⇚", "⇛",
            "⇜", "⇝", "⇞", "⇟", "⇠", "⇡", "⇢", "⇣"
        ),
        Category("±", R.drawable.symbol_math, R.string.picker_math, R.string.picker_short_math, id = "math") to arrayOf(
            "+", "-", "×", "÷", "±", "∓", "=", "≠", "∼", "≅",
            "<", ">", "≤", "≥", "√", "∛", "≈", "≡", "⁺", "⁻",
            "⊕", "⊗", "%", "‰", "∀", "∂", "∃", "∅",
            "∆", "∇", "∈", "∉", "∋", "∌", "∏", "∑", "ℵ", "∝",
            "∞", "∟", "∠", "∧", "∨", "∣", "∥", "∩", "∪", "∫",
            "∬", "∮", "∴", "∵", "∶", "∷", "⊂", "⊃",
            "⊄", "⊅", "⊆", "⊇", "∪", "∩", "ⁿ", "α", "β", "γ",
            "δ", "ε", "ζ", "η", "θ", "ι", "κ", "λ", "μ", "ν",
            "ξ", "ο", "π", "ρ", "ς", "σ", "τ", "υ",
            "φ", "χ", "ψ", "ω", "Α", "Β", "Γ", "Δ", "Ε", "Ζ",
            "Η", "Θ", "Ι", "Κ", "Λ", "Μ", "Ν", "Ξ", "Ο", "Π",
            "Ρ", "Σ", "Τ", "Υ", "Φ", "Χ", "Ψ", "Ω",
        ),
        Category("①", R.drawable.symbol_ordinal, R.string.picker_ordinals, id = "ordinals") to arrayOf(
            "①", "②", "③", "④", "⑤", "⑥", "⑦", "⑧", "⑨", "⑩",
            "⑴", "⑵", "⑶", "⑷", "⑸", "⑹", "⑺", "⑻", "⑼", "⑽",
            "❶", "❷", "❸", "❹", "❺", "❻", "❼", "❽",
            "❾", "❿", "㈠", "㈡", "㈢", "㈣", "㈤", "㈥", "㈦", "㈧",
            "㈨", "㈩", "Ⅰ", "Ⅱ", "Ⅲ", "Ⅳ", "Ⅴ", "Ⅵ", "Ⅶ", "Ⅷ",
            "Ⅸ", "Ⅹ", "Ⅺ", "Ⅻ", "Ⅼ", "Ⅽ", "Ⅾ", "Ⅿ",
            "ⅰ", "ⅱ", "ⅲ", "ⅳ", "ⅴ", "ⅵ", "ⅶ", "ⅷ", "ⅸ", "ⅹ",
            "ⅺ", "ⅻ", "ⅼ", "ⅽ", "ⅾ", "ⅿ", "¹", "²", "³", "⁴",
            "₁", "₂", "₃", "₄", "½", "⅓", "⅔", "㊣"
        ),
        Category("◇", R.drawable.symbol_other, R.string.picker_shapes, id = "shapes") to arrayOf(
            "⚫", "⚪", "●", "○", "■", "□", "⬛", "⬜", "★", "☆",
            "◆", "◇", "▲", "△", "▶", "▷", "▼", "▽", "◀", "◁",
            "◐", "◑", "♀", "♂", "♤", "♡", "♧", "♢",
            "♠", "♥", "♣", "♦", "•", "❖", "✓", "✔", "✕", "✖",
            "✗", "✘", "✙", "✚", "✛", "✜", "✝", "✞", "✟", "✠",
            "✡", "✢", "✣", "✤", "✥", "✦", "✧", "✨",
            "✩", "✪", "✫", "✬", "✭", "✮", "✯", "✰", "✱", "✲",
            "✳", "✴", "✵", "✶", "✷", "✸", "✹", "✺", "✻", "✼",
            "✽", "✾", "✿", "❀", "❁", "❂", "❃", "❄",
            "❅", "❆", "❇", "❈", "❉", "❊", "❋", "❌", "❍", "❎",
            "❏", "❐", "❑", "❒", "◈", "◉", "◊", "○", "◢", "◣",
            "◤", "◥", "❢", "❣", "❤", "❥", "❦", "❧"
        ),
        Category("[全]", R.drawable.symbol_fullwidth, R.string.picker_fullwidth, id = "fullwidth") to arrayOf(
            "１", "２", "３", "４", "５", "６", "７", "８", "９", "０",
            "！", "＠", "＃", "＄", "％", "＾", "＆", "＊", "（", "）",
            "‘", "’", "＝", "＿", "｀", "：", "；", "？",
            "〜", "｜", "＋", "―", "＼", "／", "、", "．", "，", "。",
            "＜", "＞", "ー", "−", "・", "￥", "〒", "々", "仝", "〃",
            "ゝ", "ゞ", "ヽ", "ヾ"
        ),
        // a vowel's four tones to a row of the panel's four cells
        Category("ā", 0, R.string.picker_pinyin, id = "pinyin") to arrayOf(
            "ā", "á", "ǎ", "à",
            "ō", "ó", "ǒ", "ò",
            "ē", "é", "ě", "è",
            "ī", "í", "ǐ", "ì",
            "ū", "ú", "ǔ", "ù",
            "ǖ", "ǘ", "ǚ", "ǜ",
            "ü", "ê", "ḿ", "ń", "ň", "ǹ"
        )
    )

    // by the ids of Unicode's groups (PickerDataTest holds them to it)
    internal val EmojiCategories = mapOf(
        "smileys" to Category("🙂", R.drawable.ic_baseline_tag_faces_24, R.string.picker_smileys),
        "people" to Category("🧑", R.drawable.ic_baseline_emoji_people_24, R.string.picker_people),
        "nature" to Category("🌸", R.drawable.ic_baseline_flower_24, R.string.picker_nature),
        "food" to Category("🎂", R.drawable.ic_baseline_cake_24, R.string.picker_food),
        "travel" to Category("🚘", R.drawable.ic_baseline_directions_car_24, R.string.picker_travel),
        "activities" to Category("⚽", R.drawable.ic_baseline_sports_basketball_24, R.string.picker_activities),
        "objects" to Category("💡", R.drawable.ic_baseline_emoji_objects_24, R.string.picker_objects),
        "symbols" to Category("🔣", R.drawable.ic_baseline_emoji_symbols_24, R.string.picker_symbols),
        "flags" to Category("🏁", R.drawable.ic_baseline_flag_24, R.string.picker_flags),
    )

    /** Read from the engine's emoji data: a new Unicode release is a new download in the build, not a list written here. */
    val Emoji: List<Pair<Category, Array<String>>> by lazy {
        emojiGroups(emojiFile).mapNotNull { (id, emoji) -> EmojiCategories[id]?.let { it to emoji.toTypedArray() } }
    }

    val EmojiWords by lazy { RustEmojiWords(emojiFile) }

    private val emojiFile: String by lazy {
        try {
            appContext.assets.open(InputMethodCatalog.EMOJI_DATA).use { it.reader().readText() }
        } catch (e: IOException) {
            Timber.w(e, "no emoji panel")
            ""
        }
    }

    // read here, not by the library: the panel is shown where that did not load too
    @VisibleForTesting
    internal fun emojiGroups(file: String): List<Pair<String, List<String>>> = file.lineSequence().filter { it.startsWith('@') }
        .map { it.substring(1).split('\t') }.filter { it.size > 1 }
        .map { (id, emoji) -> id to emoji.split(' ').filter(String::isNotEmpty) }.toList()

    val Emoticon: List<Pair<Category, Array<String>>> = listOf(
        Category("(^_^)") to arrayOf(
            ":D", ":)", ";)", ":-)",
            "^_^", "(^^)", "(^^♪", "ʕ•ٹ•ʔ",
            "(^o^)", "(^^)/", "(^^)v", "(^_^)",
            "(・∀・)", "(^_-)", "(≧▽≦)", "(^。^)",
            "(^・^)", "(^ム^)", "(•ө•)♡", "(ㆁωㆁ*)",
            "(^_^)v", "(*^^*)", "(*´∀｀)", "( ´∀｀)",
            "(≧∇≦)b", "(*^^)v", "(^o^)v", "(^_^)/",
            "(^o^)／", "(*ﾟ∀ﾟ)", "(^o^)丿", "(^O^)v",
            "(^_^.)", "（ ・∀・）", "(๑´ڡ`๑)", "•̀.̫•́✧",
            "(´ڡ`ლ)", "(･ิω･ิ)", "(*´ڡ`●)", "❤(ӦｖӦ｡)",
            "(●´ϖ`●)", "＼(^o^)／", "(*´ω｀*)", "(*^_^*)",
            "(^o^)丿", "(^_-)-☆", "(*^。^*)", "(^。^)ノ",
            "(ﾉ´∀｀*)", "•̀ω•́ʔ✧", "( ･ิϖ･ิ)", "(♡ε♡ )۶",
            "(　･ิω･ิ)", "( ･ิω･ิ)", "(￣ー￣)ﾆﾔﾘ", "(^^)/~~~",
            "(๑´3｀๑)۶", "(@^^)/~~~", "(^.^)/~~~", "(๑•̀ㅁ•́๑)✧",
            "(๑•̀ㅂ•́)و✧", "(>ω<)", "(*˘︶˘*).｡.:*♡", "(｡>﹏<｡)",
            "(*>_<*)ﾉ", "(｡>﹏<｡)ﾉﾞ✧*。"
        ),
        Category("(-_-;)") to arrayOf(
            "^^;", "^_^;", "(^^ゞ", "(・・;",
            "(;_;", "(・・;)", "(*_*;", "(ーー;)",
            "(^o^;", "(゜o゜;", "(・。・;", "(^.^;",
            "(@@;)", "(¯―¯٥)", "(^_^;)", "(-_-;)",
            "('・ω・')", "(°ー°〃)", "(ーー゛)", "(~_~;)",
            "(；´Д｀)", "(^o^;)", "(；・∀・)", "(；´∀｀)",
            "(-.-;)", "(・_・;)", "(＠_＠;)", "（；^ω^）",
            "(；一_一)", "(_ _;)", "(^O^;)", "(~O~;)",
            "(・.・;)", "(=o=;)", "(-_-;)", "(~_~;)",
            "(-.-;)", "(；一_一)", "(~O~;)", "(=o=;)",
            "(´∀｀；)", "(´-﹏-`；)", "(ㆀ˘･з･˘)", "(_ _;)m",
            "(_ _;)m", "( •̀ㅁ•́;)", "(； ･`д･´)"
        ),
        Category("(*_*)") to arrayOf(
            ":-O", ":-|", "(゜゜)", "(@_@)",
            "(*_*)", "(+_+)", "(・o・)", "(゜o゜)",
            "(゜-゜)", "(?_?)", "(ﾟДﾟ)", "( ﾟдﾟ)",
            "＼(◎o◎)／", "(✽ ﾟдﾟ ✽)", "≡≡ﾍ( ´Д`)ﾉ"
        ),
        Category("(T_T)") to arrayOf(
            "(TT)", "(__)", "(;_;", "(´Д⊂ヽ",
            "(T_T)", "(;_;)", "(._.)", "(ToT)",
            "(_ _)", "(/_;)", "(:_;)", "(;O;)",
            "(TдT)", "(TOT)", "(;_:)", "|￣|○",
            "(_ _;)", "(¯―¯٥)", "(__)m", "(｡ŏ﹏ŏ)",
            "(ヽ´ω`)", "( ；∀；)", "(･ัω･ั)", "(_^_)_",
            "(._.)_", "(_ _)m", "(*´﹃｀*)", "(´・ω・`)",
            "(´・ω・｀)", "(´；ω；｀)", "(´д⊂)‥ﾊｩ", "( ･ั﹏･ั)",
            "(つд⊂)ｴｰﾝ", "(_ _;)m", "( ´Д｀)=3", "(ﾉД`)ｼｸｼｸ",
            "(๑´0`๑)۶", "(ToT)/~~~", "(;_;)/~~~", "(T_T)/~~~",
            "(´；ω；｀)ｳｯ…", "｡ﾟ(ﾟ´Д｀ﾟ)ﾟ｡", "(´；ω；｀)ﾌﾞﾜｯ", "(๑´•.̫ • `๑)",
            "(´ . .̫ . `)", "｡･ﾟ･(ﾉД`)･ﾟ･｡", "｡･ﾟ･(ﾉ∀`)･ﾟ･｡", "(´°̥̥̥̥̥̥̥̥ω°̥̥̥̥̥̥̥̥｀)",
        ),
        Category("(-_-)") to arrayOf(
            ":(", ":|", ":-(", ":-P",
            "=_=", "(--)", "(｀´）", "(-_-)",
            "(-.-)", "(=_=)", "(︶^︶)", "→_→",
            "←_←", "(~o~)", "(~_~)", "(~O~)",
            "(ー_ー)", "( 一一)", "(・へ・)", "(ーー゛)",
            "(－－〆)", "(#･∀･)", "(-_-;)", "(~_~;)",
            "(-.-;)", "(=_=;)", "(~O~;)", "(=o=;)",
            "(-_-メ)", "(~_~メ)", "(^_^メ)", "(ー_ー;)",
            "(；一_一)", "((+_+))", "(# ﾟДﾟ)", "( ´Д｀)=3",
            "(๑`^´๑)۶", "(๑òωó๑)۶",
        ),
        Category("(･∀･)") to arrayOf(
            "(⌒▽⌒)", "（￣▽￣）", "(=・ω・=)", "(｀・ω・´)",
            "(〜￣△￣)〜", "(･∀･)", "(°∀°)ﾉ", "(￣3￣)",
            "╮(￣▽￣)╭", "_(:3」∠)_", "( ´_ゝ｀)", "←_←",
            "→_→", "(<_<)", "(>_>)", "(;¬_¬)",
            "(\"▔□▔)/", "(ﾟДﾟ≡ﾟдﾟ)!?", "Σ(ﾟдﾟ;)", "Σ( ￣□￣||)",
            "(´；ω；`)", "（/TДT)/", "(^・ω・^ )", "(｡･ω･｡)",
            "(●￣(ｴ)￣●)", "ε=ε=(ノ≧∇≦)ノ", "(´･_･`)", "(-_-#)",
            "（￣へ￣）", "(￣ε(#￣) Σ", "ヽ(`Д´)ﾉ", "（#-_-)┯━┯",
            "(╯°口°)╯(┴—┴", "←◡←", "( ♥д♥)", "Σ>―(〃°ω°〃)♡→",
            "⁄(⁄ ⁄•⁄ω⁄•⁄ ⁄)⁄", "(╬ﾟдﾟ)▄︻┻┳═一", "･*･:≡(　ε:)", "¯\\_(ツ)_/¯"
        )
    )
}