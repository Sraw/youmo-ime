import CoreText
import SwiftUI

/// 生僻字屏蔽 over the engine's page (typist's `RarePage`): its groups, cells and steps; saved as its pages are left.
final class RareCharsModel: ObservableObject {
    /// One left with its changes not saved: the next page goes on with it.
    private static var unsaved: RareCharsModel?

    static func open() -> RareCharsModel { unsaved ?? RareCharsModel() }

    @Published private(set) var page: RareChars?
    @Published private(set) var groups: [RareGroup] = []
    /// 1 at each cell's id held.
    @Published private(set) var held: [UInt8] = []
    @Published private(set) var status: String? = "加载中"
    @Published var problem: String?
    /// Each group's few, which no step changes.
    private(set) var samples: [RareLevel: [String]] = [:]
    private var visits = PageVisits()
    private var leaving: NSObjectProtocol?

    init() {
        // not a page's scenePhase: one under another page is not told of it
        leaving = NotificationCenter.default.addObserver(forName: UIApplication.willResignActiveNotification, object: nil,
                                                         queue: .main) { [weak self] _ in self?.save() }
    }

    deinit { leaving.map(NotificationCenter.default.removeObserver) }

    func came(_ page: String) { visits.came(page) }

    func went(_ page: String) {
        visits.went(page)
        // after the page that may come in its place
        DispatchQueue.main.async { [self] in
            guard visits.none else { return }
            save()
            if let problem {
                self.problem = nil
                tellAnywhere(problem)
            }
        }
    }

    var on: Bool { page?.on() ?? false }
    var mayChange: Bool { page.map { !$0.newer() } ?? false }

    func load() {
        guard page == nil else { return }
        let file: String
        do { file = try WordText.rareChars.read() } catch {
            status = "没能读出生僻字屏蔽的设置，这里先不能改，免得盖掉原来的。稍后重新打开这一页。"
            return
        }
        LearnedWords.dictionary({ engine -> RareChars? in
            let page = try engine.rareChars(file: file)
            page.map { $0.setUndrawn(places: Self.undrawn($0.chars())) }
            return page
        }) { [weak self] r in
            guard let self else { return }
            switch r {
            case .success(let page?):
                self.page = page
                for l in [RareLevel.ext, .l3, .trad, .out] { self.samples[l] = page.samples(level: l) }
                self.status = page.newer() ? "这份设置是更新版本的幽默输入法写的，本版本不能改" : nil
                self.show()
            case .success(nil): self.status = "这里用不了生僻字屏蔽：读不出字的分级表"
            case .failure(let e): self.status = LearnedWords.describe(e)
            }
        }
    }

    /// The places of those the system's fonts lack.
    static func undrawn(_ chars: [String]) -> [UInt32] {
        let font = CTFontCreateUIFontForLanguage(.system, 17, "zh-Hans" as CFString) ?? CTFontCreateWithName("PingFangSC-Regular" as CFString, 17, nil)
        return chars.indices.compactMap { i in
            var units = Array(chars[i].utf16)
            var glyphs = [CGGlyph](repeating: 0, count: units.count)
            if CTFontGetGlyphsForCharacters(font, &units, &glyphs, units.count) { return nil }
            let other = CTFontCreateForString(font, chars[i] as CFString, CFRange(location: 0, length: units.count))
            return CTFontCopyPostScriptName(other) as String == "LastResort" ? UInt32(i) : nil
        }
    }

    func change(_ f: (RareChars) throws -> Void) {
        guard let page else { return }
        do { try f(page) } catch { problem = "没能改：\(LearnedWords.describe(error))" }
        show()
    }

    private func show() {
        groups = page?.groups() ?? []
        held = page.map { Array($0.held()) } ?? []
    }

    func holds(_ c: RareCell) -> Bool { Int(c.id) < held.count && held[Int(c.id)] != 0 }

    /// The changes laid over the file as it is now; one that does not read is not written over, and they stay.
    private func save() {
        guard let page else { return }
        Self.unsaved = nil
        do {
            guard let new = try page.unsaved(file: try WordText.rareChars.read()) else { return }
            try WordText.rareChars.write(new.text)
            try page.saved(text: new.text, sent: new.sent)
        } catch {
            Self.unsaved = self
            // left, it is told of once
            problem = "没能保存：\(LearnedWords.describe(error))"
        }
        show()
    }

    static func name(_ l: RareLevel) -> String {
        switch l {
        case .l3: return "三级字"
        case .trad: return "繁体字"
        case .out: return "其它表外字"
        case .ext: return "扩展区"
        }
    }

    static func about(_ l: RareLevel) -> String {
        switch l {
        case .l3: return "多见于人名、地名，平时很少打"
        case .trad: return "简体字对应的繁体写法"
        case .out: return "规范字表以外的异体字、日文汉字等"
        case .ext: return "古字、方言字，多数手机显示不了"
        }
    }
}

struct RareCharsView: View {
    @StateObject private var model = RareCharsModel.open()
    @State private var query = ""
    @State private var resetting = false
    @State private var opened: RareLevel?

    var body: some View {
        // no Group: its onAppear comes again as a search takes the list's place
        ZStack {
            if query.isEmpty { home } else { RareFoundView(model: model, query: query) }
        }
        .searchable(text: $query, placement: .navigationBarDrawer(displayMode: .always), prompt: "搜拼音或粘贴一个字")
        .navigationTitle("生僻字屏蔽")
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            ToolbarItemGroup(placement: .primaryAction) {
                RareUndo(model: model)
                Button("恢复默认") { resetting = true }.disabled(!model.mayChange || !model.on)
            }
        }
        .confirmationDialog("回到只屏蔽扩展区，并清空单独屏蔽和放行的字？", isPresented: $resetting, titleVisibility: .visible) {
            Button("恢复默认", role: .destructive) { model.change { try $0.restoreDefaults() } }
        }
        .telling($model.problem)
        .onAppear {
            model.came("home")
            model.load()
        }
        .onDisappear { model.went("home") }
        .opening($opened) { RareGroupView(model: model, level: $0) }
    }

    private var home: some View {
        List {
            if let status = model.status { Text(status).foregroundStyle(.secondary).accessibilityIdentifier("rareStatus") }
            if model.page != nil {
                Section {
                    Toggle("屏蔽生僻字", isOn: Binding(get: { model.on }, set: { on in model.change { try $0.setOn(on: on) } }))
                        .disabled(!model.mayChange)
                        .accessibilityIdentifier("rareOn")
                } footer: {
                    Text((model.on ? "已屏蔽 \(model.page?.heldCount().formatted() ?? "") 个字 · 候选、联想里都不出现" : "关") +
                        " · 改动在离开本页后，下次打开键盘时生效")
                        .accessibilityIdentifier("rareHeld")
                }
                Section {
                    ForEach(model.groups, id: \.level) { g in
                        HStack {
                            Button {
                                model.change { try $0.checkGroup(level: g.level) }
                            } label: {
                                Image(systemName: g.held == 0 ? "square" : g.held == g.total ? "checkmark.square.fill" : "minus.square.fill")
                                    .imageScale(.large)
                            }
                            .buttonStyle(.borderless)
                            .disabled(!model.mayChange || !model.on)
                            .accessibilityLabel("\(RareCharsModel.name(g.level))，\(g.total) 个，" +
                                (g.held == 0 ? "全部放行" : g.held == g.total ? "全部屏蔽" : "部分屏蔽"))
                            Button { opened = g.level } label: {
                                HStack {
                                    SettingLabel(title: "\(RareCharsModel.name(g.level))（\(g.total.formatted())）",
                                                 summary: "\(RareCharsModel.about(g.level))\n\((model.samples[g.level] ?? []).joined(separator: " "))")
                                    Spacer()
                                    Image(systemName: "chevron.right").font(.footnote).foregroundStyle(.tertiary)
                                }
                                .contentShape(Rectangle())
                            }
                            .buttonStyle(.plain)
                            .accessibilityHint("查看这一组的字")
                            .accessibilityIdentifier("rareGroup-\(g.level)")
                        }
                    }
                } footer: { Text("勾上的屏蔽") }
            }
        }
    }
}

private struct RareUndo: View {
    @ObservedObject var model: RareCharsModel

    var body: some View {
        Button("撤销", systemImage: "arrow.uturn.backward") { model.change { _ = $0.undo() } }
            .disabled(!(model.page?.canUndo() ?? false))
    }
}

private struct RareGroupView: View {
    @ObservedObject var model: RareCharsModel
    let level: RareLevel
    /// Asked for once: thousands, and a step changes none but which are held.
    @State private var sections: [RareSection] = []

    private var note: String {
        guard let g = model.groups.first(where: { $0.level == level }) else { return "" }
        return [g.unread > 0 ? "另有 \(g.unread.formatted()) 个字没有读音数据，随本组一起屏蔽 / 放行" : nil,
                g.undrawn > 0 ? "\(g.undrawn.formatted()) 个本机显示不了" : nil,
                model.mayChange && !model.on ? "开关关着：只能看" : nil].compactMap { $0 }.joined(separator: "\n")
    }

    var body: some View {
        RareGrid(model: model, sections: sections, note: note)
            .onAppear {
                model.came("group")
                if sections.isEmpty { sections = model.page?.cells(level: level) ?? [] }
            }
            .onDisappear { model.went("group") }
            .navigationTitle(RareCharsModel.name(level))
            .toolbar { RareUndo(model: model) }
    }
}

private struct RareFoundView: View {
    @ObservedObject var model: RareCharsModel
    let query: String
    @State private var found: RareFound?

    var body: some View {
        let asked = [query, model.page == nil ? "" : "loaded"]
        if #available(iOS 17, *) {
            shown.onChange(of: asked, initial: true) { search() }
        } else {
            // the older onChange would search for the letters before the change
            shown.task(id: asked) { search() }
        }
    }

    private func search() { found = try? model.page?.search(query: query) }

    @ViewBuilder
    private var shown: some View {
        switch found {
        case .cells(let sections)?:
            RareGrid(model: model, sections: sections, note: sections.isEmpty ? "没有读 \(query.trimmingCharacters(in: .whitespaces)) 的字" : "")
        case .common(let text)?: said("\(text)：常用字，不能屏蔽")
        case .notOurs(let text)?: said("\(text)：不是这里管的字")
        case .noCell(let text, let level)?:
            said("\(text) 不单列（没有读音数据，或本输入法打不出），随「\(RareCharsModel.name(level))」一起屏蔽 / 放行")
        case nil: said(model.status ?? "")
        }
    }

    private func said(_ text: String) -> some View {
        Text(text).padding().frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top).accessibilityIdentifier("rareFound")
    }
}

/// The cells under their letters: a tap holds one or lets it through.
private struct RareGrid: View {
    @ObservedObject var model: RareCharsModel
    let sections: [RareSection]
    let note: String
    // a pinyin under its character, at a large type too
    @ScaledMetric(relativeTo: .caption2) private var width = 56.0

    var body: some View {
        ScrollView {
            if !note.isEmpty { Text(note).font(.footnote).foregroundStyle(.secondary).padding(.horizontal) }
            LazyVGrid(columns: [GridItem(.adaptive(minimum: width), spacing: 4)], spacing: 4, pinnedViews: .sectionHeaders) {
                ForEach(Array(sections.enumerated()), id: \.offset) { _, s in
                    Section {
                        ForEach(s.cells, id: \.id) { c in
                            let held = model.holds(c)
                            Button { model.change { try $0.set(cells: [c.id], held: !held) } } label: {
                                VStack(spacing: 0) {
                                    Text(c.text).font(.title2).strikethrough(held)
                                    Text(c.pinyin).font(.caption2).lineLimit(1)
                                }
                                .frame(maxWidth: .infinity, minHeight: 52)
                                .background(held ? Color.red.opacity(0.15) : Color(.secondarySystemBackground))
                                .clipShape(RoundedRectangle(cornerRadius: 6))
                            }
                            .buttonStyle(.plain)
                            .disabled(!model.mayChange || !model.on)
                            .accessibilityLabel("\(c.text)，\(c.pinyin)，\(held ? "已屏蔽" : "已放行")")
                            .accessibilityIdentifier("rare-\(c.text)")
                        }
                    } header: {
                        Text([s.level.map(RareCharsModel.name), s.letter.uppercased()].compactMap { $0 }.joined(separator: " "))
                            .font(.headline).frame(maxWidth: .infinity, alignment: .leading).padding(4).background(.bar)
                    }
                }
            }
            .padding(.horizontal, 8)
        }
    }
}
