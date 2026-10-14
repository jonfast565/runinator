-module(runinator).
-compile({no_auto_import,[error/3]}).
-export([register/3, run/1, validate/2, get_string/2, get_integer/2, get_boolean/2,
 checkpoint/1, deadline_seconds/1, workspace/1, operation_key/2, message/2, progress/3,
 emit/2, artifact/5, exec/2, error/3]).
-type context() :: #{request := map(), started := integer()}.
-export_type([context/0]).
error(Code,Key,Message) -> throw({runinator_error,Code,Key,Message}).
invalid(Message) -> error(<<"FUNC001">>,<<"packages.invalid_request">>,Message).
get_string(Record,Name) -> case maps:get(Name,Record) of Value when is_binary(Value) -> Value; _ -> invalid(<<"expected string">>) end.
get_integer(Record,Name) -> case maps:get(Name,Record) of Value when is_integer(Value) -> Value; _ -> invalid(<<"expected integer">>) end.
get_boolean(Record,Name) -> case maps:get(Name,Record) of Value when is_boolean(Value) -> Value; _ -> invalid(<<"expected boolean">>) end.
-spec deadline_seconds(context()) -> float().
deadline_seconds(Context) ->
 Request=maps:get(request,Context), Remaining=maps:get(<<"timeout_secs">>,Request)-(erlang:monotonic_time(millisecond)-maps:get(started,Context))/1000,
 case Remaining>0 of true -> Remaining; false -> error(<<"FUNC005">>,<<"packages.invocation_timeout">>,<<"invocation deadline expired">>) end.
checkpoint(Context) ->
 Request=maps:get(request,Context), Cancel=filename:join(filename:dirname(maps:get(<<"events_jsonl_path">>,Request)),<<"cancel.signal">>),
 case filelib:is_file(Cancel) of true -> error(<<"FUNC006">>,<<"packages.invocation_canceled">>,<<"invocation canceled">>); false -> ok end,
 _=deadline_seconds(Context),ok.
workspace(Context) -> maps:get(<<"workspace_path">>,maps:get(request,Context),null).
operation_key(Context,Explicit) ->
 Key=case Explicit of null -> maps:get(<<"idempotency_key">>,maps:get(request,Context),null); _ -> Explicit end,
 case is_binary(Key) andalso string:trim(Key)=/=<<>> of true -> Key; false -> invalid(<<"an idempotency key is required">>) end.
send(Frame) -> io:format("~ts~n",[jiffy:encode(Frame)]).
emit(Context,Event) -> checkpoint(Context),send(#{<<"protocol">>=>1,<<"kind">>=><<"event">>,<<"event">>=>Event}).
message(Context,Text) when is_binary(Text) -> emit(Context,#{<<"type">>=><<"message">>,<<"message">>=>Text}).
progress(Context,Kind,Payload) -> emit(Context,#{<<"type">>=><<"progress">>,<<"kind">>=>Kind,<<"payload">>=>Payload}).
artifact(Context,Name,Content,Mime,Metadata) when is_binary(Name),is_binary(Content) ->
 case Name=:=<<>> orelse Name=:=<<".">> orelse Name=:=<<"..">> orelse binary:match(Name,[<<"/">>,<<"\\">>,<<0>>])=/=nomatch of
  true -> invalid(<<"artifact name must be a filename">>); false -> ok end,
 checkpoint(Context),Target=filename:join(maps:get(<<"artifact_dir">>,maps:get(request,Context)),Name),
 ok=filelib:ensure_dir(Target),{ok,File}=file:open(Target,[write,binary,exclusive]),try ok=file:write(File,Content) after file:close(File) end,
 emit(Context,#{<<"type">>=><<"artifact">>,<<"name">>=>Name,<<"uri">>=>Target,<<"size_bytes">>=>byte_size(Content),<<"mime_type">>=>Mime,<<"metadata">>=>Metadata}),Target.
exec(Context,Request) ->
 checkpoint(Context),Argv=maps:get(<<"argv">>,Request),
 case is_list(Argv) andalso Argv=/=[] andalso lists:all(fun(Item)->is_binary(Item) andalso binary:match(Item,<<0>>)=:=nomatch end,Argv) of true->ok;false->invalid(<<"invalid argv">>) end,
 Id=list_to_binary(string:lowercase(binary_to_list(binary:encode_hex(crypto:strong_rand_bytes(16))))),
 Response=filename:join(filename:dirname(maps:get(<<"events_jsonl_path">>,maps:get(request,Context))),<<"host-",Id/binary,".json">>),
 send(#{<<"protocol">>=>1,<<"kind">>=><<"host_request">>,<<"id">>=>Id,<<"service">>=><<"process">>,<<"argv">>=>Argv,
  <<"cwd">>=>maps:get(<<"cwd">>,Request,null),<<"environment">>=>maps:get(<<"environment">>,Request,#{}),<<"remove_environment">>=>maps:get(<<"remove_environment">>,Request,[])}),
 wait(Context,Response),Frame=jiffy:decode(read_bounded(Response),[return_maps]),ok=file:delete(Response),
 case maps:get(<<"protocol">>,Frame)=:=1 andalso maps:get(<<"kind">>,Frame)=:=<<"host_response">> andalso maps:get(<<"id">>,Frame)=:=Id of true->ok;false->invalid(<<"invalid host response frame">>) end,
 case maps:find(<<"error">>,Frame) of {ok,Message}->error(<<"FUNC004">>,<<"packages.reported_error">>,Message);error->maps:get(<<"result">>,Frame) end.
wait(Context,Response) -> checkpoint(Context),case filelib:is_file(Response) of true->ok;false->timer:sleep(20),wait(Context,Response) end.
read_bounded(Path) ->
 {ok,File}=file:open(Path,[read,binary]),
 try case file:read(File,8*1024*1024+1) of {ok,Bytes} when byte_size(Bytes)=<8*1024*1024->Bytes;_->invalid(<<"JSON document exceeded 8 MiB">>) end after file:close(File) end.
validate(Schema,Value) ->
 Type=maps:get(<<"type">>,Schema),
 Valid=case Type of
  <<"any">>->true;<<"null">>->Value=:=null;<<"string">>->is_binary(Value);<<"boolean">>->is_boolean(Value);
  <<"integer">>->is_integer(Value);<<"number">>->is_number(Value);<<"enum">>->lists:member(Value,maps:get(<<"values">>,Schema));_->false end,
 case {Type,Valid} of
  {_,true}->Value;
  {<<"union">>,_}->union(maps:get(<<"variants">>,Schema),Value);
  {<<"array">>,_} when is_list(Value)->[validate(maps:get(<<"items">>,Schema),Item)||Item<-Value];
  {Object,_} when (Object=:=<<"struct">> orelse Object=:=<<"map">>),is_map(Value)->
   Fields=maps:get(<<"fields">>,Schema,#{}),
   Defaults=maps:fold(fun(Name,Field,Acc)->
    case maps:is_key(Name,Value) of true->Acc;false->case maps:find(<<"default_value">>,Field) of
     {ok,Default}->Acc#{Name=>validate(maps:get(<<"ty">>,Field),Default)};
     error->case maps:get(<<"required">>,Field,false) of true->invalid(<<"required field is missing">>);false->Acc end end end
   end,#{},Fields),
   maps:fold(fun(Name,Item,Acc)->
    Inner=case Object of <<"map">>->maps:get(<<"values">>,Schema);_->case maps:find(Name,Fields) of {ok,Field}->maps:get(<<"ty">>,Field);error->maps:get(<<"additional">>,Schema,missing) end end,
    case Inner of missing->invalid(<<"unknown field">>);_->Acc#{Name=>validate(Inner,Item)} end
   end,Defaults,Value);
  _->invalid(<<"value does not match declared type">>)
 end.
union([],_) -> invalid(<<"no union variant matched">>);
union([Schema|Rest],Value) -> try validate(Schema,Value) catch throw:{runinator_error,_,_,_}->union(Rest,Value) end.
record_schema(Fields,Input) -> #{<<"type">>=><<"struct">>,<<"fields">>=>maps:from_list([{maps:get(<<"name">>,Field),
 maps:merge(#{<<"ty">>=>maps:get(<<"type">>,Field),<<"required">>=>case Input of true->maps:get(<<"required">>,Field,false);false->true end},
  case maps:find(<<"default_value">>,Field) of {ok,Default}->#{<<"default_value">>=>Default};error->#{} end)}||Field<-Fields])}.
register(Actions,Name,Handler) -> case maps:is_key(Name,Actions) of true->invalid(<<"duplicate export">>);false->Actions#{Name=>Handler} end.
run(Actions) ->
 Output=os:getenv("RUNINATOR_OUTPUT"),
 try
  Payload=jiffy:decode(read_bounded(os:getenv("RUNINATOR_INPUT")),[return_maps]),
  case maps:get(<<"protocol">>,Payload)=:=1 andalso maps:get(<<"kind">>,Payload)=:=<<"invoke">> of true->ok;false->invalid(<<"unsupported invocation protocol">>) end,
  Name=list_to_binary(os:getenv("RUNINATOR_HANDLER")),Handler=maps:get(Name,Actions),
  Manifest=jiffy:decode(read_bounded(filename:join(os:getenv("RUNINATOR_PACKAGE"),"runinator-package.json")),[return_maps]),
  [Declaration]=[Item||Item<-maps:get(<<"exports">>,Manifest),maps:get(<<"handler">>,Item)=:=Name],
  Input=validate(record_schema(maps:get(<<"input">>,Declaration),true),maps:get(<<"input">>,Payload)),
  Context=#{request=>maps:get(<<"request">>,maps:get(<<"context">>,Payload)),started=>erlang:monotonic_time(millisecond)},
  Result=Handler(Input,Context),Fields=maps:get(<<"output">>,Declaration),
  Wire=case {Result,Fields} of {null,[]}->#{};{Value,_} when is_map(Value)->Value;_->#{<<"result">>=>Result} end,
  Validated=try validate(record_schema(Fields,false),Wire) catch throw:{runinator_error,_,_,Message}->error(<<"FUNC007">>,<<"packages.invalid_output">>,Message) end,
  ok=file:write_file(Output,jiffy:encode(Validated))
 catch Class:Reason:Stack ->
  {Code,Key,Text}=case Reason of {runinator_error,C,K,M}->{C,K,M};_->{<<"FUNC004">>,<<"packages.reported_error">>,iolist_to_binary(io_lib:format("~p:~p",[Class,Reason]))} end,
  Target=filename:join(filename:dirname(Output),"error.json"),
  ok=file:write_file(Target++".partial",jiffy:encode(#{<<"protocol">>=>1,<<"kind">>=><<"error">>,<<"code">>=>Code,<<"key">>=>Key,<<"message">>=>binary:part(Text,0,min(byte_size(Text),8192))})),
  ok=file:rename(Target++".partial",Target),erlang:raise(Class,Reason,Stack)
 end.
