import Foundation
import Runinator
struct GreetingInput: Codable {let name: String}
struct GreetingOutput: Codable {let message: String}
func greet(input: GreetingInput, context: Context) throws -> GreetingOutput {
 try context.message("Preparing greeting")
 return GreetingOutput(message: "Hello " + input.name)
}
let registry = Registry()
try registry.register("greet", handler: greet)
try registry.run()
