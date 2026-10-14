class RuninatorProviderError : System.Exception {
 [string] $Code
 [string] $Key
 RuninatorProviderError([string] $code,[string] $key,[string] $message) : base($message) {$this.Code=$code;$this.Key=$key}
}
class RuninatorErrorDescriptor {
 [string] $Code; [string] $Key; [string] $Summary
 RuninatorErrorDescriptor([string] $code,[string] $key,[string] $summary) {$this.Code=$code;$this.Key=$key;$this.Summary=$summary}
 [RuninatorProviderError] Error([string] $detail) {return [RuninatorProviderError]::new($this.Code,$this.Key, $(if($detail){$this.Summary+': '+$detail}else{$this.Summary}))}
}
class RuninatorSchema {
 static [object] Validate([hashtable] $schema,[object] $value) {
  $tag=$schema.type;$valid=$false
  switch($tag) {
   'any' {return $value}
   'null' {$valid=$null -eq $value}
   'string' {$valid=$value -is [string]}
   'boolean' {$valid=$value -is [bool]}
   'integer' {$valid=$value -is [long] -or $value -is [int]}
   'number' {$valid=($value -is [long] -or $value -is [int] -or $value -is [double] -or $value -is [decimal]) -and [double]::IsFinite([double]$value)}
   'enum' {foreach($item in $schema.values) {if($item -ceq $value -and $item.GetType() -eq $value.GetType()) {$valid=$true;break}}}
   'union' {foreach($variant in $schema.variants) {try{return [RuninatorSchema]::Validate($variant,$value)}catch [RuninatorProviderError]{}}}
   'array' {
    if($value -isnot [array]) {throw [RuninatorProviderError]::new('FUNC001','packages.invalid_request','expected array')}
    $result=[System.Collections.Generic.List[object]]::new();foreach($item in $value) {$result.Add([RuninatorSchema]::Validate($schema.items,$item))};return $result.ToArray()
   }
   {$_ -in 'struct','map'} {
    if($value -isnot [System.Collections.IDictionary]) {throw [RuninatorProviderError]::new('FUNC001','packages.invalid_request','expected object')}
    $result=@{};$fields=$schema.fields;if($null -eq $fields) {$fields=@{}}
    foreach($name in $fields.Keys) {
     if($value.Contains($name)) {continue}
     $field=$fields[$name]
     if($field.ContainsKey('default_value')) {$result[$name]=[RuninatorSchema]::Validate($field.ty,$field.default_value)}
     elseif($field.required) {throw [RuninatorProviderError]::new('FUNC001','packages.invalid_request',"missing field $name")}
    }
    foreach($name in $value.Keys) {
     $inner=$(if($tag -eq 'map') {$schema.values}else{$fields[$name].ty})
     if($null -eq $inner) {$inner=$schema.additional}
     if($null -eq $inner) {throw [RuninatorProviderError]::new('FUNC001','packages.invalid_request',"unknown field $name")}
     $result[$name]=[RuninatorSchema]::Validate($inner,$value[$name])
    };return $result
   }
  }
  if(-not $valid) {throw [RuninatorProviderError]::new('FUNC001','packages.invalid_request',"expected $tag")}
  return $value
 }
 static [hashtable] Record([object[]] $fields,[bool] $isInput) {
  $result=@{type='struct';fields=@{}}
  foreach($field in $fields) {$item=@{ty=$field.type;required=$(if($isInput){[bool]$field.required}else{$true})};if($field.ContainsKey('default_value')) {$item.default_value=$field.default_value};$result.fields[$field.name]=$item}
  return $result
 }
}
class RuninatorProcessRequest {
 [string[]] $Argv; [string] $Cwd; [hashtable] $Environment=@{}; [string[]] $RemoveEnvironment=@()
 RuninatorProcessRequest([string[]] $argv) {$this.Argv=$argv}
}
class RuninatorProcessResult {
 [string] $Stdout; [string] $Stderr; [int] $Status
 RuninatorProcessResult([hashtable] $result) {$this.Stdout=$result.stdout;$this.Stderr=$result.stderr;$this.Status=$result.status}
}
class RuninatorContext {
 [hashtable] $Request
 hidden [System.Diagnostics.Stopwatch] $Clock=[System.Diagnostics.Stopwatch]::StartNew()
 RuninatorContext([hashtable] $request) {$this.Request=$request}
 [string] Workspace() {return $this.Request.workspace_path}
 [string] OperationKey([string] $explicitKey) {$key=$(if($explicitKey){$explicitKey}else{$this.Request.idempotency_key});if([string]::IsNullOrWhiteSpace($key)) {throw [RuninatorProviderError]::new('FUNC001','packages.invalid_request','an idempotency key is required')};return $key}
 [double] DeadlineSeconds() {$remaining=$this.Request.timeout_secs-$this.Clock.Elapsed.TotalSeconds;if(-not [double]::IsFinite($remaining) -or $remaining -le 0) {throw [RuninatorProviderError]::new('FUNC005','packages.invocation_timeout','invocation deadline expired')};return $remaining}
 [void] Checkpoint() {
  if([System.IO.File]::Exists([System.IO.Path]::Combine([System.IO.Path]::GetDirectoryName($this.Request.events_jsonl_path),'cancel.signal'))) {throw [RuninatorProviderError]::new('FUNC006','packages.invocation_canceled','invocation canceled')}
  $this.DeadlineSeconds()
 }
 hidden [void] Send([hashtable] $frame) {[Console]::Out.WriteLine(($frame|ConvertTo-Json -Depth 100 -Compress));[Console]::Out.Flush()}
 [void] Emit([hashtable] $event) {$this.Checkpoint();$this.Send(@{protocol=1;kind='event';event=$event})}
 [void] Message([string] $text) {$this.Emit(@{type='message';message=$text})}
 [void] Progress([string] $kind,[object] $payload) {$this.Emit(@{type='progress';kind=$kind;payload=$payload})}
 [string] Artifact([string] $name,[byte[]] $content,[string] $mimeType,[hashtable] $metadata) {
  if([string]::IsNullOrEmpty($name) -or $name -in '.','..' -or $name.IndexOfAny([char[]]"/\`0") -ge 0) {throw [RuninatorProviderError]::new('FUNC001','packages.invalid_request','artifact name must be a filename')}
  $this.Checkpoint();[System.IO.Directory]::CreateDirectory($this.Request.artifact_dir)
  $target=[System.IO.Path]::Combine($this.Request.artifact_dir,$name)
  $file=[System.IO.FileStream]::new($target,[System.IO.FileMode]::CreateNew,[System.IO.FileAccess]::Write)
  try{$file.Write($content,0,$content.Length)}finally{$file.Dispose()}
  if(-not $mimeType) {$mimeType='application/octet-stream'}
  $this.Emit(@{type='artifact';name=$name;uri=$target;size_bytes=$content.Length;mime_type=$mimeType;metadata=$(if($metadata){$metadata}else{@{}})});return $target
 }
 [RuninatorProcessResult] Exec([RuninatorProcessRequest] $request) {
  $this.Checkpoint();if($request.Argv.Count -eq 0) {throw [RuninatorProviderError]::new('FUNC001','packages.invalid_request','argv must not be empty')}
  foreach($arg in $request.Argv) {if($arg.Contains([char]0)) {throw [RuninatorProviderError]::new('FUNC001','packages.invalid_request','argv contains NUL')}}
  $id=[Guid]::NewGuid().ToString('N');$response=[System.IO.Path]::Combine([System.IO.Path]::GetDirectoryName($this.Request.events_jsonl_path),"host-$id.json")
  $this.Send(@{protocol=1;kind='host_request';id=$id;service='process';argv=$request.Argv;cwd=$(if($request.Cwd){$request.Cwd}else{$null});environment=$request.Environment;remove_environment=$request.RemoveEnvironment})
  while(-not [System.IO.File]::Exists($response)) {$this.Checkpoint();Start-Sleep -Milliseconds 20}
  $this.Checkpoint();$file=[System.IO.File]::OpenRead($response);$frame=@{}
  try{
   $buffer=[byte[]]::new(8*1024*1024+1);$size=$file.Read($buffer,0,$buffer.Length)
   if($size -gt 8*1024*1024) {throw [RuninatorProviderError]::new('FUNC001','packages.invalid_request','host response exceeded 8 MiB')}
   $frame=[Text.Encoding]::UTF8.GetString($buffer,0,$size)|ConvertFrom-Json -AsHashtable
  }finally{$file.Dispose();[System.IO.File]::Delete($response)}
  if($frame.protocol -ne 1 -or $frame.kind -ne 'host_response' -or $frame.id -ne $id) {throw [RuninatorProviderError]::new('FUNC001','packages.invalid_request','invalid host response frame')}
  if($frame.ContainsKey('error')) {throw [RuninatorProviderError]::new('FUNC004','packages.reported_error',$frame.error)}
  return [RuninatorProcessResult]::new($frame.result)
 }
}
class RuninatorRegistry {
 hidden [hashtable] $Actions=@{}
 [void] Register([string] $name,[scriptblock] $handler) {if($this.Actions.ContainsKey($name)) {throw [RuninatorProviderError]::new('FUNC001','packages.invalid_request',"duplicate export $name")};$this.Actions[$name]=$handler}
 [void] Run() {
  $output=$env:RUNINATOR_OUTPUT
  try{
   if((Get-Item -LiteralPath $env:RUNINATOR_INPUT).Length -gt 8*1024*1024) {throw [RuninatorProviderError]::new('FUNC001','packages.invalid_request','invocation input exceeded 8 MiB')}
   $payload=[System.IO.File]::ReadAllText($env:RUNINATOR_INPUT)|ConvertFrom-Json -AsHashtable
   if($payload.protocol -ne 1 -or $payload.kind -ne 'invoke') {throw [RuninatorProviderError]::new('FUNC001','packages.invalid_request','unsupported invocation protocol')}
   $manifest=[System.IO.File]::ReadAllText((Join-Path $env:RUNINATOR_PACKAGE 'runinator-package.json'))|ConvertFrom-Json -AsHashtable
   $declaration=@($manifest.exports|Where-Object {$_.handler -eq $env:RUNINATOR_HANDLER})
   if($declaration.Count -ne 1 -or -not $this.Actions.ContainsKey($env:RUNINATOR_HANDLER)) {throw [RuninatorProviderError]::new('FUNC001','packages.invalid_request','unknown export')}
   $inputValue=[RuninatorSchema]::Validate([RuninatorSchema]::Record($declaration[0].input,$true),$payload.input)
   $context=[RuninatorContext]::new($payload.context.request);$handler=$this.Actions[$env:RUNINATOR_HANDLER];$result=& $handler $inputValue $context
   $wire=$(if($null -eq $result){@{}}elseif($result -is [System.Collections.IDictionary]){$result}else{@{result=$result}})
   try{$validated=[RuninatorSchema]::Validate([RuninatorSchema]::Record($declaration[0].output,$false),$wire)}catch{throw [RuninatorProviderError]::new('FUNC007','packages.invalid_output',$_.Exception.Message)}
   [System.IO.File]::WriteAllText($output,($validated|ConvertTo-Json -Depth 100 -Compress))
  }catch{
   $errorValue=$_.Exception;$code='FUNC004';$key='packages.reported_error'
   if($errorValue -is [RuninatorProviderError]) {$code=$errorValue.Code;$key=$errorValue.Key}
   $target=Join-Path ([System.IO.Path]::GetDirectoryName($output)) 'error.json'
   $text=$errorValue.Message;if($text.Length -gt 8192) {$text=$text.Substring(0,8192)}
   [System.IO.File]::WriteAllText($target+'.partial',(@{protocol=1;kind='error';code=$code;key=$key;message=$text}|ConvertTo-Json -Compress));[System.IO.File]::Move($target+'.partial',$target,$true)
   throw
  }
 }
}
