type greeting_input = { name : string }
type greeting_output = { message : string }
let greet (input : greeting_input) (context : Runinator.context) : greeting_output =
 Runinator.message context "Preparing greeting";
 {message = "Hello " ^ input.name}
let decode value = {name = Yojson.Safe.Util.(value |> member "name" |> to_string)}
let encode result = `Assoc ["message",`String result.message]
let () = Runinator.run [Runinator.action "greet" ~decode ~encode greet]
