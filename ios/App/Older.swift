import SwiftUI

// What SwiftUI got after iOS 15, the oldest the app runs on: the system's where it is there, else the plain older way.

/// NavigationStack. On 16 too the older one: `opening` below has nothing else to push with there.
struct Pages<Content: View>: View {
    @ViewBuilder let content: () -> Content

    var body: some View {
        if #available(iOS 17, *) {
            NavigationStack(root: content)
        } else {
            NavigationView(content: content).navigationViewStyle(.stack)
        }
    }
}

extension View {
    /// onChange(of:) with the new value. Before 17 the action runs as it was before the change: what it needs of the
    /// new is the value given it, and @State.
    @ViewBuilder
    func changed<V: Equatable>(_ value: V, _ action: @escaping (V) -> Void) -> some View {
        if #available(iOS 17, *) {
            onChange(of: value) { _, new in action(new) }
        } else {
            onChange(of: value, perform: action)
        }
    }

    /// navigationDestination(item:)
    @ViewBuilder
    func opening<Item: Hashable, Page: View>(_ item: Binding<Item?>, @ViewBuilder page: @escaping (Item) -> Page) -> some View {
        if #available(iOS 17, *) {
            navigationDestination(item: item, destination: page)
        } else {
            background(
                NavigationLink(isActive: Binding(get: { item.wrappedValue != nil }, set: { if !$0 { item.wrappedValue = nil } })) {
                    if let now = item.wrappedValue { page(now) }
                } label: { EmptyView() }
                .hidden()
            )
        }
    }

    /// pickerStyle(.navigationLink); in a form before 16 it is the picker's own style
    @ViewBuilder
    func pickedOnItsPage() -> some View {
        if #available(iOS 16, *) { pickerStyle(.navigationLink) } else { self }
    }

    /// lineLimit(2...5)
    @ViewBuilder
    func twoToFiveLines() -> some View {
        if #available(iOS 16, *) { lineLimit(2...5) } else { self }
    }

    /// lineLimit(_: ClosedRange)
    @ViewBuilder
    func lines(_ range: ClosedRange<Int>) -> some View {
        if #available(iOS 16, *) { lineLimit(range) } else { self }
    }

    /// presentationDetents([.medium]); a full sheet before 16
    @ViewBuilder
    func halfSheet() -> some View {
        if #available(iOS 16, *) { presentationDetents([.medium]) } else { self }
    }

    /// alert(_:isPresented:actions:message:) with a TextField in it; an alert draws none before 16, where a small sheet
    /// has the field and the same choices, each closing it.
    @ViewBuilder
    func askingText<Field: View>(_ title: String, isPresented: Binding<Bool>, message: String = "",
                                 @ViewBuilder field: @escaping () -> Field, choices: @escaping () -> [AskChoice]) -> some View {
        if #available(iOS 16, *) {
            alert(title, isPresented: isPresented) {
                field()
                ForEach(Array(choices().enumerated()), id: \.offset) { _, c in
                    Button(c.title, role: c.role, action: c.act).disabled(c.off)
                }
            } message: {
                if !message.isEmpty { Text(message) }
            }
        } else {
            sheet(isPresented: isPresented) {
                AskSheet(title: title, message: message, field: field, choices: choices) { isPresented.wrappedValue = false }
            }
        }
    }
}

/// One of [View.askingText]'s buttons.
struct AskChoice {
    let title: String
    var role: ButtonRole?
    var off = false
    var act: () -> Void = {}
}

private struct AskSheet<Field: View>: View {
    let title: String
    let message: String
    let field: () -> Field
    let choices: () -> [AskChoice]
    let close: () -> Void

    var body: some View {
        NavigationView {
            Form {
                Section {
                    field()
                } footer: {
                    if !message.isEmpty { Text(message) }
                }
                Section {
                    ForEach(Array(choices().enumerated()), id: \.offset) { _, c in
                        Button(c.title, role: c.role) {
                            c.act()
                            close()
                        }
                        .disabled(c.off)
                    }
                }
            }
            .navigationTitle(title)
            .navigationBarTitleDisplayMode(.inline)
        }
        .navigationViewStyle(.stack)
    }
}

/// TextField(axis: .vertical); before 16 a TextEditor, as the one-line field loses a phrase's line breaks.
struct GrowingField: View {
    let title: String
    @Binding var text: String

    init(_ title: String, text: Binding<String>) {
        self.title = title
        _text = text
    }

    var body: some View {
        if #available(iOS 16, *) {
            TextField(title, text: $text, axis: .vertical)
        } else {
            TextEditor(text: $text)
                .frame(minHeight: 64)
                .accessibilityLabel(title)
                .overlay(alignment: .topLeading) {
                    if text.isEmpty {
                        Text(title).foregroundColor(Color(.placeholderText)).padding(.vertical, 8).padding(.horizontal, 5).allowsHitTesting(false)
                    }
                }
        }
    }
}

/// [detail] at the line's end, or under [text] where there is no room (ViewThatFits); before 16 always under.
struct BesideOrUnder: View {
    let text: Text
    let detail: Text

    var body: some View {
        if #available(iOS 16, *) {
            ViewThatFits(in: .horizontal) {
                HStack {
                    text
                    Spacer()
                    detail
                }
                under
            }
        } else {
            under
        }
    }

    private var under: some View {
        VStack(alignment: .leading) {
            text
            detail
        }
    }
}
