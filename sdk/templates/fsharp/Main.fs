module Package
open System
open Runinator
type GreetingInput = {Name: string}
type GreetingOutput = {Message: string}
let greet (input: GreetingInput) (context: Context) : GreetingOutput =
 context.Message("Preparing greeting")
 {Message = "Hello " + input.Name}
[<EntryPoint>]
let main _ =
 let registry = Registry()
 registry.Register<GreetingInput,GreetingOutput>("greet", Func<GreetingInput,Context,GreetingOutput>(fun input context -> greet input context))
 registry.RunAsync().GetAwaiter().GetResult()
 0
