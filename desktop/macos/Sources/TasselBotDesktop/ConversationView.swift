import SwiftUI

struct TeammateWorkspace: View {
    let teammate: Teammate
    let refresh: () async -> Void
    @ViewState private var conversations: [Conversation] = []
    @ViewState private var selected: String?
    @ViewState private var editing = false
    @ViewState private var renaming = false
    @ViewState private var title = ""
    @ViewState private var error: String?
    @ViewState private var busy = false
    @ViewState private var hasMore = false

    var body: some View {
        HSplitView {
            VStack(alignment: .leading, spacing: 0) {
                HStack {
                    Text("Conversations").font(.headline).accessibilityAddTraits(.isHeader)
                    Spacer()
                    Button {
                        Task { await create() }
                    } label: {
                        Image(systemName: "square.and.pencil")
                    }
                    .buttonStyle(.borderless)
                    .accessibilityLabel("New conversation")
                    .keyboardShortcut("n", modifiers: .command)
                    .disabled(teammate.archived || busy)
                }
                .padding(12)
                List(selection: $selected) {
                    ForEach(conversations) { conversation in
                        Label(conversation.title, systemImage: conversation.archived ? "archivebox" : "bubble")
                            .lineLimit(2)
                            .tag(conversation.id)
                    }
                    if hasMore {
                        Button("Load More") { Task { await load(more: true) } }
                            .buttonStyle(.borderless)
                    }
                }
                .listStyle(.sidebar)
            }
            .frame(minWidth: 155, idealWidth: 185, maxWidth: 215)

            VStack(spacing: 0) {
                HStack(spacing: DesktopLayout.gap) {
                    Image(systemName: teammate.profile.avatar)
                        .font(.title2)
                        .frame(width: 36, height: 36)
                        .background(.quaternary, in: RoundedRectangle(cornerRadius: DesktopLayout.corner))
                        .accessibilityHidden(true)
                    VStack(alignment: .leading, spacing: 3) {
                        Text(teammate.profile.name).font(.headline).accessibilityAddTraits(.isHeader)
                        Text(teammate.profile.role.isEmpty ? teammate.status : teammate.profile.role)
                            .font(.caption).foregroundStyle(.secondary).lineLimit(1)
                    }
                    Spacer()
                    Button {
                        editing = true
                    } label: {
                        Image(systemName: "slider.horizontal.3")
                    }
                    .help("Teammate settings")
                    .accessibilityLabel("Teammate settings")
                    .disabled(teammate.archived)
                    if let conversation = current, !conversation.archived, !teammate.archived {
                        Menu {
                            Button("Rename Conversation") {
                                title = conversation.title
                                renaming = true
                            }
                            Button("Archive Conversation") {
                                Task { await update(conversation, type: "archive_conversation") }
                            }
                        } label: {
                            Image(systemName: "ellipsis.circle")
                        }
                        .accessibilityLabel("Conversation actions")
                        .menuStyle(.borderlessButton)
                        .fixedSize()
                    }
                }
                .padding(.horizontal, DesktopLayout.inset)
                .padding(.vertical, 12)
                Divider()
                if let error { IssueBanner(message: error) { Task { await load() } } }
                if let conversation = current {
                    ConversationView(conversation: conversation, teammate: teammate)
                        .id(conversation.id)
                } else {
                    EmptyPane(title: "Start a conversation", icon: "bubble",
                              detail: teammate.archived ? "Archived conversations appear in the list." : "Use New Conversation to send your first message.")
                }
            }
            .frame(minWidth: 320)
        }
        .sheet(isPresented: $editing) {
            TeammateEditor(teammate: teammate) { _ in
                editing = false
                Task { await refresh() }
            }
        }
        .alert("Rename Conversation", isPresented: $renaming) {
            TextField("Conversation name", text: $title)
            Button("Cancel", role: .cancel) {}
            Button("Save") {
                guard let current else { return }
                let name = title
                Task { await update(current, type: "rename_conversation", title: name) }
            }
        }
        .task { await load() }
    }

    private var current: Conversation? { conversations.first { $0.id == selected } }

    @MainActor
    private func load(more: Bool = false) async {
        do {
            var fields: [String: Any] = ["teammate_id": teammate.id]
            if more, let last = conversations.last {
                fields["before"] = ["id": last.id, "updated_at": last.updatedAt]
            }
            let response: ConversationsPayload = try await RuntimeClient.call("list_conversations", fields)
            let new = response.conversations
            conversations = more ? conversations + new.filter { item in !conversations.contains { $0.id == item.id } } : new
            hasMore = new.count == 50
            if selected == nil { selected = conversations.first?.id }
            error = nil
        } catch {
            self.error = error.localizedDescription
        }
    }

    @MainActor
    private func create() async {
        busy = true
        defer { busy = false }
        do {
            let response: ConversationPayload = try await RuntimeClient.call("create_conversation", [
                "teammate_id": teammate.id, "title": "New Conversation",
            ])
            conversations.insert(response.conversation, at: 0)
            selected = response.conversation.id
            error = nil
        } catch {
            self.error = error.localizedDescription
        }
    }

    @MainActor
    private func update(_ conversation: Conversation, type: String, title: String? = nil) async {
        do {
            var fields = ["conversation_id": conversation.id]
            fields["title"] = title
            let response: ConversationPayload = try await RuntimeClient.call(type, fields)
            if let index = conversations.firstIndex(where: { $0.id == conversation.id }) {
                conversations[index] = response.conversation
            }
            error = nil
        } catch {
            self.error = error.localizedDescription
        }
    }
}

private struct TranscriptBottom: PreferenceKey {
    static let defaultValue: CGFloat = 0
    static func reduce(value: inout CGFloat, nextValue: () -> CGFloat) { value = nextValue() }
}

struct ConversationView: View {
    let conversation: Conversation
    let teammate: Teammate
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @ViewFocus private var composerFocused: Bool
    @ViewState private var messages: [ChatMessage] = []
    @ViewState private var draft = ""
    @ViewState private var pendingSend: (id: String, text: String)?
    @ViewState private var pendingRepeat: (id: String, message: String)?
    @ViewState private var error: String?
    @ViewState private var loading = true
    @ViewState private var busy = false
    @ViewState private var hasOlder = false
    @ViewState private var pinnedToBottom = true
    @ViewState private var scrollRequest = 0
    @ViewState private var watching = true
    @ViewState private var objective = false

    var body: some View {
        VStack(spacing: 0) {
            HStack {
                Text(conversation.title).font(.subheadline.weight(.medium)).lineLimit(1)
                Spacer()
                if teammate.profile.markerEnabled && !readOnly {
                    Button("New Marker Objective", systemImage: "flag") { objective = true }
                        .controlSize(.small)
                }
            }
            .padding(.horizontal, DesktopLayout.inset)
            .padding(.vertical, 8)
            Divider()
            if let error {
                IssueBanner(message: error) { Task { await load() } }
            }
            if loading && messages.isEmpty {
                ProgressView("Loading conversation").frame(maxWidth: .infinity, maxHeight: .infinity)
            } else if messages.isEmpty {
                EmptyPane(title: "No messages yet", icon: "text.bubble",
                          detail: "Messages you send here stay with this conversation.")
            } else {
                transcript
            }
            Divider()
            if readOnly {
                Label("Archived conversation", systemImage: "archivebox")
                    .font(.callout).foregroundStyle(.secondary)
                    .padding(DesktopLayout.gap)
            } else {
                composer
            }
        }
        .task { await load() }
        .task(id: watchID) {
            if let active, watching { await watch(active) }
        }
        .sheet(isPresented: $objective) {
            MarkerObjectiveEditor(conversation: conversation)
        }
    }

    private var readOnly: Bool { conversation.archived || teammate.archived }
    private var active: ChatMessage? { messages.last(where: \.streaming) }
    private var watchID: String? { watching ? active?.id : nil }

    private var transcript: some View {
        GeometryReader { size in
            ScrollViewReader { reader in
                ScrollView {
                    LazyVStack(alignment: .leading, spacing: 20) {
                        if hasOlder {
                            Button("Load Earlier Messages") {
                                let anchor = messages.first?.id
                                Task {
                                    await load(older: true)
                                    if let anchor { reader.scrollTo(anchor, anchor: .top) }
                                }
                            }
                            .disabled(loading)
                            .frame(maxWidth: .infinity)
                        }
                        ForEach(messages) { message in
                            MessageRow(message: message, name: teammate.profile.name)
                                .id(message.id)
                            if message.id == messages.last?.id, !message.streaming,
                               message.role == "assistant", !readOnly {
                                Button(message.status == "completed" ? "Regenerate" : "Retry",
                                       systemImage: "arrow.counterclockwise") {
                                    Task { await repeatReply(message) }
                                }
                                .controlSize(.small)
                                .disabled(busy)
                            }
                        }
                        Color.clear.frame(height: 1)
                            .background(GeometryReader { geometry in
                                Color.clear.preference(key: TranscriptBottom.self,
                                    value: geometry.frame(in: .named("transcript")).maxY)
                            })
                            .id("transcript-end")
                            .accessibilityHidden(true)
                    }
                    .frame(maxWidth: DesktopLayout.readingWidth)
                    .padding(DesktopLayout.inset)
                    .frame(maxWidth: .infinity)
                }
                .coordinateSpace(name: "transcript")
                .onAppear { reader.scrollTo("transcript-end", anchor: .bottom) }
                .onPreferenceChange(TranscriptBottom.self) { bottom in
                    if bottom != 0 { pinnedToBottom = bottom <= size.size.height + 90 }
                }
                .onChange(of: messages.last) { _ in
                    if pinnedToBottom { reader.scrollTo("transcript-end", anchor: .bottom) }
                }
                .onChange(of: scrollRequest) { _ in
                    reader.scrollTo("transcript-end", anchor: .bottom)
                }
                .overlay(alignment: .bottomTrailing) {
                    if !pinnedToBottom {
                        Button {
                            if reduceMotion {
                                reader.scrollTo("transcript-end", anchor: .bottom)
                            } else {
                                withAnimation(.easeOut(duration: 0.18)) {
                                    reader.scrollTo("transcript-end", anchor: .bottom)
                                }
                            }
                        } label: {
                            Label("Latest Message", systemImage: "arrow.down")
                        }
                        .padding(DesktopLayout.gap)
                    }
                }
            }
        }
    }

    private var composer: some View {
        HStack(alignment: .bottom, spacing: DesktopLayout.gap) {
            TextField("Message \(teammate.profile.name)", text: $draft, axis: .vertical)
                .textFieldStyle(.plain)
                .lineLimit(1...6)
                .focused($composerFocused)
                .padding(10)
                .background(.quaternary.opacity(0.35), in: RoundedRectangle(cornerRadius: DesktopLayout.corner))
                .accessibilityIdentifier("conversation.composer")
            if let active {
                Button("Stop", systemImage: "stop.fill") { Task { await stop(active) } }
                    .keyboardShortcut(".", modifiers: .command)
            } else {
                Button("Send", systemImage: "arrow.up") { Task { await send() } }
                    .buttonStyle(.borderedProminent)
                    .keyboardShortcut(.return, modifiers: .command)
                    .disabled(busy || draft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
            }
        }
        .padding(DesktopLayout.gap)
        .frame(maxWidth: DesktopLayout.readingWidth)
        .frame(maxWidth: .infinity)
    }

    @MainActor
    private func load(older: Bool = false) async {
        loading = true
        defer { loading = false }
        do {
            var fields: [String: Any] = ["conversation_id": conversation.id]
            if older, let first = messages.first { fields["before_position"] = first.position }
            let response: MessagesPayload = try await RuntimeClient.call("list_messages", fields)
            if older {
                messages = response.messages + messages
                hasOlder = response.hasOlder
            } else {
                var transcript = Dictionary(uniqueKeysWithValues: messages.map { ($0.id, $0) })
                for message in response.messages where (transcript[message.id]?.revision ?? 0) <= message.revision {
                    transcript[message.id] = message
                }
                if messages.isEmpty { hasOlder = response.hasOlder }
                messages = transcript.values.sorted { $0.position < $1.position }
            }
            watching = true
            error = nil
        } catch {
            self.error = error.localizedDescription
        }
    }

    @MainActor
    private func send() async {
        guard !busy, active == nil, !draft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else { return }
        busy = true
        defer { busy = false }
        let text = draft
        let id = pendingSend?.text == text ? pendingSend!.id : UUID().uuidString.lowercased()
        pendingSend = (id, text)
        do {
            let _: MessagePayload = try await RuntimeClient.call("send_message", [
                "conversation_id": conversation.id, "message_id": id, "parts": [["type": "text", "text": text]],
            ])
            if draft == text { draft = "" }
            pendingSend = nil
            pinnedToBottom = true
            await load()
            scrollRequest += 1
            composerFocused = true
        } catch {
            self.error = error.localizedDescription
        }
    }

    @MainActor
    private func repeatReply(_ message: ChatMessage) async {
        guard !busy else { return }
        busy = true
        defer { busy = false }
        let id = pendingRepeat?.message == message.id ? pendingRepeat!.id : UUID().uuidString.lowercased()
        pendingRepeat = (id, message.id)
        do {
            let response: MessagePayload = try await RuntimeClient.call("repeat_message", [
                "message_id": message.id, "attempt_id": id,
                "mode": message.status == "completed" ? "regenerate" : "retry",
            ])
            pendingRepeat = nil
            merge(response.message)
            error = nil
        } catch {
            self.error = error.localizedDescription
        }
    }

    @MainActor
    private func stop(_ message: ChatMessage) async {
        do {
            let result: MessagePayload = try await RuntimeClient.call("stop_message", ["message_id": message.id])
            merge(result.message)
        } catch { self.error = error.localizedDescription }
    }

    @MainActor
    private func watch(_ message: ChatMessage) async {
        var latest = message
        while latest.streaming && !Task.isCancelled {
            do {
                let response: MessagePayload = try await RuntimeClient.call("watch_message", [
                    "message_id": latest.id, "after_revision": latest.revision,
                ])
                if Task.isCancelled { return }
                latest = response.message
                merge(latest)
            } catch {
                if !Task.isCancelled {
                    self.error = error.localizedDescription
                    watching = false
                }
                return
            }
        }
    }

    private func merge(_ message: ChatMessage) {
        if let index = messages.firstIndex(where: { $0.id == message.id }) {
            if messages[index].revision < message.revision { messages[index] = message }
        } else {
            messages.append(message)
        }
    }
}

private struct MessageRow: View {
    let message: ChatMessage
    let name: String

    var body: some View {
        VStack(alignment: .leading, spacing: 7) {
            HStack(spacing: 8) {
                Text(message.role == "user" ? "You" : name)
                    .font(.subheadline.weight(.semibold))
                    .accessibilityAddTraits(.isHeader)
                if message.streaming {
                    Text("Responding").font(.caption).foregroundStyle(.secondary)
                } else if message.status != "completed" {
                    Text(statusTitle(message.status)).font(.caption).foregroundStyle(.secondary)
                }
                if message.replacesId != nil {
                    Text("New attempt").font(.caption).foregroundStyle(.secondary)
                }
            }
            if message.streaming && message.text.isEmpty {
                ProgressView().controlSize(.small).accessibilityLabel("Waiting for model response")
            } else if message.role == "user" || message.streaming {
                Text(verbatim: message.text).textSelection(.enabled)
                    .frame(maxWidth: .infinity, alignment: .leading)
            } else {
                MarkdownReply(source: message.text)
            }
            if let error = message.error {
                Text(error).font(.callout).foregroundStyle(.secondary).textSelection(.enabled)
            }
            if let source = message.attribution, !message.streaming {
                let usage = source.outputTokens.map { " · \($0) output tokens" } ?? ""
                let finish = source.finishReason == "token_limit" ? " · Output limit reached" : ""
                Text("\(source.modelId)\(usage)\(finish)")
                    .font(.caption).foregroundStyle(.secondary).textSelection(.enabled)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(message.role == "user" ? 12 : 0)
        .background {
            if message.role == "user" {
                RoundedRectangle(cornerRadius: DesktopLayout.corner).fill(.quaternary.opacity(0.55))
            }
        }
    }
}

private struct MarkdownReply: View {
    let source: String

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            ForEach(Array(blocks.enumerated()), id: \.offset) { _, block in
                if block.code {
                    ScrollView(.horizontal) {
                        Text(verbatim: block.text)
                            .font(.system(.body, design: .monospaced))
                            .textSelection(.enabled)
                            .padding(10)
                    }
                    .background(.quaternary.opacity(0.6), in: RoundedRectangle(cornerRadius: DesktopLayout.corner))
                    .accessibilityLabel("Code block")
                } else {
                    let parsed = try? AttributedString(markdown: block.text, options: .init(interpretedSyntax: .inlineOnlyPreservingWhitespace))
                    Text(parsed ?? AttributedString(block.text))
                        .textSelection(.enabled)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
            }
        }
    }

    private var blocks: [(code: Bool, text: String)] {
        var result: [(Bool, String)] = []
        var lines: [String] = []
        var code = false
        for line in source.components(separatedBy: "\n") {
            if line.hasPrefix("```") {
                if !lines.isEmpty { result.append((code, lines.joined(separator: "\n"))) }
                lines.removeAll(keepingCapacity: true)
                code.toggle()
            } else {
                lines.append(line)
            }
        }
        if !lines.isEmpty { result.append((code, lines.joined(separator: "\n"))) }
        return result
    }
}
