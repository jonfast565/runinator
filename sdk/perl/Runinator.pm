package Runinator;
use strict;
use warnings;
use JSON::PP;
use Scalar::Util qw(blessed looks_like_number);
use Time::HiRes qw(clock_gettime CLOCK_MONOTONIC sleep);
use File::Basename qw(dirname);
use File::Path qw(make_path);
use Fcntl qw(O_WRONLY O_CREAT O_EXCL);
my $json=JSON::PP->new->utf8->allow_nonref;
sub invalid {die Runinator::ProviderError->new('FUNC001','packages.invalid_request',$_[0])}
sub encode {$json->encode($_[0])}
sub decode {$json->decode($_[0])}
sub validate {
 my($type,$value,$at)=@_;$at//='value';my $tag=$type->{type};
 return $value if $tag eq 'any';
 if($tag eq 'null'){invalid("$at: expected null") if defined($value);return undef;}
 if($tag eq 'boolean'){invalid("$at: expected boolean") unless JSON::PP::is_bool($value);return $value;}
 if($tag eq 'string'){
  invalid("$at: expected string") if ref($value)||!defined($value);
  my $encoded=encode($value);invalid("$at: expected string") unless substr($encoded,0,1) eq '"';return $value;
 }
 if($tag eq 'integer'||$tag eq 'number'){
  invalid("$at: expected $tag") if ref($value)||!defined($value);
  my $encoded=encode($value);invalid("$at: expected $tag") unless $encoded=~/^-?(?:0|[1-9][0-9]*)(?:\.[0-9]+)?(?:[eE][+-]?[0-9]+)?$/;
  invalid("$at: expected integer") if $tag eq 'integer' && int($value)!=$value;return $value;
 }
 if($tag eq 'enum'){for(@{$type->{values}}){return $value if encode($_) eq encode($value)}invalid("$at: unknown enum value");}
 if($tag eq 'union'){for(@{$type->{variants}}){my $result=eval {validate($_,$value,$at)};return $result unless $@;}invalid("$at: no union variant matched");}
 if($tag eq 'array'){invalid("$at: expected array") unless ref($value) eq 'ARRAY';return [map {validate($type->{items},$_,$at.'[]')} @$value];}
 if($tag eq 'struct'||$tag eq 'map'){
  invalid("$at: expected object") unless ref($value) eq 'HASH';my %result;my $fields=$type->{fields}//{};
  for my $name(keys %$fields){next if exists $value->{$name};my $field=$fields->{$name};if(exists $field->{default_value}){$result{$name}=validate($field->{ty},$field->{default_value},"$at.$name")}elsif($field->{required}){invalid("$at.$name: required field is missing")}}
  for my $name(keys %$value){my $inner=$tag eq 'map'?$type->{values}:$fields->{$name}{ty}//$type->{additional};invalid("$at.$name: unknown field") unless $inner;$result{$name}=validate($inner,$value->{$name},"$at.$name")}
  return \%result;
 }
 invalid("$at: unsupported type $tag");
}
sub record_schema {
 my($fields,$input)=@_;my %result;
 for my $field(@$fields){my $item={ty=>$field->{type},required=>$input?($field->{required}//JSON::PP::false):JSON::PP::true};$item->{default_value}=$field->{default_value} if exists $field->{default_value};$result{$field->{name}}=$item;}
 return {type=>'struct',fields=>\%result};
}
package Runinator::ProviderError;
use overload '""'=>sub {$_[0]->{message}},fallback=>1;
sub new {my($class,$code,$key,$message)=@_;bless {code=>$code,key=>$key,message=>$message},$class}
package Runinator::ErrorDescriptor;
sub new {my($class,$code,$key,$summary)=@_;bless {code=>$code,key=>$key,summary=>$summary},$class}
sub error {my($self,$detail)=@_;Runinator::ProviderError->new($self->{code},$self->{key},defined($detail)?"$self->{summary}: $detail":$self->{summary})}
package Runinator::Record;
sub new {my($class,$value)=@_;bless $value,$class}
sub get {my($self,$name)=@_;Runinator::invalid("missing field $name") unless exists $self->{$name};$self->{$name}}
sub string {my($self,$name)=@_;Runinator::validate({type=>'string'},$self->get($name),$name)}
sub integer {my($self,$name)=@_;Runinator::validate({type=>'integer'},$self->get($name),$name)}
sub boolean {my($self,$name)=@_;Runinator::validate({type=>'boolean'},$self->get($name),$name)}
package Runinator::ProcessResult;
sub new {my($class,$value)=@_;bless $value,$class}
sub stdout {Runinator::validate({type=>'string'},$_[0]->{stdout})}
sub stderr {Runinator::validate({type=>'string'},$_[0]->{stderr})}
sub status {Runinator::validate({type=>'integer'},$_[0]->{status})}
package Runinator::Context;
sub new {
 my($class,$request,$emitter)=@_;bless {request=>$request,started=>Time::HiRes::clock_gettime(Time::HiRes::CLOCK_MONOTONIC()),emit=>$emitter//sub {local $|=1;print Runinator::encode($_[0]),"\n"}},$class;
}
sub workspace {$_[0]->{request}{workspace_path}}
sub idempotency_key {$_[0]->{request}{idempotency_key}}
sub deadline_seconds {
 my($self)=@_;my $remaining=$self->{request}{timeout_secs}-(Time::HiRes::clock_gettime(Time::HiRes::CLOCK_MONOTONIC())-$self->{started});
 die Runinator::ProviderError->new('FUNC005','packages.invocation_timeout','invocation deadline expired') unless $remaining>0;return $remaining;
}
sub checkpoint {
 my($self)=@_;die Runinator::ProviderError->new('FUNC006','packages.invocation_canceled','invocation canceled') if -e File::Basename::dirname($self->{request}{events_jsonl_path}).'/cancel.signal';$self->deadline_seconds;return;
}
sub operation_key {my($self,$explicit)=@_;my $key=$explicit//$self->idempotency_key;Runinator::invalid('an idempotency key is required') unless defined($key)&&$key=~/\S/;$key}
sub emit {my($self,$event)=@_;$self->checkpoint;$self->{emit}->({protocol=>1,kind=>'event',event=>$event})}
sub message {my($self,$text)=@_;$self->emit({type=>'message',message=>$text})}
sub progress {my($self,$kind,$payload)=@_;$self->emit({type=>'progress',kind=>$kind,payload=>$payload})}
sub artifact {
 my($self,$name,$content,$mime,$metadata)=@_;Runinator::invalid('artifact name must be a filename') if !$name||$name eq '.'||$name eq '..'||$name=~m{[/\\\x00]};$self->checkpoint;
 File::Path::make_path($self->{request}{artifact_dir});my $target="$self->{request}{artifact_dir}/$name";
 sysopen(my $file,$target,Fcntl::O_WRONLY()|Fcntl::O_CREAT()|Fcntl::O_EXCL(),0600) or die $!;binmode($file);print $file $content or die $!;close($file) or die $!;
 $self->emit({type=>'artifact',name=>$name,uri=>$target,size_bytes=>-s $target,mime_type=>$mime//'application/octet-stream',metadata=>$metadata//{}});return $target;
}
sub exec {
 my($self,$request)=@_;$self->checkpoint;Runinator::invalid('invalid argv') unless ref($request->{argv}) eq 'ARRAY'&&@{$request->{argv}};
 for(@{$request->{argv}}){Runinator::validate({type=>'string'},$_);Runinator::invalid('argv contains NUL') if /\x00/;}
 my $id=sprintf('%08x%08x%08x%08x', $$,int(Time::HiRes::clock_gettime(Time::HiRes::CLOCK_MONOTONIC())*1e6)&0xffffffff,int(rand(0x7fffffff)),int(rand(0x7fffffff)));
 my $response=File::Basename::dirname($self->{request}{events_jsonl_path})."/host-$id.json";
 $self->{emit}->({protocol=>1,kind=>'host_request',id=>$id,service=>'process',argv=>$request->{argv},cwd=>$request->{cwd},environment=>$request->{environment}//{},remove_environment=>$request->{remove_environment}//[]});
 until(-e $response){$self->checkpoint;Time::HiRes::sleep(0.02);}$self->checkpoint;
 open(my $file,'<:raw',$response) or die $!;my $bytes='';read($file,$bytes,8*1024*1024+1);close($file);unlink($response);Runinator::invalid('host response exceeded 8 MiB') if length($bytes)>8*1024*1024;
 my $frame=Runinator::decode($bytes);Runinator::invalid('invalid host response frame') unless $frame->{protocol}==1&&$frame->{kind} eq 'host_response'&&$frame->{id} eq $id;
 die Runinator::ProviderError->new('FUNC004','packages.reported_error',$frame->{error}) if exists $frame->{error};return Runinator::ProcessResult->new($frame->{result});
}
package Runinator::Registry;
sub new {bless {actions=>{}},$_[0]}
sub register {my($self,$name,$handler)=@_;Runinator::invalid("duplicate export $name") if exists $self->{actions}{$name};$self->{actions}{$name}=$handler;}
sub invoke {
 my($self,$name,$payload,$manifest)=@_;Runinator::invalid('unsupported invocation protocol') unless $payload->{protocol}==1&&$payload->{kind} eq 'invoke';
 my($declaration)=grep {$_->{handler} eq $name} @{$manifest->{exports}};Runinator::invalid("unknown export $name") unless $declaration&&$self->{actions}{$name};
 my $input=Runinator::validate(Runinator::record_schema($declaration->{input},1),$payload->{input},'input');
 my $result=$self->{actions}{$name}->(Runinator::Record->new($input),Runinator::Context->new($payload->{context}{request}));
 my $wire=!defined($result)?{}:ref($result) eq 'HASH'?$result:{result=>$result};
 my $validated=eval {Runinator::validate(Runinator::record_schema($declaration->{output},0),$wire,'output')};
 if($@){die Runinator::ProviderError->new('FUNC007','packages.invalid_output',"$@")}return $validated;
}
sub run {
 my($self)=@_;my $output=$ENV{RUNINATOR_OUTPUT};my $ok=eval {
  open(my $file,'<:raw',$ENV{RUNINATOR_INPUT}) or die $!;my $bytes='';read($file,$bytes,8*1024*1024+1);close($file);Runinator::invalid('invocation input exceeded 8 MiB') if length($bytes)>8*1024*1024;
  open(my $source,'<:raw',"$ENV{RUNINATOR_PACKAGE}/runinator-package.json") or die $!;local $/;my $manifest=Runinator::decode(<$source>);close($source);
  my $result=$self->invoke($ENV{RUNINATOR_HANDLER},Runinator::decode($bytes),$manifest);open(my $target,'>:raw',$output) or die $!;print $target Runinator::encode($result);close($target);1;
 };
 unless($ok){my $error=$@;my $provider=Scalar::Util::blessed($error)&&$error->isa('Runinator::ProviderError');my $target=File::Basename::dirname($output).'/error.json';
  open(my $file,'>:raw',"$target.partial") or die $!;print $file Runinator::encode({protocol=>1,kind=>'error',code=>$provider?$error->{code}:'FUNC004',key=>$provider?$error->{key}:'packages.reported_error',message=>substr("$error",0,8192)});close($file);rename("$target.partial",$target) or die $!;die $error;
 }
}
1;
