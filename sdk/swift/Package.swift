// swift-tools-version: 6.0
import PackageDescription
let package = Package(name: "RuninatorSDK", platforms: [.macOS(.v13)], products: [.library(name: "Runinator", targets: ["Runinator"])], targets: [.target(name: "Runinator")])
