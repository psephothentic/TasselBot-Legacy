import Foundation

struct WorkspaceSync: Equatable {
    var runtimeID: String?
    var authority = UUID()
    var tick = 0

    mutating func connected(to id: String, explicit: Bool) {
        if runtimeID != id || explicit { authority = UUID() }
        runtimeID = id
        tick += 1
    }

    mutating func disconnected() {
        if runtimeID != nil { authority = UUID() }
        runtimeID = nil
    }
}

struct ConversationDirectory {
    struct Cursor: Equatable {
        let id: String
        let updatedAt: String
    }

    private(set) var rows: [Conversation] = []
    private(set) var cursor: Cursor?
    private var firstPage: [Conversation] = []
    private(set) var request = UUID()
    private(set) var authority: UUID?

    mutating func beginRefresh() -> UUID {
        request = UUID()
        return request
    }

    mutating func invalidate() {
        authority = nil
        _ = beginRefresh()
    }

    @discardableResult
    mutating func replace(_ page: [Conversation], authority: UUID, request: UUID, preservePages: Bool) -> Bool {
        guard self.request == request else { return false }
        if !preservePages || self.authority != authority || firstPage != page {
            rows = page
            cursor = nextCursor(page)
        }
        firstPage = page
        self.authority = authority
        return true
    }

    @discardableResult
    mutating func append(_ page: [Conversation], after cursor: Cursor, request: UUID) -> Bool {
        guard self.request == request, self.cursor == cursor else { return false }
        var existing = Set(rows.map(\.id))
        rows += page.filter { existing.insert($0.id).inserted }
        // A row can move while paging. Advance over the actual server page
        // even when its final row was already loaded.
        self.cursor = nextCursor(page)
        return true
    }

    private func nextCursor(_ page: [Conversation]) -> Cursor? {
        guard page.count == 50, let last = page.last else { return nil }
        return Cursor(id: last.id, updatedAt: last.updatedAt)
    }
}

struct TranscriptWindow {
    private(set) var messages: [ChatMessage] = []
    private(set) var conversation: Conversation?
    private(set) var runtimeID: String?
    private(set) var authority: UUID?
    private(set) var hasOlder = false
    private(set) var request = UUID()

    var active: ChatMessage? { messages.last.flatMap { $0.streaming ? $0 : nil } }

    mutating func beginRefresh() -> UUID {
        // Invalidate outstanding pages and watches before the refresh suspends.
        request = UUID()
        return request
    }

    mutating func invalidate() {
        authority = nil
        _ = beginRefresh()
    }

    func isCurrent(_ sync: WorkspaceSync) -> Bool {
        sync.runtimeID != nil && sync.runtimeID == runtimeID && sync.authority == authority
    }

    @discardableResult
    mutating func replace(
        _ page: ConversationPage, conversationID: String, sync: WorkspaceSync,
        request: UUID, preserveOlder: Bool
    ) -> Bool {
        guard self.request == request, page.conversation.id == conversationID,
              page.runtimeInstanceId == sync.runtimeID,
              page.messages.allSatisfy({ $0.conversationId == conversationID }) else { return false }

        // Polling can retain older, immutable messages only if the latest page
        // exactly proves that our window is still current. A forced refresh
        // and a new runtime always replace the window.
        if !preserveOlder || !isCurrent(sync) || conversation != page.conversation ||
            !page.hasOlder || !messages.suffix(page.messages.count).elementsEqual(page.messages) {
            messages = page.messages
            hasOlder = page.hasOlder
        }
        conversation = page.conversation
        runtimeID = page.runtimeInstanceId
        authority = sync.authority
        return true
    }

    @discardableResult
    mutating func prepend(_ page: ConversationPage, before position: UInt64, request: UUID) -> Bool {
        guard self.request == request, page.runtimeInstanceId == runtimeID,
              page.conversation == conversation, messages.first?.position == position,
              page.messages.allSatisfy({ $0.position < position && $0.conversationId == page.conversation.id }) else { return false }
        var existing = Set(messages.map(\.id))
        messages = page.messages.filter { existing.insert($0.id).inserted } + messages
        hasOlder = page.hasOlder && messages.first?.position != position
        return true
    }

    @discardableResult
    mutating func updateActive(_ message: ChatMessage, request: UUID) -> Bool {
        guard self.request == request, message.conversationId == conversation?.id,
              let active, active.id == message.id, active.position == message.position,
              message.revision > active.revision else { return false }
        messages[messages.count - 1] = message
        return true
    }
}
