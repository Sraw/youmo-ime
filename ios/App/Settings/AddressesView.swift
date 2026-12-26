import SwiftUI

/// 网址和邮箱: Android's AddressSettingsFragment. The two lists the bar offers in an address's field, whether email
/// addresses typed are remembered, and those remembered, each forgotten here; the book is kept's file the keyboard
/// learns into (KeyboardAddresses).
struct AddressesView: View {
    static let emailKey = "address_email_suffixes", urlKey = "address_url_suffixes", rememberKey = "address_remember"
    static var book: String? { Shared.container?.appendingPathComponent("addresses", isDirectory: true).path }

    @State private var lists = AddressesView.stored()
    @State private var remember = Shared.settings?.object(forKey: AddressesView.rememberKey) as? Bool ?? true
    @State private var remembered: [RememberedAddress] = []
    @State private var forgetting: String?
    @State private var forgettingAll = false
    @State private var problem: String?
    @Environment(\.scenePhase) private var phase

    static func stored() -> AddressSuffixes {
        addressSuffixes(email: Shared.settings?.string(forKey: emailKey), url: Shared.settings?.string(forKey: urlKey))
    }

    #if DEBUG
    /// The book's remembered addresses in place of what is there (`-testAddresses "2<tab>a@b.cn"`), as the keyboard
    /// would have learned them.
    static func seed(_ addresses: String?) {
        guard let addresses, let book else { return }
        try? putAddressData(dir: book, data: AddressData(counts: "", addresses: addresses), merge: false)
    }
    #endif

    var body: some View {
        Form {
            Section {
                Text("按列表的顺序显示在候选栏，用得多的排前面。在列表里向左滑动一项删掉，拖动一项调顺序")
                    .font(.subheadline).foregroundStyle(.secondary)
                NavigationLink { AddressSuffixesView(email: true) } label: {
                    SettingLabel(title: "邮箱后缀", summary: lists.email.map { "@" + $0 }.joined(separator: "  "))
                }
                .accessibilityIdentifier("addressEmail")
                .searched("address_email_suffixes")
                NavigationLink { AddressSuffixesView(email: false) } label: {
                    SettingLabel(title: "网址后缀", summary: lists.url.joined(separator: "  "))
                }
                .accessibilityIdentifier("addressUrl")
                .searched("address_url_suffixes")
                Toggle(isOn: Binding(get: { remember }, set: {
                    remember = $0
                    Shared.settings?.set($0, forKey: Self.rememberKey)
                })) {
                    SettingLabel(title: "记住打过的邮箱地址",
                                 summary: "在邮箱框里按已打的开头再给出，排在后缀前面。关掉后不给也不记，已记住的留着，再打开就回来；要删掉用「全部清空」。iPhone 不告诉键盘哪个框是无痕的，那里打的也会记")
                }
                .accessibilityIdentifier("addressRemember")
                .searched("address_remember")
            }
            Section("记住的邮箱地址") {
                if remembered.isEmpty {
                    Text("还没有").foregroundStyle(.secondary).accessibilityIdentifier("addressNone")
                } else {
                    ForEach(remembered, id: \.address) { a in
                        Button(a.address) { forgetting = a.address }
                            .foregroundStyle(.primary)
                            .accessibilityIdentifier("addressRemembered-\(a.address)")
                    }
                    Button("全部清空") { forgettingAll = true }.accessibilityIdentifier("addressForgetAll")
                }
            }
        }
        .navigationTitle("网址和邮箱")
        .navigationBarTitleDisplayMode(.inline)
        .onAppear {
            lists = Self.stored()
            listRemembered()
        }
        // typed in another app meanwhile
        .changed(phase) { if $0 == .active { listRemembered() } }
        .telling($problem)
        .alert(forgetting ?? "", isPresented: Binding(get: { forgetting != nil }, set: { if !$0 { forgetting = nil } }),
               presenting: forgetting) { a in
            Button("删除", role: .destructive) { forget(a) }
            Button("取消", role: .cancel) {}
        }
        .alert("全部清空", isPresented: $forgettingAll) {
            Button("删除", role: .destructive) { forget(nil) }
            Button("取消", role: .cancel) {}
        } message: { Text("删掉记住的全部 \(remembered.count) 个地址？") }
    }

    private func listRemembered() {
        guard let book = Self.book else { return }
        do { remembered = try addressesRemembered(dir: book) } catch {
            Shared.log.error("addresses not read: \(String(describing: error), privacy: .public)")
            remembered = []
        }
    }

    private func forget(_ address: String?) {
        guard let book = Self.book else { return }
        do { try forgetAddresses(dir: book, address: address) } catch {
            Shared.log.error("addresses not forgotten: \(String(describing: error), privacy: .public)")
            // once the question is gone: an alert asked for while it leaves may never show
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.4) { problem = "没能删除，请稍后再试" }
        }
        listRemembered()
    }
}

/// 邮箱后缀 or 网址后缀: Android's AddressSuffixesFragment, saved as each change is made.
struct AddressSuffixesView: View {
    let email: Bool

    @State private var entries: [String] = []
    @State private var adding = false
    @State private var typed = ""
    @State private var resetting = false
    // the last one deleted and where it was, for the bar's 撤销 (Android's 已移除 snackbar)
    @State private var removed: (at: Int, entry: String, shown: Date)?

    private var key: String { email ? AddressesView.emailKey : AddressesView.urlKey }
    private var title: String { email ? "邮箱后缀" : "网址后缀" }
    private func entry(_ typed: String) -> String? { email ? addressEmailEntry(typed: typed) : addressUrlEntry(typed: typed) }
    private func shown(_ entry: String) -> String { email ? "@" + entry : entry }

    private func remove(_ offsets: IndexSet) {
        guard let at = offsets.first else { return }
        let entry = entries[at], shown = Date()
        entries.remove(atOffsets: offsets)
        save()
        removed = (at, entry, shown)
        DispatchQueue.main.asyncAfter(deadline: .now() + 4) { if removed?.shown == shown { removed = nil } }
    }

    private func removedBar(_ entry: String) -> some View {
        HStack {
            Text("已移除 \(shown(entry))")
            Spacer()
            Button("撤销") {
                if let r = removed, !entries.contains(r.entry) {
                    entries.insert(r.entry, at: min(r.at, entries.count))
                    save()
                }
                removed = nil
            }
            .accessibilityIdentifier("suffixUndo")
        }
        .padding()
        .background(.thinMaterial, in: RoundedRectangle(cornerRadius: 12))
        .padding()
    }

    var body: some View {
        List {
            ForEach(entries, id: \.self) { e in
                Text(shown(e)).accessibilityIdentifier("suffix-\(e)")
            }
            .onDelete(perform: remove)
            .onMove { entries.move(fromOffsets: $0, toOffset: $1); save() }
        }
        .navigationTitle(title)
        .navigationBarTitleDisplayMode(.inline)
        .overlay(alignment: .bottom) { if let removed { removedBar(removed.entry) } }
        .toolbar {
            ToolbarItemGroup(placement: .topBarTrailing) {
                Button {
                    typed = ""
                    adding = true
                } label: { Image(systemName: "plus") }
                .accessibilityLabel("添加")
                .accessibilityIdentifier("suffixAdd")
                Menu {
                    Button("重置") { resetting = true }.accessibilityIdentifier("suffixReset")
                } label: { Image(systemName: "ellipsis.circle") }
                .accessibilityLabel("更多")
                .accessibilityIdentifier("suffixMore")
            }
        }
        .onAppear {
            let lists = AddressesView.stored()
            entries = email ? lists.email : lists.url
        }
        .askingText(title, isPresented: $adding) {
            TextField(email ? "如 company.com" : "如 .io", text: $typed)
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
                .keyboardType(.URL)
                .accessibilityIdentifier("suffixField")
        } choices: {
            [
                AskChoice(title: "取消", role: .cancel),
                // each once
                AskChoice(title: "确定", off: entry(typed).map { entries.contains($0) } ?? true) {
                    if let e = entry(typed), !entries.contains(e) { entries.append(e); save() }
                },
            ]
        }
        .alert("重置", isPresented: $resetting) {
            Button("取消", role: .cancel) {}
            Button("确定") {
                let given = addressSuffixes(email: nil, url: nil)
                entries = email ? given.email : given.url
                save()
            }
        } message: { Text("把列表恢复成默认的样子？") }
    }

    private func save() {
        Shared.settings?.set(addressSuffixesText(list: entries), forKey: key)
    }
}
