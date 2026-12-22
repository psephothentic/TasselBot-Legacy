import SwiftUI

struct TeammateWorkspace: View {
    let teammate: Teammate
    let sync: WorkspaceSync
    let refresh: () async -> Void
    @ViewState private var directory = ConversationDirectory()
    @ViewState private var selectedOutsidePage: Conversation?
    @ViewState private var loadingMore = false
    @ViewState private var selected: String?
    @ViewState private var editing = false
    @ViewState private var renaming = false
    @ViewState private var renameTarget: Conversation?
    @ViewState private var title = ""
    @ViewState private var error: String?
    @ViewState private var busy = false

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
                    .disabled(teammate.archived || busy || !directoryAvailable)
                }
                .padding(12)
                List(selection: $selected) {
                    if let selectedOutsidePage, selectedOutsidePage.id == selected,
                       !directory.rows.contains(where: { $0.id == selectedOutsidePage.id }) {
                        conversationRow(selectedOutsidePage)
                    }
                    ForEach(directory.rows) { conversationRow($0) }
                }
                .listStyle(.sidebar)
                if directory.cursor != nil {
                    Button("Load More Conversations") { Task { await loadMore() } }
                        .buttonStyle(.borderless)
                        .disabled(loadingMore || !directoryAvailable)
                        .padding(8)
                }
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

                }
                .padding(.horizontal, DesktopLayout.inset)
                .padding(.vertical, 12)
                Divider()
                if let error { IssueBanner(message: error) { Task { await load(preservePages: false) } } }
                if let conversation = current {
                    ConversationView(conversation: conversation, teammate: teammate, sync: sync) { record in
                        title = record.title
                        renameTarget = record
                        renaming = true
                    } archive: { record in
                        Task { await update(record, type: "archive_conversation") }
                    }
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
                guard let renameTarget, renameTarget.id == selected else { return }
                let name = title
                Task { await update(renameTarget, type: "rename_conversation", title: name) }
            }
        }
        .task(id: sync) {
            if sync.runtimeID != nil && (!loadingMore || !directoryAvailable) {
                await load(preservePages: true)
            }
        }
    }

    private var directoryAvailable: Bool {
        sync.runtimeID != nil && directory.authority == sync.authority
    }

    private var current: Conversation? {
        directory.rows.first { $0.id == selected }
            ?? selectedOutsidePage.flatMap { $0.id == selected ? $0 : nil }
    }

    private func conversationRow(_ conversation: Conversation) -> some View {
        Label(conversation.title, systemImage: conversation.archived ? "archivebox" : "bubble")
            .lineLimit(2)
            .accessibilityValue(conversation.archived ? "Archived" : "")
            .tag(conversation.id)
    }

    @MainActor
    private func load(preservePages: Bool, selecting preferred: String? = nil) async {
        guard sync.runtimeID != nil else { return }
        let request = directory.beginRefresh()
        let originalSelection = selected
        let wanted = preferred ?? originalSelection
        do {
            let page: ConversationsPayload = try await RuntimeClient.call("list_conversations", ["teammate_id": teammate.id])
            guard directory.request == request, !Task.isCancelled else { return }
            var outside: Conversation?
            if let wanted, !page.conversations.contains(where: { $0.id == wanted }) {
                do {
                    let record: ConversationPayload = try await RuntimeClient.call("get_conversation", ["conversation_id": wanted])
                    if record.conversation.teammateId == teammate.id { outside = record.conversation }
                } catch let failure as RuntimeClientError {
                    guard case .runtime(_, code: "not_found") = failure else { throw failure }
                }
            }
            guard !Task.isCancelled, directory.replace(
                page.conversations, authority: sync.authority, request: request, preservePages: preservePages
            ) else { return }
            if selected == originalSelection {
                selectedOutsidePage = outside
                let found = page.conversations.contains { $0.id == wanted } || outside != nil
                selected = found ? wanted : page.conversations.first?.id
            } else if current == nil, let selected {
                // A click from an older page overlapped replacement. Resolve
                // the new selection instead of falling back to the old one.
                await load(preservePages: true, selecting: selected)
                return
            }
            error = nil
        } catch {
            guard !Task.isCancelled, directory.request == request else { return }
            directory.invalidate()
            self.error = error.localizedDescription
        }
    }

    @MainActor
    private func loadMore() async {
        guard directoryAvailable, !loadingMore, let cursor = directory.cursor else { return }
        loadingMore = true
        defer { loadingMore = false }
        let request = directory.request
        do {
            let page: ConversationsPayload = try await RuntimeClient.call("list_conversations", [
                "teammate_id": teammate.id, "before": ["id": cursor.id, "updated_at": cursor.updatedAt],
            ])
            guard !Task.isCancelled, directory.append(page.conversations, after: cursor, request: request) else { return }
            error = nil
        } catch {
            guard !Task.isCancelled, directory.request == request else { return }
            self.error = error.localizedDescription
        }
    }

    @MainActor
    private func create() async {
        guard directoryAvailable, !busy, !teammate.archived else { return }
        busy = true
        defer { busy = false }
        let originalSelection = selected
        do {
            let response: ConversationPayload = try await RuntimeClient.call("create_conversation", [
                "teammate_id": teammate.id, "title": "New Conversation",
            ])
            await load(preservePages: false, selecting: selected == originalSelection ? response.conversation.id : selected)
        } catch {
            self.error = error.localizedDescription
        }
    }

    @MainActor
    private func update(_ conversation: Conversation, type: String, title: String? = nil) async {
        guard directoryAvailable, !busy, !teammate.archived else { return }
        busy = true
        defer { busy = false }
        do {
            var fields = ["conversation_id": conversation.id]
            fields["title"] = title
            let _: ConversationPayload = try await RuntimeClient.call(type, fields)
            await load(preservePages: false)
        } catch {
            let problem = error.localizedDescription
            await load(preservePages: false)
            self.error = problem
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
    let sync: WorkspaceSync
    let rename: (Conversation) -> Void
    let archive: (Conversation) -> Void
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @ViewFocus private var composerFocused: Bool
    @ViewState private var window = TranscriptWindow()
    @ViewState private var refreshInFlight: UUID?
    @ViewState private var loadingOlder = false
    @ViewState private var draft = ""
    @ViewState private var pendingSend: (id: String, text: String)?
    @ViewState private var pendingRepeat: (id: String, message: String)?
    @ViewState private var error: String?
    @ViewState private var busy = false
    @ViewState private var pinnedToBottom = true
    @ViewState private var historyRestore: HistoryRestore?
    @ViewState private var scrollRequest = 0
    @ViewState private var objective = false

    var body: some View {
        VStack(spacing: 0) {
            HStack {
                Text((window.conversation ?? conversation).title)
                    .font(.subheadline.weight(.medium)).lineLimit(1)
                    .accessibilityAddTraits(.isHeader)
                Spacer()
                if teammate.profile.markerEnabled && canMutate {
                    Button("New Marker Objective", systemImage: "flag") { objective = true }
                        .controlSize(.small)
                }
                if canMutate, let record = window.conversation {
                    Menu {
                        Button("Rename Conversation") { rename(record) }
                        Button("Archive Conversation") { archive(record) }
                    } label: {
                        Image(systemName: "ellipsis.circle")
                    }
                    .accessibilityLabel("Conversation actions")
                    .menuStyle(.borderlessButton)
                    .fixedSize()
                }
            }
            .padding(.horizontal, DesktopLayout.inset)
            .padding(.vertical, 8)
            Divider()
            if let error {
                IssueBanner(message: error) { Task { await load(preserveOlder: false) } }
            }
            if refreshInFlight != nil && messages.isEmpty {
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
        .task(id: sync) {
            if sync.runtimeID == nil {
                window.invalidate()
            } else if !window.isCurrent(sync) || (active == nil && !loadingOlder && !busy) {
                await load(preserveOlder: true)
            }
        }
        .task(id: watchKey) {
            if let active, let watchKey { await watch(active, request: watchKey.request) }
        }
        .sheet(isPresented: $objective) {
            MarkerObjectiveEditor(conversation: conversation)
        }
    }

    private struct WatchKey: Equatable {
        let id: String
        let request: UUID
    }

    private var messages: [ChatMessage] { window.messages }
    private var readOnly: Bool { (window.conversation ?? conversation).archived || teammate.archived }
    private var canMutate: Bool { window.isCurrent(sync) && !readOnly }
    private var active: ChatMessage? { window.active }
    private var watchKey: WatchKey? {
        guard canMutate, refreshInFlight == nil, let active else { return nil }
        return WatchKey(id: active.id, request: window.request)
    }

    private struct HistoryRestore: Equatable {
        let messageID: String
        let request: UUID
    }

    private var transcript: some View {
        GeometryReader { size in
            ScrollViewReader { reader in
                ScrollView {
                    LazyVStack(alignment: .leading, spacing: 20) {
                        if window.hasOlder {
                            Button("Load Earlier Messages") {
                                Task {
                                    if let anchor = await loadOlder() {
                                        historyRestore = HistoryRestore(messageID: anchor, request: window.request)
                                    }
                                }
                            }
                            .disabled(loadingOlder || refreshInFlight != nil || !window.isCurrent(sync))
                            .frame(maxWidth: .infinity)
                        }
                        ForEach(messages) { message in
                            MessageRow(message: message, name: teammate.profile.name)
                                .id(message.id)
                            if message.id == messages.last?.id, !message.streaming,
                               message.role == "assistant", canMutate {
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
                    pinnedToBottom = bottom != 0 && bottom <= size.size.height + 90
                }
                .onChange(of: messages.last) { _ in
                    if pinnedToBottom { reader.scrollTo("transcript-end", anchor: .bottom) }
                }
                .onChange(of: scrollRequest) { _ in
                    reader.scrollTo("transcript-end", anchor: .bottom)
                }
                .onChange(of: historyRestore?.messageID) { _ in
                    guard let restore = historyRestore else { return }
                    Task { @MainActor in
                        // Let LazyVStack insert the prepended rows before
                        // asking ScrollViewReader to resolve the old anchor.
                        await Task.yield()
                        guard historyRestore == restore else { return }
                        guard window.request == restore.request, window.isCurrent(sync) else {
                            historyRestore = nil
                            return
                        }
                        reader.scrollTo(restore.messageID, anchor: .top)
                        historyRestore = nil
                    }
                }
                .overlay(alignment: .bottomTrailing) {
                    if !pinnedToBottom {
                        Button {
                            NativeVerification.scrollToLatest(reducedMotion: reduceMotion)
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
                    .disabled(!canMutate || busy)
            } else {
                Button("Send", systemImage: "arrow.up") { Task { await send() } }
                    .buttonStyle(.borderedProminent)
                    .keyboardShortcut(.return, modifiers: .command)
                    .disabled(!canMutate || busy || draft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
            }
        }
        .padding(DesktopLayout.gap)
        .frame(maxWidth: DesktopLayout.readingWidth)
        .frame(maxWidth: .infinity)
    }

    @MainActor
    private func load(preserveOlder: Bool) async {
        guard sync.runtimeID != nil else { return }
        let request = window.beginRefresh()
        refreshInFlight = request
        defer { if refreshInFlight == request { refreshInFlight = nil } }
        do {
            let response: ConversationPage = try await RuntimeClient.call("read_conversation", [
                "conversation_id": conversation.id,
            ])
            guard !Task.isCancelled, window.request == request else { return }
            if window.replace(response, conversationID: conversation.id, sync: sync,
                              request: request, preserveOlder: preserveOlder) {
                error = nil
            } else {
                window.invalidate()
                error = "The runtime restarted. Reconnecting to the conversation…"
            }
        } catch {
            guard !Task.isCancelled, window.request == request else { return }
            window.invalidate()
            self.error = error.localizedDescription
        }
    }

    @MainActor
    private func loadOlder() async -> String? {
        guard !loadingOlder, refreshInFlight == nil, window.isCurrent(sync),
              let anchor = messages.first else { return nil }
        loadingOlder = true
        defer { loadingOlder = false }
        let request = window.request
        do {
            let response: ConversationPage = try await RuntimeClient.call("read_conversation", [
                "conversation_id": conversation.id, "before_position": anchor.position,
            ])
            guard !Task.isCancelled, window.request == request else { return nil }
            if window.prepend(response, before: anchor.position, request: request) {
                error = nil
                return anchor.id
            }
            await load(preserveOlder: false)
        } catch {
            guard !Task.isCancelled, window.request == request else { return nil }
            self.error = error.localizedDescription
        }
        return nil
    }

    @MainActor
    private func send() async {
        guard canMutate, !busy, active == nil, !draft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else { return }
        busy = true
        defer { busy = false }
        let text = draft
        let id = pendingSend.flatMap { $0.text == text ? $0.id : nil } ?? UUID().uuidString.lowercased()
        pendingSend = (id, text)
        do {
            let _: MessagePayload = try await RuntimeClient.call("send_message", [
                "conversation_id": conversation.id, "message_id": id, "parts": [["type": "text", "text": text]],
            ])
            if draft == text { draft = "" }
            pendingSend = nil
            pinnedToBottom = true
            await load(preserveOlder: true)
            scrollRequest += 1
            composerFocused = true
        } catch {
            let problem = error.localizedDescription
            await load(preserveOlder: false)
            self.error = problem
        }
    }

    @MainActor
    private func repeatReply(_ message: ChatMessage) async {
        guard canMutate, !busy, active == nil else { return }
        busy = true
        defer { busy = false }
        let id = pendingRepeat.flatMap { $0.message == message.id ? $0.id : nil } ?? UUID().uuidString.lowercased()
        pendingRepeat = (id, message.id)
        do {
            let _: MessagePayload = try await RuntimeClient.call("repeat_message", [
                "message_id": message.id, "attempt_id": id,
                "mode": message.status == "completed" ? "regenerate" : "retry",
            ])
            pendingRepeat = nil
            await load(preserveOlder: true)
            scrollRequest += 1
        } catch {
            let problem = error.localizedDescription
            await load(preserveOlder: false)
            self.error = problem
        }
    }

    @MainActor
    private func stop(_ message: ChatMessage) async {
        guard canMutate, !busy else { return }
        busy = true
        defer { busy = false }
        let request = window.request
        do {
            let result: MessagePayload = try await RuntimeClient.call("stop_message", ["message_id": message.id])
            observe(result.message, request: request)
            await load(preserveOlder: true)
        } catch {
            let problem = error.localizedDescription
            await load(preserveOlder: false)
            self.error = problem
        }
    }

    @MainActor
    private func watch(_ message: ChatMessage, request: UUID) async {
        var latest = message
        while latest.streaming && !Task.isCancelled && window.request == request {
            do {
                let response: MessagePayload = try await RuntimeClient.call("watch_message", [
                    "message_id": latest.id, "after_revision": latest.revision,
                ])
                guard !Task.isCancelled, window.request == request, window.active?.id == latest.id else { return }
                guard response.message.id == latest.id, response.message.conversationId == conversation.id else {
                    window.invalidate()
                    self.error = RuntimeClientError.malformedResponse.localizedDescription
                    return
                }
                latest = response.message
                observe(latest, request: request)
            } catch {
                guard !Task.isCancelled, window.request == request else { return }
                window.invalidate()
                self.error = error.localizedDescription
                return
            }
        }
    }

    private func observe(_ message: ChatMessage, request: UUID) {
        if window.updateActive(message, request: request), !message.streaming {
            NativeVerification.announceReply(status: message.status)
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
                MarkdownReply(source: message.text).equatable()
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
