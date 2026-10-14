<?php
declare(strict_types=1);
namespace Runinator;

final class ProviderError extends \RuntimeException {
 public function __construct(public readonly string $errorCode, public readonly string $key, string $message) {parent::__construct($message);}
 public static function invalid(string $message): self {return new self('FUNC001', 'packages.invalid_request', $message);}
}
final class ErrorDescriptor {
 public function __construct(public readonly string $code, public readonly string $key, public readonly string $summary) {}
 public function error(?string $detail = null): ProviderError {return new ProviderError($this->code,$this->key,$detail === null ? $this->summary : "$this->summary: $detail");}
}
final class JsonRecord {
 public function __construct(public readonly \stdClass $value) {}
 public function get(string $name): mixed {if(!property_exists($this->value,$name)) throw ProviderError::invalid("missing field $name");return $this->value->$name;}
 public function string(string $name): string {$value=$this->get($name);if(!is_string($value)) throw ProviderError::invalid("$name must be string");return $value;}
 public function integer(string $name): int {$value=$this->get($name);if(!is_int($value)) throw ProviderError::invalid("$name must be integer");return $value;}
 public function boolean(string $name): bool {$value=$this->get($name);if(!is_bool($value)) throw ProviderError::invalid("$name must be boolean");return $value;}
 public function record(string $name): self {$value=$this->get($name);if(!$value instanceof \stdClass) throw ProviderError::invalid("$name must be object");return new self($value);}
}
final class Schema {
 public static function validate(\stdClass $type, mixed $value, string $location = 'value'): mixed {
  $tag=$type->type;
  $valid=match($tag) {
   'any'=>true, 'null'=>$value===null, 'string'=>is_string($value), 'boolean'=>is_bool($value),
   'integer'=>is_int($value), 'number'=>(is_float($value)||is_int($value))&&is_finite((float)$value),
   'enum'=>in_array($value,$type->values,true), default=>false
  };
  if($tag==='union') {
   foreach($type->variants as $variant) {try{return self::validate($variant,$value,$location);}catch(ProviderError $error){}}
  } elseif($tag==='array') {
   if(!is_array($value)) throw ProviderError::invalid("$location: expected array");
   return array_map(fn($item)=>self::validate($type->items,$item,$location.'[]'),$value);
  } elseif($tag==='struct'||$tag==='map') {
   if(!$value instanceof \stdClass) throw ProviderError::invalid("$location: expected object");
   $result=new \stdClass();$fields=$type->fields??new \stdClass();
   foreach($fields as $name=>$field) {
    if(property_exists($value,$name)) continue;
    if(property_exists($field,'default_value')) $result->$name=self::validate($field->ty,$field->default_value,"$location.$name");
    elseif($field->required??false) throw ProviderError::invalid("$location.$name: required field is missing");
   }
   foreach($value as $name=>$item) {
    $field=$tag==='map'?$type->values:($fields->$name->ty??$type->additional??null);
    if($field===null) throw ProviderError::invalid("$location.$name: unknown field");
    $result->$name=self::validate($field,$item,"$location.$name");
   }
   return $result;
  }
  if(!$valid) throw ProviderError::invalid("$location: expected $tag");
  json_encode($value,JSON_THROW_ON_ERROR);return $value;
 }
 public static function record(array $fields,bool $input=false): \stdClass {
  $result=(object)['type'=>'struct','fields'=>new \stdClass()];
  foreach($fields as $field) {$name=$field->name;$item=(object)['ty'=>$field->type,'required'=>$input?($field->required??false):true];if(property_exists($field,'default_value')) $item->default_value=$field->default_value;$result->fields->$name=$item;}
  return $result;
 }
}
final class ProcessRequest {
 public function __construct(public readonly array $argv,public readonly ?string $cwd=null,public readonly array $environment=[],public readonly array $removeEnvironment=[]) {}
}
final class ProcessResult {
 public function __construct(public readonly string $stdout,public readonly string $stderr,public readonly int $status) {}
}
final class Context {
 private float $started;
 private \Closure $emitter;
 public function __construct(public readonly \stdClass $request,?callable $emit=null) {
  $this->started=hrtime(true)/1e9;
  $this->emitter=\Closure::fromCallable($emit??static function($frame):void {fwrite(STDOUT,json_encode($frame,JSON_THROW_ON_ERROR)."\n");fflush(STDOUT);});
 }
 public function workspace(): ?string {return $this->request->workspace_path??null;}
 public function idempotencyKey(): ?string {return $this->request->idempotency_key??null;}
 public function deadlineSeconds(): float {
  $remaining=$this->request->timeout_secs-(hrtime(true)/1e9-$this->started);
  if(!is_finite($remaining)||$remaining<=0) throw new ProviderError('FUNC005','packages.invocation_timeout','invocation deadline expired');
  return $remaining;
 }
 public function checkpoint(): void {
  if(file_exists(dirname($this->request->events_jsonl_path).'/cancel.signal')) throw new ProviderError('FUNC006','packages.invocation_canceled','invocation canceled');
  $this->deadlineSeconds();
 }
 public function operationKey(?string $explicit=null): string {$key=$explicit??$this->idempotencyKey();if($key===null||trim($key)==='') throw ProviderError::invalid('an idempotency key is required');return $key;}
 public function emit(object $event): void {$this->checkpoint();($this->emitter)((object)['protocol'=>1,'kind'=>'event','event'=>$event]);}
 public function message(string $message): void {$this->emit((object)['type'=>'message','message'=>$message]);}
 public function progress(string $kind,mixed $payload=null): void {$this->emit((object)['type'=>'progress','kind'=>$kind,'payload'=>$payload]);}
 public function artifact(string $name,string $content,string $mimeType='application/octet-stream',?object $metadata=null): string {
  if($name===''||$name==='.'||$name==='..'||strpbrk($name,"/\\\0")!==false) throw ProviderError::invalid('artifact name must be a filename');
  $this->checkpoint();$root=$this->request->artifact_dir;
  if(!is_dir($root)&&!mkdir($root,0700,true)) throw ProviderError::invalid('artifact directory could not be created');
  $target=$root.'/'.$name;$file=fopen($target,'xb');if($file===false) throw ProviderError::invalid('artifact already exists or is unwritable');
  try {if(fwrite($file,$content)!==strlen($content)) throw ProviderError::invalid('incomplete artifact write');} finally {fclose($file);}
  $this->emit((object)['type'=>'artifact','name'=>$name,'uri'=>$target,'size_bytes'=>strlen($content),'mime_type'=>$mimeType,'metadata'=>$metadata??new \stdClass()]);return $target;
 }
 public function exec(ProcessRequest $request): ProcessResult {
  $this->checkpoint();if(count($request->argv)===0) throw ProviderError::invalid('argv must not be empty');
  foreach($request->argv as $arg) if(!is_string($arg)||str_contains($arg,"\0")) throw ProviderError::invalid('invalid argv');
  $id=bin2hex(random_bytes(16));$response=dirname($this->request->events_jsonl_path).'/host-'.$id.'.json';
  ($this->emitter)((object)['protocol'=>1,'kind'=>'host_request','id'=>$id,'service'=>'process','argv'=>$request->argv,'cwd'=>$request->cwd,'environment'=>(object)$request->environment,'remove_environment'=>$request->removeEnvironment]);
  while(!file_exists($response)) {$this->checkpoint();usleep((int)(min(0.02,$this->deadlineSeconds())*1e6));clearstatcache(true,$response);}
  $this->checkpoint();$bytes=file_get_contents($response,false,null,0,8*1024*1024+1);unlink($response);
  if($bytes===false||strlen($bytes)>8*1024*1024) throw ProviderError::invalid('host response exceeded 8 MiB');
  $frame=json_decode($bytes,false,512,JSON_THROW_ON_ERROR);
  if($frame->protocol!==1||$frame->kind!=='host_response'||$frame->id!==$id) throw ProviderError::invalid('invalid host response frame');
  if(property_exists($frame,'error')) throw new ProviderError('FUNC004','packages.reported_error',$frame->error);
  $value=$frame->result;return new ProcessResult($value->stdout,$value->stderr,$value->status);
 }
}
final class Registry {
 private array $actions=[];
 public function register(string $name,callable $handler): void {if(isset($this->actions[$name])) throw ProviderError::invalid("duplicate export $name");$this->actions[$name]=$handler;}
 public function invoke(string $name,\stdClass $payload,\stdClass $manifest): object {
  if($payload->protocol!==1||$payload->kind!=='invoke') throw ProviderError::invalid('unsupported invocation protocol');
  $declaration=null;foreach($manifest->exports as $item) if($item->handler===$name) $declaration=$item;
  if($declaration===null||!isset($this->actions[$name])) throw ProviderError::invalid("unknown export $name");
  $input=Schema::validate(Schema::record($declaration->input,true),$payload->input,'input');
  $result=($this->actions[$name])(new JsonRecord($input),new Context($payload->context->request));
  $wire=$result===null?new \stdClass():(is_object($result)?$result:(object)['result'=>$result]);
  try{return Schema::validate(Schema::record($declaration->output),$wire,'output');}
  catch(ProviderError $error){throw new ProviderError('FUNC007','packages.invalid_output',$error->getMessage());}
 }
 public function run(): void {
  $output=getenv('RUNINATOR_OUTPUT');
  try {
   $bytes=file_get_contents(getenv('RUNINATOR_INPUT'),false,null,0,8*1024*1024+1);
   if($bytes===false||strlen($bytes)>8*1024*1024) throw ProviderError::invalid('invocation input exceeded 8 MiB');
   $payload=json_decode($bytes,false,512,JSON_THROW_ON_ERROR);$manifest=json_decode(file_get_contents(getenv('RUNINATOR_PACKAGE').'/runinator-package.json'),false,512,JSON_THROW_ON_ERROR);
   $result=$this->invoke(getenv('RUNINATOR_HANDLER'),$payload,$manifest);file_put_contents($output,json_encode($result,JSON_THROW_ON_ERROR));
  }catch(\Throwable $error){
   $target=dirname($output).'/error.json';$frame=(object)['protocol'=>1,'kind'=>'error','code'=>$error instanceof ProviderError?$error->errorCode:'FUNC004','key'=>$error instanceof ProviderError?$error->key:'packages.reported_error','message'=>substr($error->getMessage(),0,8192)];
   file_put_contents($target.'.partial',json_encode($frame,JSON_THROW_ON_ERROR));rename($target.'.partial',$target);throw $error;
  }
 }
}
