import SwiftUI

/// 我的双拼方案's files and questions; what a file says and why it is refused are the engine's (SchemeLook, SchemeKept).
final class SchemeModel: ObservableObject {
    static let shared = SchemeModel()

    struct Shown: Identifiable {
        let row: SchemeRow
        let map: SchemeMap?
        var id: String { row.stored }
    }

    /// A file read, to be asked about. [outside]: opened from another app, asked on the first page.
    struct Opened: Identifiable {
        let id = UUID()
        let bytes: Data
        let look: SchemeLook
        let outside: Bool
    }

    @Published private(set) var shown: [Shown] = []
    @Published var opened: Opened?
    /// One just added, asked whether to type with it.
    @Published var added: SchemeNamed?
    @Published var message: String?
    /// One's text written to be shared or saved.
    @Published var exported: URL?
    /// What to do once the sheet now closing is gone: a sheet or an alert asked for before that may not come up.
    var later: (() -> Void)?
    private(set) var reading = false
    /// 我的双拼方案 there now, over the app's first page.
    @Published fileprivate var pages = 0

    func refresh() {
        let dir = Schemes.dir
        shown = schemeRows(userDir: dir, stored: Schemes.stored).map { Shown(row: $0, map: schemeMap(userDir: dir, stored: $0.stored)) }
    }

    /// [given]: from onOpenURL; the system's copy is then removed once read.
    func open(_ url: URL, given: Bool = false) {
        reading = true
        // a provider's file may have to come down first
        DispatchQueue.global(qos: .userInitiated).async {
            let read = Result { try LayoutModel.read(url) }
            if given { OpenedFiles.removeCopy(url) }
            DispatchQueue.main.async {
                self.reading = false
                switch read {
                case .success(let bytes): self.look(bytes, file: url.lastPathComponent, outside: given)
                case .failure(let e): self.message = e.localizedDescription
                }
            }
        }
    }

    func look(_ bytes: Data, file: String, outside: Bool = false) {
        if let e = look(bytes, file: file, outside: outside, { self.opened = $0 }) { message = e }
    }

    /// Nil where it is one, told to [then]; else what is wrong with it.
    private func look(_ bytes: Data, file: String, outside: Bool, _ then: (Opened) -> Void) -> String? {
        let l = schemeLook(userDir: Schemes.dir, bytes: bytes, file: file)
        if l.error == nil { then(Opened(bytes: bytes, look: l, outside: outside)) }
        return l.error
    }

    /// Text typed in a sheet: asked about once that is gone, or what is wrong with it.
    func paste(_ text: String) -> String? {
        look(Data(text.utf8), file: "", outside: false) { o in later = { self.opened = o } }
    }

    /// [id]'s text typed in a sheet; the lines of it with no use are told once that is gone.
    func edit(_ id: String, _ text: String) -> String? {
        change({ schemeKeep(userDir: $0, bytes: Data(text.utf8), name: "", over: id) }) { kept in
            guard !kept.notes.isEmpty else { return }
            later = { self.message = (["已保存。"] + kept.notes).joined(separator: "\n") }
        }
    }

    /// A sheet is gone: [later].
    func closed() {
        let act = later
        later = nil
        act?()
    }

    func use(_ stored: String) {
        Shared.settings?.set(stored, forKey: EngineOptions.scheme)
        refresh()
    }

    /// Nil where it was done: [change]'s scheme is told to [then].
    @discardableResult
    func change(_ change: (String) -> SchemeKept, _ then: (SchemeKept) -> Void = { _ in }) -> String? {
        guard Shared.learningDir() != nil else { return "App Group 不可用" }
        let kept = change(Schemes.dir)
        guard kept.error == nil else { return kept.error }
        refresh()
        then(kept)
        return nil
    }

    func keep(_ o: Opened, name: String, over: String) {
        message = change({ schemeKeep(userDir: $0, bytes: o.bytes, name: name, over: over) }) { if over.isEmpty { self.ask($0) } }
    }

    func ask(_ kept: SchemeKept) { added = SchemeNamed(stored: kept.id, said: schemeName(userDir: Schemes.dir, stored: kept.id)) }

    func add(ready id: String) { message = change({ schemeAddReady(userDir: $0, id: id) }, ask) }

    func delete(_ row: SchemeRow) {
        message = change {
            // first: a ready-made one still chosen is made again, as it was, by the next look at the list
            if row.inUse { use(Schemes.xiaohe) }
            return schemeDelete(userDir: $0, id: row.stored)
        }
    }

    func export(_ row: SchemeRow) {
        let dir = Schemes.dir
        guard let text = schemeText(userDir: dir, id: row.stored) else { return refresh() }
        let to = FileManager.default.temporaryDirectory.appendingPathComponent("scheme-export", isDirectory: true)
        do {
            try? FileManager.default.removeItem(at: to)
            try FileManager.default.createDirectory(at: to, withIntermediateDirectories: true)
            let file = to.appendingPathComponent(schemeFileName(userDir: dir, id: row.stored))
            try Data(text.utf8).write(to: file)
            exported = file
        } catch {
            message = "导出失败：\(error.localizedDescription)"
        }
    }
}

/// 我的双拼方案: Android's ShuangpinSchemesFragment.
struct SchemesView: View {
    @ObservedObject private var model = SchemeModel.shared
    @State private var importing = false
    @State private var adding = false
    @State private var writing: Writing?
    @State private var deleting: SchemeRow?

    /// What is typed on a page of its own: a scheme pasted, or [row]'s name or text.
    private struct Writing: Identifiable {
        enum What { case paste, name, text }
        let what: What
        var row: SchemeRow?
        var start = ""
        var id: String { "\(what) \(row?.stored ?? "")" }
    }

    var body: some View {
        List {
            Section {
                Button("选文件") { importing = true }.accessibilityIdentifier("scheme-file")
                Button("粘贴文字") { writing = Writing(what: .paste) }.accessibilityIdentifier("scheme-paste")
                Button("现成的方案") { adding = true }.accessibilityIdentifier("scheme-ready")
            } header: { Text("添加方案") }
            ForEach(model.shown) { s in
                Section {
                    if let map = s.map { SchemeKeysView(map: map) } else { Text("文件读不出，可以删掉后重新导入").foregroundStyle(.secondary) }
                } header: {
                    HStack {
                        Text(s.row.name).font(.headline)
                        if s.row.inUse { Text("正在用").foregroundStyle(.tint) }
                        Spacer()
                        if s.row.own || !s.row.inUse { menu(s.row) }
                    }
                    .textCase(nil)
                    .accessibilityIdentifier("scheme-\(s.id)")
                }
            }
        }
        .navigationTitle("我的双拼方案")
        .navigationBarTitleDisplayMode(.inline)
        .onAppear { model.refresh() }
        .fileImporter(isPresented: $importing, allowedContentTypes: [.data]) { r in
            if case .success(let url) = r { model.open(url) }
        }
        .sheet(isPresented: $adding, onDismiss: model.closed) { ReadySchemes() }
        .sheet(item: $writing, onDismiss: model.closed) { w in
            switch w.what {
            case .paste:
                SchemeText(title: "粘贴文字", hint: "一行一个，例如 ch=I、iu=Q", start: "", done: "确定") { model.paste($0) }
            case .name:
                SchemeText(title: "改名", hint: "方案名称", start: w.start, done: "确定", lines: false) { typed in
                    model.change { schemeRename(userDir: $0, id: w.row?.stored ?? "", name: typed) }
                }
            case .text:
                SchemeText(title: w.row?.name ?? "", hint: "", start: w.start, done: "保存") { model.edit(w.row?.stored ?? "", $0) }
            }
        }
        .alert("", isPresented: Binding(get: { deleting != nil }, set: { if !$0 { deleting = nil } }), presenting: deleting) { row in
            Button("删除", role: .destructive) { model.delete(row) }
            Button("取消", role: .cancel) {}
        } message: { row in
            Text(row.inUse ? "删除「\(row.name)」？正在用它，删掉后双拼换回小鹤。它学到的顺序留着，以后重新导入还在。"
                : "删除「\(row.name)」？它学到的顺序留着，以后重新导入还在。")
        }
        .modifier(SchemeQuestions(outside: false))
    }

    private func menu(_ row: SchemeRow) -> some View {
        Menu {
            if !row.inUse && row.reads { Button("使用") { model.use(row.stored) } }
            if row.own && row.reads {
                Button("改名") { writing = Writing(what: .name, row: row, start: row.name) }
                Button("修改") {
                    if let text = schemeText(userDir: Schemes.dir, id: row.stored) { writing = Writing(what: .text, row: row, start: text) }
                }
                // the system's sheet has 存储到文件 too
                Button("分享或存为文件") { model.export(row) }
            }
            if row.own { Button("删除", role: .destructive) { deleting = row } }
        } label: {
            Image(systemName: "ellipsis.circle").accessibilityLabel("更多")
        }
    }
}

/// An import's questions and what went wrong: on the page, and on the app's first page for a file opened from elsewhere.
struct SchemeQuestions: ViewModifier {
    let outside: Bool
    @ObservedObject private var model = SchemeModel.shared

    func body(content: Content) -> some View {
        content
            .sheet(item: Binding(get: { model.opened.flatMap { $0.outside == outside ? $0 : nil } }, set: { if $0 == nil { model.opened = nil } }),
                   onDismiss: model.closed) { SchemePreview(opened: $0) }
            .alert("双拼方案", isPresented: Binding(get: { model.message != nil && model.opened == nil && here }, set: { if !$0 { model.message = nil } })) {
                Button("好") {}
            } message: { Text(model.message ?? "") }
            .alert("「\(model.added?.said ?? "")」加好了，现在就用？",
                   isPresented: Binding(get: { model.added != nil && model.opened == nil && here }, set: { if !$0 { model.added = nil } }), presenting: model.added) { s in
                Button("使用") { model.use(s.stored) }
                Button("以后再说", role: .cancel) {}
            }
            .sheet(isPresented: Binding(get: { model.exported != nil && !outside }, set: { if !$0 { model.exported = nil } })) {
                if let url = model.exported { ShareSheet(url: url) }
            }
            .onAppear { model.pages += outside ? 0 : 1 }
            .onDisappear { model.pages -= outside ? 0 : 1 }
    }

    // both are there while the page is over the first one: the page alone asks then
    private var here: Bool { outside == (model.pages == 0) }
}

/// 键位图: the letter rows, each key its initial and finals.
private struct SchemeKeysView: View {
    let map: SchemeMap
    // the finals of the fullest key, a line each: every key is as tall as it asks
    private var lines: Int { max(2, map.rows.joined().map { $0.finals.split(separator: " ").count }.max() ?? 0) }
    private var tall: CGFloat { CGFloat(18 + 11 * lines) }

    // every key as wide as the longest row leaves it, 乱序17's six to a row wider
    private func wide(in all: CGFloat) -> CGFloat {
        let most = map.rows.map(\.count).max() ?? 1
        return max(0, min(most > 6 ? 34 : 56, (all - 3 * CGFloat(most - 1)) / CGFloat(most)))
    }

    var body: some View {
        VStack(spacing: 4) {
            GeometryReader { all in
                VStack(spacing: 4) {
                    ForEach(Array(map.rows.enumerated()), id: \.offset) { _, row in
                        HStack(spacing: 3) {
                            ForEach(row, id: \.key) { k in
                                VStack(spacing: 0) {
                                    Text(k.initials.isEmpty ? k.key : "\(k.key) \(k.initials)").font(.caption2.bold())
                                    Text(k.finals.replacingOccurrences(of: " ", with: "\n")).font(.system(size: 9)).foregroundStyle(.secondary)
                                        .multilineTextAlignment(.center).lineLimit(lines)
                                }
                                .lineLimit(1)
                                .minimumScaleFactor(0.6)
                                .frame(width: wide(in: all.size.width), height: tall)
                                .overlay(RoundedRectangle(cornerRadius: 4).stroke(Color.secondary.opacity(0.4)))
                                .accessibilityElement(children: .combine)
                            }
                        }
                    }
                }
                .frame(maxWidth: .infinity)
            }
            .frame(height: max(0, CGFloat(map.rows.count) * (tall + 4) - 4))
            if !map.zero.isEmpty {
                Text("零声母：\(map.zero)").font(.footnote).foregroundStyle(.secondary).frame(maxWidth: .infinity, alignment: .leading)
            }
        }
    }
}

/// A file before it is imported.
private struct SchemePreview: View {
    let opened: SchemeModel.Opened
    @State private var name: String
    @Environment(\.dismiss) private var dismiss

    init(opened: SchemeModel.Opened) {
        self.opened = opened
        _name = State(initialValue: opened.look.name)
    }

    var body: some View {
        let l = opened.look
        Pages {
            Form {
                Section { TextField("方案名称", text: $name).accessibilityIdentifier("scheme-name") }
                Section { SchemeKeysView(map: l.map) }
                Section {
                    ForEach([l.sameAs?.said, l.twin?.said].compactMap { $0 } + l.notes, id: \.self) { Text($0).font(.footnote) }
                }
                Section {
                    if let twin = l.twin {
                        answer("替换") { SchemeModel.shared.keep(opened, name: name, over: twin.stored) }
                        answer("另存一份") { SchemeModel.shared.keep(opened, name: name, over: "") }
                    } else if let same = l.sameAs {
                        answer("直接用\(schemeName(userDir: Schemes.dir, stored: same.stored))") { SchemeModel.shared.use(same.stored) }
                        answer("仍然导入") { SchemeModel.shared.keep(opened, name: name, over: "") }
                    } else {
                        answer("导入") { SchemeModel.shared.keep(opened, name: name, over: "") }
                    }
                }
            }
            .navigationTitle("导入这个方案？")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .cancellationAction) { Button("取消") { dismiss() } } }
        }
    }

    private func answer(_ title: String, _ act: @escaping () -> Void) -> some View {
        Button(title) {
            SchemeModel.shared.later = act
            dismiss()
        }
        .accessibilityIdentifier("scheme-\(title)")
    }
}

/// 现成的方案 not added yet.
private struct ReadySchemes: View {
    @State private var ready: [SchemeNamed] = []
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        Pages {
            List {
                if ready.isEmpty { Text("都加过了").foregroundStyle(.secondary) }
                ForEach(ready, id: \.stored) { r in
                    Button(r.said) {
                        SchemeModel.shared.later = { SchemeModel.shared.add(ready: r.stored) }
                        dismiss()
                    }
                    .accessibilityIdentifier("scheme-ready-\(r.stored)")
                }
            }
            .navigationTitle("现成的方案")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .cancellationAction) { Button("取消") { dismiss() } } }
            .onAppear { ready = schemeReadyMade(userDir: Schemes.dir) }
        }
    }
}

/// A box to type in; what [save] answers is wrong with it is said over it, and what was typed stays.
private struct SchemeText: View {
    let title: String
    let hint: String
    let done: String
    let lines: Bool
    let save: (String) -> String?
    @State private var text: String
    @State private var wrong: String?
    @Environment(\.dismiss) private var dismiss

    init(title: String, hint: String, start: String, done: String, lines: Bool = true, save: @escaping (String) -> String?) {
        (self.title, self.hint, self.done, self.lines, self.save) = (title, hint, done, lines, save)
        _text = State(initialValue: start)
    }

    var body: some View {
        Pages {
            Form {
                if let wrong { Text(wrong).foregroundStyle(.red).accessibilityIdentifier("scheme-wrong") }
                if lines {
                    Section {
                        TextEditor(text: $text)
                            .font(.system(.footnote, design: .monospaced))
                            .frame(minHeight: 320)
                            .accessibilityIdentifier("scheme-text")
                    } footer: { Text(hint) }
                } else {
                    TextField(hint, text: $text).accessibilityIdentifier("scheme-name")
                }
            }
            .navigationTitle(title)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("取消") { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button(done) {
                        wrong = save(text)
                        if wrong == nil { dismiss() }
                    }
                    .accessibilityIdentifier("scheme-done")
                }
            }
        }
    }
}
