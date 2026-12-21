import Foundation
import Darwin

enum RuntimeClientError: LocalizedError {
    case missingToken
    case socketPathTooLong
    case systemCall(String, Int32)
    case malformedResponse
    case runtime(String)

    var errorDescription: String? {
        switch self {
        case .missingToken: return "The local runtime authentication token is missing. Start the runtime first."
        case .socketPathTooLong: return "The configured runtime socket path is too long for a Unix-domain socket."
        case let .systemCall(name, code): return "Runtime connection failed at \(name): \(String(cString: strerror(code)))."
        case .malformedResponse: return "The runtime returned a malformed protocol response."
        case let .runtime(message): return message
        }
    }
}

struct RuntimeClient {
    static let protocolVersion = 1

    static var dataDirectory: URL {
        if let configured = ProcessInfo.processInfo.environment["TASSELBOT_DATA_DIR"] {
            return URL(fileURLWithPath: configured, isDirectory: true)
        }
        return FileManager.default.homeDirectoryForCurrentUser
            .appending(path: "Library/Application Support/TasselBot", directoryHint: .isDirectory)
    }

    static var socketPath: String {
        ProcessInfo.processInfo.environment["TASSELBOT_RUNTIME_SOCKET"]
            ?? dataDirectory.appending(path: "run/runtime.sock").path
    }

    static func request(_ request: [String: Any]) throws -> [String: Any] {
        let ipcDirectory = URL(fileURLWithPath: socketPath).deletingLastPathComponent()
        let tokenURL = ipcDirectory.appending(path: "auth.token")
        guard let token = try? String(contentsOf: tokenURL, encoding: .utf8)
            .trimmingCharacters(in: .whitespacesAndNewlines), !token.isEmpty else {
            throw RuntimeClientError.missingToken
        }

        let descriptor = Darwin.socket(AF_UNIX, SOCK_STREAM, 0)
        guard descriptor >= 0 else { throw RuntimeClientError.systemCall("socket", errno) }
        defer { _ = Darwin.close(descriptor) }
        var noSignal: Int32 = 1
        _ = withUnsafePointer(to: &noSignal) {
            Darwin.setsockopt(descriptor, SOL_SOCKET, SO_NOSIGPIPE, $0, socklen_t(MemoryLayout<Int32>.size))
        }

        var address = sockaddr_un()
        address.sun_len = UInt8(MemoryLayout<sockaddr_un>.size)
        address.sun_family = sa_family_t(AF_UNIX)
        let addressCapacity = MemoryLayout.size(ofValue: address.sun_path)
        let copied = socketPath.withCString { source in
            strlcpy(&address.sun_path.0, source, addressCapacity)
        }
        guard copied < addressCapacity else { throw RuntimeClientError.socketPathTooLong }
        let connected = withUnsafePointer(to: &address) {
            $0.withMemoryRebound(to: sockaddr.self, capacity: 1) {
                Darwin.connect(descriptor, $0, socklen_t(MemoryLayout<sockaddr_un>.size))
            }
        }
        guard connected == 0 else { throw RuntimeClientError.systemCall("connect", errno) }

        let requestID = UUID().uuidString.lowercased()
        let envelope: [String: Any] = [
            "protocol_version": protocolVersion,
            "request_id": requestID,
            "auth_token": token,
            "request": request,
        ]
        var payload = try JSONSerialization.data(withJSONObject: envelope, options: [.sortedKeys])
        payload.append(0x0A)
        try payload.withUnsafeBytes { bytes in
            guard let baseAddress = bytes.baseAddress else { return }
            var sent = 0
            while sent < bytes.count {
                let result = Darwin.send(descriptor, baseAddress.advanced(by: sent), bytes.count - sent, 0)
                guard result > 0 else { throw RuntimeClientError.systemCall("send", errno) }
                sent += result
            }
        }
        _ = Darwin.shutdown(descriptor, SHUT_WR)

        var responseData = Data()
        var buffer = [UInt8](repeating: 0, count: 4096)
        while responseData.count <= 1_048_576 {
            let count = buffer.withUnsafeMutableBytes { storage in
                Darwin.recv(descriptor, storage.baseAddress, storage.count, 0)
            }
            if count == 0 { break }
            guard count > 0 else { throw RuntimeClientError.systemCall("receive", errno) }
            responseData.append(contentsOf: buffer.prefix(count))
            if responseData.contains(0x0A) { break }
        }
        guard responseData.count <= 1_048_576,
              let envelope = try JSONSerialization.jsonObject(with: responseData) as? [String: Any],
              envelope["protocol_version"] as? Int == protocolVersion,
              envelope["request_id"] as? String == requestID,
              let response = envelope["response"] as? [String: Any] else {
            if let envelope = try? JSONSerialization.jsonObject(with: responseData) as? [String: Any],
               let error = envelope["error"] as? [String: Any],
               let message = error["message"] as? String {
                throw RuntimeClientError.runtime(message)
            }
            throw RuntimeClientError.malformedResponse
        }
        return response
    }
}
