// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "TasselBotDesktop",
    platforms: [.macOS(.v13)],
    products: [.executable(name: "TasselBotDesktop", targets: ["TasselBotDesktop"])],
    targets: [
        .executableTarget(name: "TasselBotDesktop"),
        .testTarget(name: "TasselBotDesktopTests", dependencies: ["TasselBotDesktop"]),
    ]
)
