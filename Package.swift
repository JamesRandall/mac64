// swift-tools-version: 6.2
import PackageDescription

// The core is Rust: scripts/build-core.sh makes build/lib/libc64.a first
// (scripts/build-app.sh does everything).
let package = Package(
    name: "Mac64",
    platforms: [.macOS(.v26)],
    products: [
        .executable(name: "mac64-mcp", targets: ["mac64-mcp"]),
        .executable(name: "Mac64", targets: ["Mac64"]),
    ],
    dependencies: [
        .package(url: "https://github.com/sparkle-project/Sparkle", from: "2.6.0"),
    ],
    targets: [
        .systemLibrary(name: "CC64", path: "ffi/include"),
        .target(name: "C64Kit", dependencies: ["CC64"], path: "Apps/C64Kit",
                linkerSettings: [.unsafeFlags(["-L\(Context.packageDirectory)/build/lib"])]),
        .target(name: "C64Agent", dependencies: ["C64Kit"], path: "Tools/C64Agent"),
        .executableTarget(name: "mac64-mcp", dependencies: ["C64Agent"], path: "Tools/mac64-mcp"),
        .executableTarget(
            name: "Mac64",
            dependencies: ["C64Kit", "C64Agent", .product(name: "Sparkle", package: "Sparkle")],
            path: "Apps/Mac64",
            exclude: ["Info.plist", "Resources"],
            // Sparkle.framework is embedded in Contents/Frameworks.
            linkerSettings: [.unsafeFlags(["-Xlinker", "-rpath", "-Xlinker", "@executable_path/../Frameworks"])]
        ),
        .testTarget(name: "C64AgentTests", dependencies: ["C64Agent"], path: "Tests/C64AgentTests"),
    ],
    swiftLanguageModes: [.v5]
)
