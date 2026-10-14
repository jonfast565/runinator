// swift-tools-version: 6.0
import PackageDescription
let package = Package(name: "__PACKAGE_NAME__", platforms: [.macOS(.v13)], dependencies: [.package(path: ".runinator-sdk/swift")], targets: [.executableTarget(name: "runinator-package", dependencies: [.product(name: "Runinator", package: "swift")], path: "Sources/Package")])
