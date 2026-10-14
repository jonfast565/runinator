type context = nativeint
type provider_error = { code : string; key : string; message : string }
exception Provider_error of provider_error
type error_descriptor = { code : string; key : string; summary : string }
let descriptor_error descriptor detail = Provider_error {code=descriptor.code;key=descriptor.key;message=(match detail with None -> descriptor.summary | Some value -> descriptor.summary ^ ": " ^ value)}
external native_run : string -> (string -> context -> string) -> int = "runinator_ocaml_run"
external native_service : context -> string -> string -> string = "runinator_ocaml_service"
external native_error : context -> string -> string -> string -> unit = "runinator_ocaml_error"
let service context operation arguments =
 let frame = Yojson.Safe.from_string (native_service context operation (Yojson.Safe.to_string arguments)) in
 let open Yojson.Safe.Util in
 if frame |> member "ok" |> to_bool then frame |> member "result"
 else raise (Provider_error {code=frame |> member "code" |> to_string;key=frame |> member "key" |> to_string;message=frame |> member "message" |> to_string})
let checkpoint context = ignore(service context "checkpoint" `Null)
let deadline_seconds context = Yojson.Safe.Util.to_number(service context "deadline" `Null)
let workspace context = match service context "workspace" `Null with `Null -> None | `String value -> Some value | _ -> invalid_arg "invalid workspace response"
let operation_key context explicit = Yojson.Safe.Util.to_string(service context "operation_key" (match explicit with None -> `Null | Some value -> `String value))
let emit context value = ignore(service context "emit" value)
let message context text = ignore(service context "message" (`String text))
let progress context kind payload = ignore(service context "progress" (`Assoc ["kind",`String kind;"payload",payload]))
let artifact context name content mime metadata =
 let bytes = List.init (Bytes.length content) (fun index -> `Int (Char.code (Bytes.get content index))) in
 Yojson.Safe.Util.to_string(service context "artifact" (`Assoc ["name",`String name;"content",`List bytes;"mime_type",`String mime;"metadata",metadata]))
type process_request = {argv : string list;cwd : string option;environment : (string * string) list;remove_environment : string list}
type process_result = {stdout : string;stderr : string;status : int}
let exec context request =
 let string value = `String value in
 let value = service context "exec" (`Assoc ["argv",`List(List.map string request.argv);"cwd",(match request.cwd with None -> `Null | Some value -> string value);"environment",`Assoc(List.map (fun (key,value) -> key,string value) request.environment);"remove_environment",`List(List.map string request.remove_environment)]) in
 let open Yojson.Safe.Util in
 {stdout=value |> member "stdout" |> to_string;stderr=value |> member "stderr" |> to_string;status=value |> member "status" |> to_int}
type action = {name : string;invoke : Yojson.Safe.t -> context -> Yojson.Safe.t}
let action name ~decode ~encode handler = {name;invoke=(fun input context -> encode (handler (decode input) context))}
let run actions =
 let handler = Sys.getenv "RUNINATOR_HANDLER" in
 let action = match List.filter (fun action -> action.name = handler) actions with [value] -> value | _ -> invalid_arg "unknown or duplicate export" in
 let callback input context =
  try Yojson.Safe.to_string(action.invoke (Yojson.Safe.from_string input) context)
  with Provider_error error -> native_error context error.code error.key error.message;"null" in
 if native_run handler callback <> 0 then exit 1
