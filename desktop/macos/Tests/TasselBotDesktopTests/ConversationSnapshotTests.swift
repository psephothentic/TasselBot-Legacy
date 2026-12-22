import Foundation
import Testing
@testable import TasselBotDesktop

struct ConversationSnapshotTests {
    @Test func authoritativeEmptyRefreshRemovesEveryPreviouslyLoadedRow() {
        let sync = online()
        var window = TranscriptWindow()
        load(page([message(3), message(4)], hasOlder: true), into: &window, sync: sync)
        let previous = window.request
        let insertedEarlier = window.prepend(page([message(1), message(2)]), before: 3, request: previous)
        #expect(insertedEarlier)
        #expect(window.messages.map(\.position) == [1, 2, 3, 4])

        load(page([]), into: &window, sync: sync)
        #expect(window.messages.isEmpty)
        #expect(!window.hasOlder)
        let acceptedStalePage = window.prepend(page([message(1), message(2)]), before: 3, request: previous)
        #expect(!acceptedStalePage)
    }

    @Test func quietPollingPreservesOlderPagesOnlyWithAnExactLatestSuffix() {
        let sync = online()
        var window = TranscriptWindow()
        let initial = page([message(3), message(4)], hasOlder: true)
        load(initial, into: &window, sync: sync)
        let request = window.request
        let insertedEarlier = window.prepend(page([message(1), message(2)]), before: 3, request: request)
        #expect(insertedEarlier)
        load(initial, into: &window, sync: sync, preserve: true)
        #expect(window.messages.map(\.position) == [1, 2, 3, 4])
        #expect(!window.hasOlder)

        load(page([message(7), message(8)], hasOlder: true), into: &window, sync: sync, preserve: true)
        #expect(window.messages.map(\.position) == [7, 8])
        #expect(window.hasOlder)
    }

    @Test func selectionAndRuntimeInstanceRejectForeignPages() {
        let sync = online()
        var window = TranscriptWindow()
        let request = window.beginRefresh()
        let acceptedForeignConversation = window.replace(page([message(1)], id: "other"),
                                conversationID: "chat", sync: sync, request: request, preserveOlder: false)
        #expect(!acceptedForeignConversation)
        let acceptedForeignRuntime = window.replace(page([message(1)], runtime: "old"),
                                conversationID: "chat", sync: sync, request: request, preserveOlder: false)
        #expect(!acceptedForeignRuntime)
        #expect(window.messages.isEmpty)
    }

    @Test func cancellationAndArchiveCannotBeReversedByALateStreamOrPage() {
        let sync = online()
        var window = TranscriptWindow()
        load(page([message(4, status: "streaming", revision: 2)], hasOlder: true), into: &window, sync: sync)
        let previous = window.request
        let acceptedForeignUpdate = window.updateActive(message(4, status: "streaming", revision: 3, id: "other"), request: previous)
        #expect(!acceptedForeignUpdate)
        let appliedCancellation = window.updateActive(message(4, status: "cancelled", revision: 3), request: previous)
        #expect(appliedCancellation)
        let reactivatedCancelledReply = window.updateActive(message(4, status: "streaming", revision: 4), request: previous)
        #expect(!reactivatedCancelledReply)
        load(page([message(4, status: "cancelled", revision: 3)], archived: true, hasOlder: true), into: &window, sync: sync)
        #expect(window.conversation?.archived == true)
        #expect(window.active == nil)
        let acceptedStalePage = window.prepend(page([message(2), message(3)]), before: 4, request: previous)
        #expect(!acceptedStalePage)
        let acceptedStaleStream = window.updateActive(message(4, status: "streaming", revision: 9), request: previous)
        #expect(!acceptedStaleStream)
    }

    @Test func restartCanAuthoritativelyReplaceALocallyNewerRevision() {
        var sync = online()
        var window = TranscriptWindow()
        load(page([message(1, status: "streaming", revision: 10)]), into: &window, sync: sync)
        let previous = window.request

        sync.disconnected()
        #expect(!window.isCurrent(sync))
        sync.connected(to: "restarted", explicit: false)
        #expect(!window.isCurrent(sync))
        load(page([message(1, status: "interrupted", revision: 4)], runtime: "restarted"),
             into: &window, sync: sync, preserve: true)
        #expect(window.isCurrent(sync))
        #expect(window.messages.first?.status == "interrupted")
        #expect(window.messages.first?.revision == 4)
        let acceptedPreRestartUpdate = window.updateActive(message(1, status: "streaming", revision: 11), request: previous)
        #expect(!acceptedPreRestartUpdate)
    }

    @Test func directoryRefreshUsesAuthoritativeCursorAndDropsOlderRows() throws {
        var directory = ConversationDirectory()
        let authority = UUID()
        let first = (1...50).reversed().map { conversation(id: "row-\($0)") }
        let request = directory.beginRefresh()
        let installedFirstPage = directory.replace(first, authority: authority, request: request, preservePages: false)
        #expect(installedFirstPage)
        let cursor = try #require(directory.cursor)
        let duplicateTail = (1...50).map { conversation(id: "row-\($0)") }
        let advancedOverDuplicates = directory.append(duplicateTail, after: cursor, request: request)
        #expect(advancedOverDuplicates)
        #expect(directory.rows.count == 50)
        #expect(directory.cursor?.id == duplicateTail.last?.id)
        let acceptedRepeatedCursor = directory.append(duplicateTail, after: cursor, request: request)
        #expect(!acceptedRepeatedCursor)

        let refresh = directory.beginRefresh()
        let archived = conversation(id: "row-12", archived: true)
        let installedArchivedSnapshot = directory.replace([archived], authority: authority, request: refresh, preservePages: false)
        #expect(installedArchivedSnapshot)
        #expect(directory.rows == [archived])
        #expect(directory.cursor == nil)
        let acceptedPreRefreshPage = directory.append(first, after: cursor, request: request)
        #expect(!acceptedPreRefreshPage)
    }

    private func online() -> WorkspaceSync {
        var sync = WorkspaceSync()
        sync.connected(to: "current", explicit: false)
        return sync
    }

    private func load(
        _ page: ConversationPage, into window: inout TranscriptWindow, sync: WorkspaceSync, preserve: Bool = false
    ) {
        let request = window.beginRefresh()
        let installedSnapshot = window.replace(page, conversationID: "chat", sync: sync, request: request, preserveOlder: preserve)
        #expect(installedSnapshot)
    }

    private func conversation(id: String = "chat", archived: Bool = false) -> Conversation {
        Conversation(id: id, teammateId: "teammate", title: id, archived: archived, updatedAt: "2026-12-22")
    }

    private func page(
        _ messages: [ChatMessage], id: String = "chat", runtime: String = "current",
        archived: Bool = false, hasOlder: Bool = false
    ) -> ConversationPage {
        ConversationPage(runtimeInstanceId: runtime, conversation: conversation(id: id, archived: archived),
                         messages: messages, hasOlder: hasOlder)
    }

    private func message(_ position: UInt64, status: String = "completed", revision: UInt64 = 1, id: String = "chat") -> ChatMessage {
        ChatMessage(id: "message-\(position)", position: position, conversationId: id, role: "assistant",
                    parts: [.init(type: "text", text: "Reply")], status: status, inputId: nil, replacesId: nil,
                    revision: revision, attribution: nil, error: nil)
    }
}
