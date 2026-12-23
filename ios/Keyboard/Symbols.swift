import Foundation

/// A category of the symbol panel: Android's PickerData.Symbol, by its id.
struct SymbolCategory {
    let id: String
    let name: String
    let symbols: [String]
}

let symbolCategories: [SymbolCategory] = [
    SymbolCategory(id: "common", name: "常用", symbols: ["，", "。", "？", "！", "、", "：", "；", "……", "——", "·", "“", "”", "‘", "’", "（", "）", "《", "》", "【", "】", "～", "@", "#", "%", "&", "*", "+", "-", "=", "/", ",", ".", "?", "!", ":", ";", "\"", "'", "(", ")", "_", "\\", "|", "<", ">", "[", "]", "{", "}", "^", "$", "¥", "€", "£", "°", "℃", "×", "÷", "√", "±"]),
    SymbolCategory(id: "chinese", name: "中文", symbols: ["，", "。", "？", "！", "、", "：", "；", "……", "——", "·", "“", "”", "‘", "’", "（", "）", "《", "》", "〈", "〉", "【", "】", "「", "」", "『", "』", "〔", "〕", "〖", "〗", "～", "—", "－", "﹏", "＿", "￥", "＃", "％", "＆", "＊", "＠", "｜", "／", "＼", "々", "〃", "〇", "※", "§", "№"]),
    SymbolCategory(id: "ascii", name: "英文", symbols: ["!", "@", "#", "$", "%", "^", "&", "*", "(", ")", ",", ".", "'", "\"", "=", "_", "`", ":", ";", "?", "~", "|", "+", "-", "\\", "/", "[", "]", "{", "}", "<", ">", "“", "”", "·", "‘", "’", "¡", "¿", "¥", "€", "£", "¢", "©", "®", "℗", "™", "℠", "°", "§", "№", "†", "‡", "‥", "…", "‰", "※", "‾", "⁄", "‼", "⁇", "⁈", "⁉", "√", "π", "±", "×", "÷", "¶", "∆", "¤", "µ", "‹", "›", "«", "»"]),
    SymbolCategory(id: "url", name: "网址", symbols: ["www.", "https://", "http://", ".com", ".cn", ".com.cn", ".net", ".org", ".edu.cn", ".gov.cn", ".io", ".ai", ".app", ".dev", ".cc", ".top", ".me", ".tv", ".xyz", ".html", "@qq.com", "@163.com", "@gmail.com", "@outlook.com", "/", ".", ":", "-", "_", "~", "?", "&", "=", "#", "%", "@", "+"]),
    SymbolCategory(id: "brackets", name: "括号", symbols: ["(", ")", "[", "]", "{", "}", "（", "）", "［", "］", "｛", "｝", "❨", "❩", "❲", "❳", "❴", "❵", "‘", "’", "“", "”", "❛", "❜", "❝", "❞", "<", ">", "〈", "〉", "《", "》", "〔", "〕", "【", "】", "〘", "〙", "「", "」", "『", "』", "︵", "︶", "︷", "︸", "︹", "︺", "︻", "︼", "︽", "︾", "︿", "﹀", "﹁", "﹂"]),
    SymbolCategory(id: "arrows", name: "箭头", symbols: ["←", "↑", "→", "↓", "↔", "↕", "↖", "↗", "↘", "↙", "↚", "↛", "↜", "↝", "↞", "↟", "↠", "↡", "↢", "↣", "↤", "↥", "↦", "↧", "↨", "↩", "↪", "↫", "↬", "↭", "↮", "↯", "↰", "↱", "↲", "↳", "↴", "↵", "↶", "↷", "↸", "↹", "↺", "↻", "↼", "↽", "↾", "↿", "⇀", "⇁", "⇂", "⇃", "⇄", "⇅", "⇆", "⇇", "⇈", "⇉", "⇊", "⇋", "⇌", "⇍", "⇎", "⇏", "⇐", "⇑", "⇒", "⇓", "⇔", "⇕", "⇖", "⇗", "⇘", "⇙", "⇚", "⇛", "⇜", "⇝", "⇞", "⇟", "⇠", "⇡", "⇢", "⇣"]),
    SymbolCategory(id: "math", name: "数学", symbols: ["+", "-", "×", "÷", "±", "∓", "=", "≠", "∼", "≅", "<", ">", "≤", "≥", "√", "∛", "≈", "≡", "⁺", "⁻", "⊕", "⊗", "%", "‰", "∀", "∂", "∃", "∅", "∆", "∇", "∈", "∉", "∋", "∌", "∏", "∑", "ℵ", "∝", "∞", "∟", "∠", "∧", "∨", "∣", "∥", "∩", "∪", "∫", "∬", "∮", "∴", "∵", "∶", "∷", "⊂", "⊃", "⊄", "⊅", "⊆", "⊇", "∪", "∩", "ⁿ", "α", "β", "γ", "δ", "ε", "ζ", "η", "θ", "ι", "κ", "λ", "μ", "ν", "ξ", "ο", "π", "ρ", "ς", "σ", "τ", "υ", "φ", "χ", "ψ", "ω", "Α", "Β", "Γ", "Δ", "Ε", "Ζ", "Η", "Θ", "Ι", "Κ", "Λ", "Μ", "Ν", "Ξ", "Ο", "Π", "Ρ", "Σ", "Τ", "Υ", "Φ", "Χ", "Ψ", "Ω"]),
    SymbolCategory(id: "ordinals", name: "序号", symbols: ["①", "②", "③", "④", "⑤", "⑥", "⑦", "⑧", "⑨", "⑩", "⑴", "⑵", "⑶", "⑷", "⑸", "⑹", "⑺", "⑻", "⑼", "⑽", "❶", "❷", "❸", "❹", "❺", "❻", "❼", "❽", "❾", "❿", "㈠", "㈡", "㈢", "㈣", "㈤", "㈥", "㈦", "㈧", "㈨", "㈩", "Ⅰ", "Ⅱ", "Ⅲ", "Ⅳ", "Ⅴ", "Ⅵ", "Ⅶ", "Ⅷ", "Ⅸ", "Ⅹ", "Ⅺ", "Ⅻ", "Ⅼ", "Ⅽ", "Ⅾ", "Ⅿ", "ⅰ", "ⅱ", "ⅲ", "ⅳ", "ⅴ", "ⅵ", "ⅶ", "ⅷ", "ⅸ", "ⅹ", "ⅺ", "ⅻ", "ⅼ", "ⅽ", "ⅾ", "ⅿ", "¹", "²", "³", "⁴", "₁", "₂", "₃", "₄", "½", "⅓", "⅔", "㊣"]),
    SymbolCategory(id: "shapes", name: "图形", symbols: ["⚫", "⚪", "●", "○", "■", "□", "⬛", "⬜", "★", "☆", "◆", "◇", "▲", "△", "▶", "▷", "▼", "▽", "◀", "◁", "◐", "◑", "♀", "♂", "♤", "♡", "♧", "♢", "♠", "♥", "♣", "♦", "•", "❖", "✓", "✔", "✕", "✖", "✗", "✘", "✙", "✚", "✛", "✜", "✝", "✞", "✟", "✠", "✡", "✢", "✣", "✤", "✥", "✦", "✧", "✨", "✩", "✪", "✫", "✬", "✭", "✮", "✯", "✰", "✱", "✲", "✳", "✴", "✵", "✶", "✷", "✸", "✹", "✺", "✻", "✼", "✽", "✾", "✿", "❀", "❁", "❂", "❃", "❄", "❅", "❆", "❇", "❈", "❉", "❊", "❋", "❌", "❍", "❎", "❏", "❐", "❑", "❒", "◈", "◉", "◊", "○", "◢", "◣", "◤", "◥", "❢", "❣", "❤", "❥", "❦", "❧"]),
    SymbolCategory(id: "fullwidth", name: "全角", symbols: ["１", "２", "３", "４", "５", "６", "７", "８", "９", "０", "！", "＠", "＃", "＄", "％", "＾", "＆", "＊", "（", "）", "‘", "’", "＝", "＿", "｀", "：", "；", "？", "〜", "｜", "＋", "―", "＼", "／", "、", "．", "，", "。", "＜", "＞", "ー", "−", "・", "￥", "〒", "々", "仝", "〃", "ゝ", "ゞ", "ヽ", "ヾ"]),
    SymbolCategory(id: "pinyin", name: "拼音", symbols: ["ā", "á", "ǎ", "à", "ō", "ó", "ǒ", "ò", "ē", "é", "ě", "è", "ī", "í", "ǐ", "ì", "ū", "ú", "ǔ", "ù", "ǖ", "ǘ", "ǚ", "ǜ", "ü", "ê", "ḿ", "ń", "ň", "ǹ"]),
]

/// The panel's categories, the recently used first (Android's SymbolPanel), which it opens on and what a pick keeps.
final class SymbolPanel {
    static let recent = 0
    private static let first = 1
    private static let pickedKey = "symbol_panel_category"

    let categories: [SymbolCategory]
    private(set) var selected: Int
    // a category the user tapped is opened on from then on; else the recently used, while there are any
    private var picked: Bool
    // asked each time: 允许完全访问 turned on or off changes it
    private let given: () -> UserDefaults?
    private var store: UserDefaults? { given() }
    private let habits: () -> Bool
    private var recent: [String] { RecentSymbols.list(in: store, habits: habits()) }

    /// [habits]: 用我的输入习惯; off, the recently used are neither shown nor kept.
    init(store: @autoclosure @escaping () -> UserDefaults?, habits: @escaping () -> Bool) {
        given = store
        self.habits = habits
        let all = [SymbolCategory(id: "recent", name: "最近", symbols: [])] + symbolCategories
        categories = all
        let id = store()?.string(forKey: Self.pickedKey)
        let kept = id.flatMap { i in all.firstIndex { $0.id == i } }
        selected = kept ?? Self.first
        picked = kept != nil
    }

    /// The recently used, the last first.
    var recentShown: [String] { recent.reversed() }

    func shows(_ i: Int) -> Bool { i != Self.recent || !recent.isEmpty }

    func open() {
        if !picked { selected = recent.isEmpty ? Self.first : Self.recent }
        if !shows(selected) { selected = Self.first }
    }

    func select(_ i: Int) {
        guard categories.indices.contains(i) else { return }
        selected = i
        picked = true
        store?.set(categories[i].id, forKey: Self.pickedKey)
    }

    func symbols(_ i: Int) -> [String] { i == Self.recent ? recentShown : categories[i].symbols }

    /// A symbol typed: the most recent of the recently used (a single digit is not kept, as Android's).
    func use(_ s: String) {
        if s.count == 1, let c = s.unicodeScalars.first, ("0"..."9").contains(c) || ("０"..."９").contains(c) { return }
        RecentSymbols.use(s, in: store, habits: habits())
    }
}
