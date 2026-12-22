import AppKit
import SwiftUI

private let mainWindowID = "main"

final class AppDelegate: NSObject, NSApplicationDelegate {
    var openWindow: OpenWindowAction?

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
        .defaultSize(width: 1050, height: 680)
        .windowResizability(.contentMinSize)
    }
}

private struct MainWindow: View {
    @Environment(\.openWindow) private var openWindow
    let appDelegate: AppDelegate

    var body: some View {
        ContentView()
            .frame(minWidth: 760, minHeight: 520)
            .onAppear { appDelegate.openWindow = openWindow }
    }
}
