import Foundation
import Darwin

enum RuntimeClientError: LocalizedError {
    case missingToken
    case socketPathTooLong
    case timeout
    case systemCall(String, Int32)
    case malformedResponse
    case runtime(String, code: String?)

    var errorDescription: String? {
        switch self {
        case .missingToken: return "The local runtime authentication token is missing. Start the runtime first."
        case .socketPathTooLong: return "The configured runtime socket path is too long for a Unix-domain socket."
        case .timeout: return "The runtime request timed out. Check the run activity before retrying an action."
        case let .systemCall(name, code): return "Runtime connection failed at \(name): \(String(cString: strerror(code)))."
        case .malformedResponse: return "The runtime returned a malformed protocol response."
        case let .runtime(message, _): return message
        }
    }
}

struct RuntimeClient {
    static let protocolVersion = 1

    static var dataDirectory: URL {
        if let configured = ProcessInfo.processInfo.environment["TASSELBOT_DATA_DIR"] {
            return URL(fileURLWithPath: normalizedPath(configured), isDirectory: true)
        }
        return FileManager.default.homeDirectoryForCurrentUser
            .appending(path: "Library/Application Support/TasselBot", directoryHint: .isDirectory)
    }

    static var socketPath: String {
        let environment = ProcessInfo.processInfo.environment
        if let path = environment["TASSELBOT_SOCKET_PATH"] { return normalizedPath(path) }
        if let legacyPath = environment["TASSELBOT_RUNTIME_SOCKET"] { return normalizedPath(legacyPath) }
        // A fresh Dock launch uses the packaged endpoint when there is no launch override.
        if environment["TASSELBOT_RUNTIME_DIR"] == nil,
           environment["TASSELBOT_DATA_DIR"] == nil,
           let packagedPath = Bundle.main.object(forInfoDictionaryKey: "TasselBotRuntimeSocketPath") as? String,
           packagedPath.hasPrefix("/") {
            return normalizedPath(packagedPath)
        }
        let runtimeDirectory = environment["TASSELBOT_RUNTIME_DIR"]
            .map { URL(fileURLWithPath: normalizedPath($0), isDirectory: true) }
            ?? dataDirectory.appending(path: "run", directoryHint: .isDirectory)
        return runtimeDirectory.appending(path: "runtime.sock").path
    }

    private static func normalizedPath(_ path: String) -> String {
        URL(
            fileURLWithPath: path,
            isDirectory: true,
            relativeTo: URL(fileURLWithPath: FileManager.default.currentDirectoryPath, isDirectory: true)
        ).standardizedFileURL.path
    }

    static func call<T: Decodable>(
        _ type: String, _ fields: [String: Any] = [:], as _: T.Type = T.self,
        requestID: String = UUID().uuidString.lowercased()
    ) async throws -> T {
        var request: [String: Any] = ["type": type]
        if !fields.isEmpty { request["data"] = fields }
        let encoded = try JSONSerialization.data(withJSONObject: request)
        return try await withCheckedThrowingContinuation { continuation in
            DispatchQueue.global(qos: .userInitiated).async {
                do {
                    guard let request = try JSONSerialization.jsonObject(with: encoded) as? [String: Any] else {
                        throw RuntimeClientError.malformedResponse
                    }
                    let response = try Self.request(request, id: requestID)
                    let payload = try JSONSerialization.data(withJSONObject: response["data"] ?? [:])
                    let decoder = JSONDecoder()
                    decoder.keyDecodingStrategy = .convertFromSnakeCase
                    continuation.resume(returning: try decoder.decode(T.self, from: payload))
                } catch {
                    continuation.resume(throwing: error)
                }
            }
        }
    }

    private static func request(_ request: [String: Any], id requestID: String) throws -> [String: Any] {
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
        var socketTimeout = timeval(tv_sec: 35, tv_usec: 0)
        _ = withUnsafePointer(to: &socketTimeout) {
            Darwin.setsockopt(descriptor, SOL_SOCKET, SO_RCVTIMEO, $0, socklen_t(MemoryLayout<timeval>.size))
        }
        _ = withUnsafePointer(to: &socketTimeout) {
            Darwin.setsockopt(descriptor, SOL_SOCKET, SO_SNDTIMEO, $0, socklen_t(MemoryLayout<timeval>.size))
        }

        var address = sockaddr_un()
        address.sun_len = UInt8(MemoryLayout<sockaddr_un>.size)
        address.sun_family = sa_family_t(AF_UNIX)
        let addressCapacity = MemoryLayout.size(ofValue: address.sun_path)
        let copied = socketPath.withCString { source in
            strlcpy(&address.sun_path.0, source, addressCapacity)
        }
        guard copied < addressCapacity else { throw RuntimeClientError.socketPathTooLong }
        let originalFlags = Darwin.fcntl(descriptor, F_GETFL)
        guard originalFlags >= 0,
              Darwin.fcntl(descriptor, F_SETFL, originalFlags | O_NONBLOCK) == 0 else {
            throw RuntimeClientError.systemCall("fcntl", errno)
        }
        let connectDeadline = DispatchTime.now().uptimeNanoseconds + 5_000_000_000
        let connected = withUnsafePointer(to: &address) {
            $0.withMemoryRebound(to: sockaddr.self, capacity: 1) {
                Darwin.connect(descriptor, $0, socklen_t(MemoryLayout<sockaddr_un>.size))
            }
        }
        if connected != 0 {
            guard errno == EINPROGRESS || errno == EAGAIN else {
                throw RuntimeClientError.systemCall("connect", errno)
            }
            try waitFor(descriptor, events: Int16(POLLOUT), deadline: connectDeadline)
            var socketError: Int32 = 0
            var socketErrorSize = socklen_t(MemoryLayout<Int32>.size)
            guard Darwin.getsockopt(descriptor, SOL_SOCKET, SO_ERROR, &socketError, &socketErrorSize) == 0 else {
                throw RuntimeClientError.systemCall("getsockopt", errno)
            }
            guard socketError == 0 else { throw RuntimeClientError.systemCall("connect", socketError) }
        }
        guard Darwin.fcntl(descriptor, F_SETFL, originalFlags & ~O_NONBLOCK) == 0 else {
            throw RuntimeClientError.systemCall("fcntl", errno)
        }

        let envelope: [String: Any] = [
            "protocol_version": protocolVersion,
            "request_id": requestID,
            "auth_token": token,
            "request": request,
        ]
        var payload = try JSONSerialization.data(withJSONObject: envelope, options: [.sortedKeys])
        payload.append(0x0A)
        guard payload.count <= 1_048_576 else { throw RuntimeClientError.malformedResponse }
        let sendDeadline = DispatchTime.now().uptimeNanoseconds + 15_000_000_000
        try payload.withUnsafeBytes { bytes in
            guard let baseAddress = bytes.baseAddress else { return }
            var sent = 0
            while sent < bytes.count {
                try waitFor(descriptor, events: Int16(POLLOUT), deadline: sendDeadline)
                let result = Darwin.send(descriptor, baseAddress.advanced(by: sent), bytes.count - sent, 0)
                if result > 0 {
                    sent += result
                } else if result == 0 {
                    throw RuntimeClientError.timeout
                } else if errno != EINTR && errno != EAGAIN && errno != EWOULDBLOCK {
                    throw RuntimeClientError.systemCall("send", errno)
                }
            }
        }
        _ = Darwin.shutdown(descriptor, SHUT_WR)

        var responseData = Data()
        var buffer = [UInt8](repeating: 0, count: 4096)
        let responseDeadline = DispatchTime.now().uptimeNanoseconds + 35_000_000_000
        while responseData.count <= 1_048_576 {
            try waitFor(descriptor, events: Int16(POLLIN), deadline: responseDeadline)
            let count = buffer.withUnsafeMutableBytes { storage in
                Darwin.recv(descriptor, storage.baseAddress, storage.count, 0)
            }
            if count == 0 { break }
            guard count > 0 else {
                if errno == EINTR || errno == EAGAIN || errno == EWOULDBLOCK { continue }
                throw RuntimeClientError.systemCall("receive", errno)
            }
            responseData.append(contentsOf: buffer.prefix(count))
            if responseData.contains(0x0A) { break }
        }
        guard responseData.count <= 1_048_576,
              responseData.last == UInt8(0x0A),
              let envelope = try JSONSerialization.jsonObject(with: responseData) as? [String: Any],
              envelope["protocol_version"] as? Int == protocolVersion,
              envelope["request_id"] as? String == requestID else {
            throw RuntimeClientError.malformedResponse
        }
        if let error = envelope["error"] as? [String: Any],
           let message = error["message"] as? String {
            throw RuntimeClientError.runtime(message, code: error["code"] as? String)
        }
        guard let response = envelope["response"] as? [String: Any] else {
            throw RuntimeClientError.malformedResponse
        }
        return response
    }

    private static func waitFor(_ descriptor: Int32, events: Int16, deadline: UInt64) throws {
        while true {
            let now = DispatchTime.now().uptimeNanoseconds
            guard now < deadline else { throw RuntimeClientError.timeout }
            let remainingMilliseconds = min((deadline - now) / 1_000_000, UInt64(Int32.max))
            var pollDescriptor = pollfd(fd: descriptor, events: events, revents: 0)
            let ready = Darwin.poll(&pollDescriptor, 1, Int32(remainingMilliseconds))
            if ready > 0 { return }
            if ready == 0 { throw RuntimeClientError.timeout }
            if errno != EINTR { throw RuntimeClientError.systemCall("poll", errno) }
        }
    }
}
