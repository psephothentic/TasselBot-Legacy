import AppKit
import SwiftUI

/// Opt-in timing for the packaged application. A window-backed AppKit draw is
/// a rendering milestone. The window compositor runs after this callback.
@MainActor
enum NativeVerification {
    static let enabled = ProcessInfo.processInfo.environment["TASSELBOT_NATIVE_TRACE"] == "1"
    private static var drewFrame = false

    static func record(_ event: String, value: String = "") {
        guard enabled else { return }
        let timestamp = DispatchTime.now().uptimeNanoseconds
        let entry = "TASSELBOT_NATIVE_TRACE \(event) \(timestamp) \(value)\n"
        FileHandle.standardError.write(Data(entry.utf8))
    }

    static func windowDrawn() {
        guard !drewFrame else { return }
        drewFrame = true
        record("window_backed_draw")
    }

    static func scrollToLatest(reducedMotion: Bool) {
        record("scroll_to_latest", value: reducedMotion ? "immediate" : "animated")
    }

    static func announceReply(status: String) {
        guard NSWorkspace.shared.isVoiceOverEnabled else { return }
        let announcement: String
        switch status {
        case "completed": announcement = "Assistant reply complete."
        case "cancelled": announcement = "Assistant reply cancelled."
        case "failed": announcement = "Assistant reply failed."
        case "interrupted": announcement = "Assistant reply interrupted."
        default: return
        }
        guard let window = NSApp.keyWindow else { return }
        record("voice_over_announcement", value: status)
        NSAccessibility.post(element: window, notification: .announcementRequested, userInfo: [
            .announcement: announcement, .priority: NSAccessibilityPriorityLevel.medium.rawValue,
        ])
    }
}

struct NativeDrawProbe: NSViewRepresentable {
    func makeNSView(context: Context) -> NSView { DrawView() }
    func updateNSView(_ view: NSView, context: Context) {}

    private final class DrawView: NSView {
        override func draw(_ dirtyRect: NSRect) {
            super.draw(dirtyRect)
            if window != nil && !dirtyRect.isEmpty { NativeVerification.windowDrawn() }
        }
    }
}
