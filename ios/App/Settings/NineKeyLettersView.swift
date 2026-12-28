import SwiftUI

/// 按键字母: Android's NineKeyLettersFragment. Each digit key's letters drawn as 九键 has them, those not a phone's
/// outlined; tapped, set in a field.
struct NineKeyLettersView: View {
    static let key = "t9_letters"

    @State private var kept = Shared.settings?.string(forKey: Self.key) ?? ""
    @State private var editing: Character?
    @State private var typed = ""
    @State private var resetting = false

    private static let standard = nineLettersStandard()
    // as 九键 shows them (中文键盘字母大小写)
    private let upper = Shared.letterCase != "lower"

    private var one: String {
        let s = Shared.settings
        let typed = Shared.punctuation
        let marks = nineOne(punctuation: typed, lists: s?.string(forKey: "key_lists") ?? "", scroll: s?.string(forKey: "scroll_lists") ?? "",
                            english: false, field: "")
        return marks.isEmpty ? ",.?!".map { typed[String($0)] ?? String($0) }.joined() : marks.joined()
    }

    var body: some View {
        let letters = nineLetters(text: kept)
        let missing = nineLettersMissing(text: kept)
        List {
            Section {
                Text("点一个键，设置它打出的字母，最多五个。同一个字母可以放在多个键上；不在任何键上的字母，含它的拼音、编码就打不出来。")
                    .font(.subheadline).foregroundStyle(.secondary)
                VStack(spacing: 6) {
                    ForEach(["123", "456", "789"], id: \.self) { row in
                        HStack(spacing: 6) {
                            ForEach(Array(row), id: \.self) { key($0, letters) }
                        }
                    }
                }
                .padding(.vertical, 8)
                if !missing.isEmpty {
                    Text("不在任何键上：\(missing.uppercased().map(String.init).joined(separator: " "))")
                        .font(.subheadline).foregroundStyle(.red)
                        .accessibilityIdentifier("nineMissing")
                }
                if !kept.isEmpty {
                    Button("全部恢复默认") { resetting = true }.accessibilityIdentifier("nineResetAll")
                }
            }
        }
        .navigationTitle("按键字母")
        .navigationBarTitleDisplayMode(.inline)
        .askingText(editing.map { "\($0) 键的字母" } ?? "", isPresented: Binding(get: { editing != nil }, set: { if !$0 { editing = nil } }),
                    message: "填 a 到 z 的字母，每个一次；顺序就是键上显示和连按选字母的顺序") {
            TextField("默认：\(editing.map { Self.standard[Self.index($0)] } ?? "")", text: $typed)
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
                .keyboardType(.asciiCapable)
                .accessibilityIdentifier("nineField")
        } choices: {
            // the key as the question opened, whatever the closing does to [editing]
            guard let d = editing else { return [] }
            var all = [AskChoice(title: "取消", role: .cancel)]
            if letters[Self.index(d)] != Self.standard[Self.index(d)] {
                all.append(AskChoice(title: "恢复此键默认") { save(nineLettersEdited(text: kept, digit: d.asciiValue ?? 0, typed: "")) })
            }
            all.append(AskChoice(title: "确定") { save(nineLettersEdited(text: kept, digit: d.asciiValue ?? 0, typed: typed)) })
            return all
        }
        .alert("全部恢复默认", isPresented: $resetting) {
            Button("取消", role: .cancel) {}
            Button("确定") { save("") }
        } message: { Text("把所有键恢复成默认的字母？") }
    }

    private static func index(_ digit: Character) -> Int { Int(digit.asciiValue ?? 50) - 50 }

    @ViewBuilder
    private func key(_ digit: Character, _ letters: [String]) -> some View {
        // 1 types punctuation: drawn as on the keyboard, not set here
        let shown = digit == "1" ? one : letters[Self.index(digit)]
        let edited = digit != "1" && shown != Self.standard[Self.index(digit)]
        Button {
            typed = letters[Self.index(digit)]
            editing = digit
        } label: {
            VStack(spacing: 2) {
                Text(String(digit)).font(.caption2).foregroundStyle(.secondary)
                Text(upper ? shown.uppercased() : shown.lowercased()).font(.body).lineLimit(1).minimumScaleFactor(0.5)
            }
            .frame(maxWidth: .infinity, minHeight: 56)
            .background(Color.secondary.opacity(0.12), in: RoundedRectangle(cornerRadius: 6))
            .overlay(RoundedRectangle(cornerRadius: 6).stroke(Color.accentColor, lineWidth: edited ? 1.5 : 0))
            .opacity(digit == "1" || shown.isEmpty ? 0.45 : 1)
        }
        .buttonStyle(.plain)
        .disabled(digit == "1")
        .accessibilityIdentifier("nineKey-\(digit)")
        .accessibilityLabel(String(digit))
        .accessibilityValue([shown, edited ? "已编辑 \(digit)" : nil].compactMap { $0 }.joined(separator: " "))
    }

    private func save(_ text: String) {
        // unchanged: nothing for the keyboard to read again
        guard text != kept else { return }
        kept = text
        Shared.settings?.set(text, forKey: Self.key)
    }
}
