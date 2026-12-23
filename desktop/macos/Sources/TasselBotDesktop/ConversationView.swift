import SwiftUI

struct TeammateWorkspace: View {
    let teammate: Teammate
    let sync: WorkspaceSync
    let refresh: () async -> Void
    @ViewState private var directory = ConversationDirectory()
    @ViewState private var selectedOutsidePage: Conversation?
    @ViewState private var loadingMore = false
    @ViewState private var selected: String?
    @ViewState private var inspectorOpen = false
    @ViewState private var objectiveConversation: Conversation?
    @ViewState private var renaming = false
    @ViewState private var renameTarget: Conversation?
    @ViewState private var title = ""
    @ViewState private var error: String?
    @ViewState private var busy = false

    var body: some View {
        HStack(spacing: 0) {
            VStack(spacing: 0) {
                toolbar
                Rectangle()
                    .fill(DesignTokens.Border.separator)
                    .frame(height: 0.5)
                    .accessibilityHidden(true)
                if let error { IssueBanner(message: error) { Task { await load(preservePages: false) } } }
                if let conversation = current {
                    ConversationView(conversation: conversation, teammate: teammate, sync: sync)
                        .id(conversation.id)
                } else {
                    EmptyPane(
                        title: "Start a conversation",
                        icon: "bubble",
                        detail: teammate.archived
                            ? "Archived conversations appear in the conversation menu."
                            : "Choose a conversation or create one to begin."
                    )
                }
            }
            .frame(minWidth: 400, maxWidth: .infinity, maxHeight: .infinity)
            .background(DesignTokens.Surface.canvas)

            if inspectorOpen {
                Rectangle()
                    .fill(DesignTokens.Border.separator)
                    .frame(width: 0.5)
                    .accessibilityHidden(true)
                TeammateEditor(
                    teammate: teammate,
                    embedded: true,
                    onClose: { inspectorOpen = false }
                ) { _ in
                    Task { await refresh() }
                }
                .frame(minWidth: DesignTokens.Layout.inspectorMinimumWidth,
                       idealWidth: DesignTokens.Layout.inspectorIdealWidth,
                       maxWidth: DesignTokens.Layout.inspectorMaximumWidth,
                       maxHeight: .infinity)
                .background(DesignTokens.Surface.sidebar)
                .accessibilityIdentifier("workspace.teammateInspector")
            }
        }
        .background(DesignTokens.Surface.canvas)
        .sheet(item: $objectiveConversation) { conversation in
            MarkerObjectiveEditor(conversation: conversation)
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

    private var toolbar: some View {
        HStack(spacing: DesignTokens.Spacing.small) {
            WorkspaceAvatar(symbol: teammate.profile.avatar, size: 34)
            VStack(alignment: .leading, spacing: 1) {
                Text(teammate.profile.name)
                    .font(DesignTokens.Typography.paneTitle)
                    .lineLimit(1)
                    .accessibilityAddTraits(.isHeader)
                WorkspaceConversationSwitcher(
                    selected: current,
                    conversations: directory.rows,
                    selectedOutsidePage: selectedOutsidePage,
                    canCreate: directoryAvailable && !teammate.archived && !busy,
                    canLoadMore: directory.cursor != nil && directoryAvailable,
                    loadingMore: loadingMore,
                    onSelect: { conversation in
                        selected = conversation.id
                        selectedOutsidePage = directory.rows.contains(where: { $0.id == conversation.id })
                            ? nil
                            : conversation
                    },
                    onCreate: { Task { await create() } },
                    onLoadMore: { Task { await loadMore() } }
                )
            }
            Spacer(minLength: DesignTokens.Spacing.small)

            WorkspaceToolbarButton(
                symbol: "square.and.pencil",
                label: "New conversation",
                disabled: teammate.archived || busy || !directoryAvailable,
                shortcut: "n",
                modifiers: .command
            ) {
                Task { await create() }
            }

            if let conversation = current, teammate.profile.markerEnabled, !teammate.archived {
                WorkspaceToolbarButton(symbol: "flag", label: "New marker objective") {
                    objectiveConversation = conversation
                }
            }

            if let conversation = current,
               directoryAvailable,
               !conversation.archived,
               !teammate.archived {
                WorkspaceActionMenu(label: "Conversation actions") {
                    Button("Rename Conversation") {
                        title = conversation.title
                        renameTarget = conversation
                        renaming = true
                    }
                    Button("Archive Conversation", role: .destructive) {
                        Task { await update(conversation, type: "archive_conversation") }
                    }
                }
            }

            WorkspaceToolbarButton(
                symbol: "slider.horizontal.3",
                label: "Teammate settings",
                active: inspectorOpen
            ) {
                inspectorOpen.toggle()
            }
        }
        .padding(.horizontal, DesktopLayout.inset)
        .frame(height: 54)
    }

    private var directoryAvailable: Bool {
        sync.runtimeID != nil && directory.authority == sync.authority
    }

    private var current: Conversation? {
        directory.rows.first { $0.id == selected }
            ?? selectedOutsidePage.flatMap { $0.id == selected ? $0 : nil }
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

    var body: some View {
        VStack(spacing: 0) {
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
            Rectangle()
                .fill(DesignTokens.Border.separator)
                .frame(height: 0.5)
                .accessibilityHidden(true)
            if readOnly {
                Label("Archived conversation", systemImage: "archivebox")
                    .font(.callout).foregroundStyle(DesignTokens.Foreground.secondary)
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
                                withAnimation(.easeOut(duration: DesignTokens.Motion.standardDuration)) {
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
        HStack(alignment: .bottom, spacing: DesignTokens.Spacing.small) {
            TextField("Message \(teammate.profile.name)", text: $draft, axis: .vertical)
                .textFieldStyle(.plain)
                .lineLimit(1...6)
                .focused($composerFocused)
                .font(DesignTokens.Typography.message)
                .padding(.horizontal, 12)
                .padding(.vertical, 9)
                .frame(minHeight: 38)
                .accessibilityIdentifier("conversation.composer")
            if let active {
                Button {
                    Task { await stop(active) }
                } label: {
                    Image(systemName: "stop.fill")
                        .font(.system(size: 11, weight: .semibold))
                        .foregroundStyle(DesignTokens.Interaction.primaryActionForeground)
                        .frame(width: 30, height: 30)
                        .background(DesignTokens.Interaction.primaryAction, in: Circle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Stop generation")
                .help("Stop generation")
                    .keyboardShortcut(".", modifiers: .command)
                    .disabled(!canMutate || busy)
            } else {
                Button {
                    Task { await send() }
                } label: {
                    Image(systemName: "arrow.up")
                        .font(.system(size: 13, weight: .semibold))
                        .foregroundStyle(DesignTokens.Interaction.primaryActionForeground)
                        .frame(width: 30, height: 30)
                        .background(DesignTokens.Interaction.primaryAction, in: Circle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Send message")
                .help("Send message")
                    .keyboardShortcut(.return, modifiers: .command)
                    .disabled(!canMutate || busy || draft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
            }
        }
        .padding(5)
        .background(DesignTokens.Surface.controlGroup, in: RoundedRectangle(cornerRadius: 18))
        .overlay {
            RoundedRectangle(cornerRadius: 18)
                .strokeBorder(DesignTokens.Border.control, lineWidth: 0.5)
                .allowsHitTesting(false)
        }
        .padding(.horizontal, DesignTokens.Spacing.regular)
        .padding(.vertical, DesignTokens.Spacing.small)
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

    private var isUser: Bool { message.role == "user" }

    var body: some View {
        HStack(alignment: .top, spacing: 0) {
            if isUser { Spacer(minLength: 48) }
            VStack(alignment: .leading, spacing: 7) {
                HStack(spacing: 8) {
                    Text(isUser ? "You" : name)
                        .font(DesignTokens.Typography.teammateTitle.weight(.semibold))
                        .accessibilityAddTraits(.isHeader)
                    if message.streaming {
                        Text("Responding")
                            .font(DesignTokens.Typography.metadata)
                            .foregroundStyle(isUser ? DesignTokens.Foreground.onOutgoingMessage.opacity(0.75) : DesignTokens.Foreground.secondary)
                    } else if message.status != "completed" {
                        Text(statusTitle(message.status))
                            .font(DesignTokens.Typography.metadata)
                            .foregroundStyle(isUser ? DesignTokens.Foreground.onOutgoingMessage.opacity(0.75) : DesignTokens.Foreground.secondary)
                    }
                    if message.replacesId != nil {
                        Text("New attempt")
                            .font(DesignTokens.Typography.metadata)
                            .foregroundStyle(isUser ? DesignTokens.Foreground.onOutgoingMessage.opacity(0.75) : DesignTokens.Foreground.secondary)
                    }
                }
                if message.streaming && message.text.isEmpty {
                    ProgressView()
                        .controlSize(.small)
                        .accessibilityLabel("Waiting for model response")
                } else if isUser || message.streaming {
                    Text(verbatim: message.text)
                        .textSelection(.enabled)
                        .frame(maxWidth: .infinity, alignment: isUser ? .trailing : .leading)
                } else {
                    MarkdownReply(source: message.text).equatable()
                }
                if let error = message.error {
                    Text(error)
                        .font(.callout)
                        .foregroundStyle(isUser ? DesignTokens.Foreground.onOutgoingMessage.opacity(0.84) : DesignTokens.Foreground.secondary)
                        .textSelection(.enabled)
                }
                if let source = message.attribution, !message.streaming {
                    let usage = source.outputTokens.map { " · \($0) output tokens" } ?? ""
                    let finish = source.finishReason == "token_limit" ? " · Output limit reached" : ""
                    Text("\(source.modelId)\(usage)\(finish)")
                        .font(DesignTokens.Typography.metadata)
                        .foregroundStyle(isUser ? DesignTokens.Foreground.onOutgoingMessage.opacity(0.75) : DesignTokens.Foreground.secondary)
                        .textSelection(.enabled)
                }
            }
            .foregroundStyle(isUser ? DesignTokens.Foreground.onOutgoingMessage : DesignTokens.Foreground.primary)
            .padding(12)
            .frame(maxWidth: isUser ? 640 : 720, alignment: .leading)
            .background(
                isUser ? DesignTokens.Surface.outgoingMessage : DesignTokens.Surface.message,
                in: RoundedRectangle(cornerRadius: DesktopLayout.corner)
            )
            if !isUser { Spacer(minLength: 48) }
        }
        .frame(maxWidth: .infinity, alignment: isUser ? .trailing : .leading)
    }
}
