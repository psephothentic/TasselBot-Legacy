import Foundation

struct EmptyPayload: Decodable {}

struct TeammateProfile: Codable, Equatable {
    var name = ""
    var description = ""
    var avatar = "person.crop.circle"
    var role = ""
    var instructions = ""
    var markerEnabled = false
}

struct Teammate: Decodable, Identifiable {
    let id: String
    let profile: TeammateProfile
    let archived: Bool
    let generating: Bool
    let activeObjectives: Int

    var status: String {
        if archived { return "Archived" }
        if generating { return "Responding" }
        if activeObjectives > 0 { return "Objective active" }
        return "Available"
    }
}

struct Conversation: Decodable, Identifiable, Equatable {
    let id: String
    let teammateId: String
    let title: String
    let archived: Bool
    let updatedAt: String
}

struct ChatMessage: Decodable, Identifiable, Equatable {
    struct Part: Decodable, Equatable {
        let type: String
        let text: String?
    }

    struct Attribution: Decodable, Equatable {
        let connectionId: String
        let modelId: String
        let finishReason: String
        let inputTokens: UInt64?
        let outputTokens: UInt64?
    }

    let id: String
    let position: UInt64
    let conversationId: String
    let role: String
    let parts: [Part]
    let status: String
    let inputId: String?
    let replacesId: String?
    let revision: UInt64
    let attribution: Attribution?
    let error: String?

    var text: String { parts.compactMap(\.text).joined(separator: "\n") }
    var streaming: Bool { status == "streaming" }
}

struct TeammatesPayload: Decodable { let teammates: [Teammate] }
struct TeammatePayload: Decodable { let teammate: Teammate }
struct ConversationsPayload: Decodable { let conversations: [Conversation] }
struct ConversationPayload: Decodable { let conversation: Conversation }
struct ConversationPage: Decodable {
    let runtimeInstanceId: String
    let conversation: Conversation
    let messages: [ChatMessage]
    let hasOlder: Bool
}
struct RuntimeHealth: Decodable { let runtimeInstanceId: String }
struct MessagePayload: Decodable { let message: ChatMessage }

enum WorkspaceDestination: Hashable {
    case teammate(String)
    case activity
    case settings
}

func wireObject<T: Encodable>(_ value: T) throws -> Any {
    let encoder = JSONEncoder()
    encoder.keyEncodingStrategy = .convertToSnakeCase
    return try JSONSerialization.jsonObject(with: encoder.encode(value))
}

func statusTitle(_ text: String) -> String {
    text.replacingOccurrences(of: "_", with: " ").replacingOccurrences(of: ".", with: " ").capitalized
}
