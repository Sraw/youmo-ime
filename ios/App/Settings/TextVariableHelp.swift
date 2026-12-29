import SwiftUI
import UIKit

/// 使用变量's help under any text field (Android's TextVariableHelp): 插入变量 and its list, what the text types now, and
/// what of it is not filled in.
struct TextVariableHelp: View {
    @Binding var text: String
    /// A long press's item: read as it is stored, one line, trimmed.
    var item = false
    /// Tells the rows of two apart to a test.
    var id = ""
    @State private var choosing = false
    /// The field's selection as the list opened, UTF-16; nil: it was not being typed in.
    @State private var at: NSRange?

    var body: some View {
        Button("插入变量") {
            at = Self.selection(of: text)
            choosing = true
        }
            .accessibilityIdentifier("variablesInsert\(id)")
            .sheet(isPresented: $choosing) {
                TextVariableList { written in
                    text = Self.inserting(written, into: text, at: at)
                    choosing = false
                }
            }
        TimelineView(VariableTurns(text: text)) { _ in
            let filled = textFilledIn(text: text, clock: clockNow(), item: item)
            VStack(alignment: .leading, spacing: 4) {
                Text(Self.now(filled)).font(.footnote).foregroundStyle(.secondary).accessibilityIdentifier("variablesNow\(id)")
                ForEach(Array(Self.problems(filled).enumerated()), id: \.offset) { i, said in
                    Text(said).font(.footnote).foregroundStyle(.red).accessibilityIdentifier("variablesProblem\(id)-\(i)")
                }
            }
        }
    }

    /// In the selection's place, at the end with none.
    static func inserting(_ written: String, into text: String, at: NSRange?) -> String {
        guard let at, let r = Range(at, in: text) else { return text + written }
        return text.replacingCharacters(in: r, with: written)
    }

    // SwiftUI's fields tell no cursor before iOS 18
    private static func selection(of text: String) -> NSRange? {
        guard let f = FieldInSight.typedIn as? UITextField, f.text == text, let r = f.selectedTextRange else { return nil }
        return NSRange(location: f.offset(from: f.beginningOfDocument, to: r.start), length: f.offset(from: r.start, to: r.end))
    }

    static func now(_ f: TextFilledIn) -> String { f.now.isEmpty ? "现在什么也打不出" : "现在打出：\(f.now)" }

    static func problems(_ f: TextFilledIn) -> [String] {
        f.problems.map { $0.dropped ? "不认识 \($0.written)，会被去掉；要打出 $ 就写 $$" : "\($0.written) 会原样打出；要打出 $ 就写 $$" }
    }
}

/// When what a text shows is another: no time at all without a variable.
struct VariableTurns: TimelineSchedule {
    let text: String

    func entries(from start: Date, mode: Mode) -> AnySequence<Date> {
        let texts = LiveTexts()
        texts.show(by: "", templates: [text], clock: clockNow(start))
        return AnySequence(sequence(first: start) { last in
            // a hair late: on the turn itself the text would be the one before
            texts.wait(ms: Int64(last.timeIntervalSince1970 * 1000)).map { last.addingTimeInterval(Double($0 + 4) / 1000) }
        })
    }
}

/// Every variable: how it is written, what it is and what it types now.
struct TextVariableList: View {
    let pick: (String) -> Void
    @Environment(\.dismiss) private var dismiss

    // in the order of the shared table
    static let words = ["年", "两位年", "月", "两位月", "日", "两位日", "星期（数字，周日是 0）", "24 小时制的时", "12 小时制的时",
                        "上午还是下午（AM/PM）", "上午还是下午", "分", "秒", "中文年", "中文两位年", "中文月", "中文日", "中文星期",
                        "中文时（24 小时制）", "中文时（12 小时制）", "中文分", "中文秒", "农历年（干支）", "生肖", "农历月", "农历日"]

    var body: some View {
        Pages {
            TimelineView(.periodic(from: .now, by: 1)) { at in
                List(Array(textVariables(clock: clockNow(at.date)).enumerated()), id: \.element.written) { i, v in
                    Button { pick(v.written) } label: {
                        SettingLabel(title: v.written, summary: "\(Self.words.indices.contains(i) ? Self.words[i] : "")  \(v.now)")
                    }
                    .foregroundStyle(Color.primary)
                    .accessibilityIdentifier("variable-\(v.written.dropFirst(2).dropLast())")
                }
            }
            .navigationTitle("插入变量")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .cancellationAction) { Button("取消") { dismiss() } } }
        }
    }
}
