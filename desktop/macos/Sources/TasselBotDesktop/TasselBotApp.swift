import AppKit
import SwiftUI

private let mainWindowID = "main"

final class AppDelegate: NSObject, NSApplicationDelegate {
    var openWindow: OpenWindowAction?

    func applicationWillFinishLaunching(_ notification: Notification) {
        NativeVerification.record("will_finish_launching")
    }

    func applicationWillTerminate(_ notification: Notification) {
        guard NativeVerification.enabled else { return }
        var usage = rusage()
        if getrusage(RUSAGE_SELF, &usage) == 0 {
            NativeVerification.record("peak_rss_bytes", value: String(usage.ru_maxrss))
        }
    }

    func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows: Bool) -> Bool {
        guard !hasVisibleWindows, let openWindow else { return true }

        openWindow(id: mainWindowID)
        return false
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool {
        false
    }
}

@main
struct TasselBotApp: App {
    @NSApplicationDelegateAdaptor(AppDelegate.self) private var appDelegate

    var body: some Scene {
        WindowGroup("TasselBot", id: mainWindowID) {
            MainWindow(appDelegate: appDelegate)
        }
        .defaultSize(width: DesignTokens.Layout.windowDefaultWidth,
                     height: DesignTokens.Layout.windowDefaultHeight)
        .windowResizability(.contentMinSize)
    }
}

private struct MainWindow: View {
    @Environment(\.openWindow) private var openWindow
    @Environment(\.colorScheme) private var colorScheme
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    let appDelegate: AppDelegate

    var body: some View {
        ContentView()
            .frame(minWidth: DesignTokens.Layout.windowMinimumWidth,
                   minHeight: DesignTokens.Layout.windowMinimumHeight)
            .background(DesignTokens.Surface.canvas)
            .background {
                if NativeVerification.enabled {
                    NativeDrawProbe().allowsHitTesting(false).accessibilityHidden(true)
                }
            }
            .onAppear {
                appDelegate.openWindow = openWindow
                NativeVerification.record("content_appeared")
                tracePresentation()
            }
            .onChange(of: colorScheme) { _ in tracePresentation() }
            .onChange(of: reduceMotion) { _ in tracePresentation() }
    }

    private func tracePresentation() {
        NativeVerification.record("presentation",
                                  value: "\(colorScheme == .dark ? "dark" : "light") reduce_motion=\(reduceMotion)")
    }
}
