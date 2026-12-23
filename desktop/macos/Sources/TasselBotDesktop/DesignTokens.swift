import AppKit
import SwiftUI

enum DesignTokens {
    enum Surface {
        static let canvas = adaptive(light: 0xFCFCFC, dark: 0x070707)
        static let sidebar = adaptive(light: 0xF7F7F7, dark: 0x111111)
        static let message = adaptive(light: 0xEEEEEE, dark: 0x262626)
        static let outgoingMessage = adaptive(light: 0x070707, dark: 0x262626)
        static let selection = adaptive(light: 0xE1E1E1, dark: 0x333333)
        static let hover = adaptive(light: 0xF0F0F0, dark: 0x1B1B1B)
        static let popover = adaptive(light: 0xFFFFFF, dark: 0x181818)
        static let controlGroup = adaptive(light: 0xF4F4F4, dark: 0x1E1E1E)
        static let disabled = adaptive(light: 0xDADADA, dark: 0x242424)
    }

    enum Foreground {
        static let primary = SwiftUI.Color.primary
        static let secondary = SwiftUI.Color.secondary
        static let tertiary = SwiftUI.Color(nsColor: .tertiaryLabelColor)
        static let selected = adaptive(light: 0x171717, dark: 0xF3F3F3)
        static let selectedSecondary = adaptive(light: 0x555555, dark: 0xB0B0B0)
        static let onOutgoingMessage = adaptive(light: 0xFCFCFC, dark: 0xF3F3F3)
    }

    enum Border {
        static let separator = adaptive(light: 0xEBEBEB, dark: 0x2A2A2A)
        static let control = adaptive(light: 0xD6D6D6, dark: 0x383838)
    }

    enum Interaction {
        static let focus = SwiftUI.Color(hex: 0x3B82F6)
        static let primaryAction = adaptive(light: 0x070707, dark: 0xF3F3F3)
        static let primaryActionForeground = adaptive(light: 0xF3F3F3, dark: 0x171717)
    }

    enum Avatar {
        static let palette: [SwiftUI.Color] = [
            SwiftUI.Color(hex: 0x8D6541),
            SwiftUI.Color(hex: 0xEA4245),
            SwiftUI.Color(hex: 0xEC712D),
            SwiftUI.Color(hex: 0xF19D3B),
            SwiftUI.Color(hex: 0x5BC67A),
            SwiftUI.Color(hex: 0x55B9A7),
            SwiftUI.Color(hex: 0x3B82F6),
            SwiftUI.Color(hex: 0x895CF5),
            SwiftUI.Color(hex: 0xEB4799),
            SwiftUI.Color(hex: 0x777777),
        ]
        private static let iconPalette: [SwiftUI.Color] = [
            .white,
            SwiftUI.Color(hex: 0x171717),
            SwiftUI.Color(hex: 0x171717),
            SwiftUI.Color(hex: 0x171717),
            SwiftUI.Color(hex: 0x171717),
            SwiftUI.Color(hex: 0x171717),
            SwiftUI.Color(hex: 0x111827),
            .white,
            SwiftUI.Color(hex: 0x171717),
            SwiftUI.Color(hex: 0x171717),
        ]

        static func color(for symbol: String) -> SwiftUI.Color {
            palette[index(for: symbol)]
        }

        static func iconColor(for symbol: String) -> SwiftUI.Color {
            iconPalette[index(for: symbol)]
        }

        private static func index(for symbol: String) -> Int {
            let stableHash = symbol.utf8.reduce(UInt32(2_166_136_261)) { hash, byte in
                (hash ^ UInt32(byte)) &* 16_777_619
            }
            return Int(stableHash % UInt32(palette.count))
        }
    }

    enum Typography {
        static let windowTitle = Font.title2.weight(.semibold)
        static let paneTitle = Font.headline
        static let teammateTitle = Font.body.weight(.medium)
        static let message = Font.body
        static let metadata = Font.caption
        static let smallMetadata = Font.caption2
        static let code = Font.system(.body, design: .monospaced)
    }

    enum Spacing {
        static let xSmall: CGFloat = 4
        static let small: CGFloat = 8
        static let medium: CGFloat = 12
        static let regular: CGFloat = 16
        static let large: CGFloat = 24
        static let xLarge: CGFloat = 32
        static let xxLarge: CGFloat = 48
    }

    enum Radius {
        static let control: CGFloat = 6
        static let inline: CGFloat = 6
        static let surface: CGFloat = 10
        static let rosterRow: CGFloat = 10
        static let avatar: CGFloat = 11
        static let sheet: CGFloat = 14
    }

    enum IconSize {
        static let small: CGFloat = 14
        static let regular: CGFloat = 17
        static let large: CGFloat = 22
    }

    enum Layout {
        static let windowDefaultWidth: CGFloat = 1_120
        static let windowDefaultHeight: CGFloat = 740
        static let windowMinimumWidth: CGFloat = 760
        static let windowMinimumHeight: CGFloat = 520
        static let sidebarMinimumWidth: CGFloat = 220
        static let sidebarIdealWidth: CGFloat = 280
        static let sidebarMaximumWidth: CGFloat = 320
        static let conversationListMinimumWidth: CGFloat = 155
        static let conversationListIdealWidth: CGFloat = 190
        static let conversationListMaximumWidth: CGFloat = 220
        static let inspectorMinimumWidth: CGFloat = 280
        static let inspectorIdealWidth: CGFloat = 320
        static let inspectorMaximumWidth: CGFloat = 360
        static let readingWidth: CGFloat = 760
    }

    enum Motion {
        static let standardDuration: Double = 0.16
        static let reducedDuration: Double = 0
    }

    private static func adaptive(light: UInt32, dark: UInt32) -> SwiftUI.Color {
        let lightColor = nsColor(light)
        let darkColor = nsColor(dark)
        return SwiftUI.Color(
            nsColor: NSColor(name: nil) { appearance in
                let match = appearance.bestMatch(from: [.aqua, .darkAqua])
                return match == .darkAqua ? darkColor : lightColor
            }
        )
    }

    private static func nsColor(_ hex: UInt32) -> NSColor {
        NSColor(
            calibratedRed: CGFloat((hex >> 16) & 0xFF) / 255,
            green: CGFloat((hex >> 8) & 0xFF) / 255,
            blue: CGFloat(hex & 0xFF) / 255,
            alpha: 1
        )
    }
}

private extension SwiftUI.Color {
    init(hex: UInt32) {
        self.init(
            .sRGB,
            red: Double((hex >> 16) & 0xFF) / 255,
            green: Double((hex >> 8) & 0xFF) / 255,
            blue: Double(hex & 0xFF) / 255,
            opacity: 1
        )
    }
}
