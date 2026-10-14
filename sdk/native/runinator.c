#define _POSIX_C_SOURCE 200809L
#include "runinator.h"
#include <errno.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <stdatomic.h>
#include <sys/stat.h>
#ifdef _WIN32
#include <windows.h>
#include <process.h>
#define getpid _getpid
#else
#include <unistd.h>
#endif
#define MAX_BYTES (8u*1024u*1024u)

static double monotonic_seconds(void) {
#ifdef _WIN32
 LARGE_INTEGER count, frequency;QueryPerformanceCounter(&count);QueryPerformanceFrequency(&frequency);return (double)count.QuadPart/(double)frequency.QuadPart;
#else
 struct timespec stamp;clock_gettime(CLOCK_MONOTONIC,&stamp);return (double)stamp.tv_sec+(double)stamp.tv_nsec/1e9;
#endif
}
static void pause_poll(void) {
#ifdef _WIN32
 Sleep(20);
#else
 struct timespec wait={0,20000000};nanosleep(&wait,NULL);
#endif
}
static void invalid(RuniContext *c,const char *message) {runi_error(c,"FUNC001","packages.invalid_request",message);}
void runi_error(RuniContext *c,const char *code,const char *key,const char *message) {
 snprintf(c->code,sizeof c->code,"%s",code);snprintf(c->key,sizeof c->key,"%s",key);snprintf(c->message,sizeof c->message,"%s",message);
}
RuniValue *runi_get(RuniValue *value,const char *name) {RuniValue *result=NULL;if(value) json_object_object_get_ex(value,name,&result);return result;}
static int has(RuniValue *value,const char *name) {RuniValue *result=NULL;return value && json_object_object_get_ex(value,name,&result);}
static const char *text(RuniValue *value) {return json_object_get_type(value)==json_type_string?json_object_get_string(value):NULL;}
RuniValue *runi_object(void) {return json_object_new_object();}
RuniValue *runi_string(const char *value) {return json_object_new_string(value);}
RuniValue *runi_integer(int64_t value) {return json_object_new_int64(value);}
RuniValue *runi_boolean(int value) {return json_object_new_boolean(value);}
void runi_set(RuniValue *record,const char *name,RuniValue *value) {json_object_object_add(record,name,value);}
void runi_release(RuniValue *value) {if(value)json_object_put(value);}
const char *runi_get_string(RuniValue *record,const char *field,RuniContext *c) {const char *value=text(runi_get(record,field));if(!value)invalid(c,"expected string field");return value;}
int64_t runi_get_integer(RuniValue *record,const char *field,RuniContext *c) {RuniValue *value=runi_get(record,field);if(json_object_get_type(value)!=json_type_int){invalid(c,"expected integer field");return 0;}return json_object_get_int64(value);}
int runi_get_boolean(RuniValue *record,const char *field,RuniContext *c) {RuniValue *value=runi_get(record,field);if(json_object_get_type(value)!=json_type_boolean){invalid(c,"expected boolean field");return 0;}return json_object_get_boolean(value);}
static char *joined(const char *directory,const char *name) {size_t size=strlen(directory)+strlen(name)+2;char *result=malloc(size);if(result)snprintf(result,size,"%s/%s",directory,name);return result;}
static char *sibling(RuniContext *c,const char *name) {const char *events=text(runi_get(c->request,"events_jsonl_path"));if(!events){invalid(c,"event path is required");return NULL;}char *root=strdup(events);if(!root)return NULL;char *slash=strrchr(root,'/');
#ifdef _WIN32
 char *back=strrchr(root,'\\');if(back && (!slash || back>slash))slash=back;
#endif
 if(slash)*slash=0;else strcpy(root,".");char *result=joined(root,name);free(root);return result;}
double runi_deadline_seconds(RuniContext *c) {double remaining=json_object_get_double(runi_get(c->request,"timeout_secs"))-(monotonic_seconds()-c->started);if(!isfinite(remaining)||remaining<=0){runi_error(c,"FUNC005","packages.invocation_timeout","invocation deadline expired");return 0;}return remaining;}
int runi_checkpoint(RuniContext *c) {char *cancel=sibling(c,"cancel.signal");if(!cancel)return -1;struct stat info;int present=stat(cancel,&info)==0;free(cancel);if(present){runi_error(c,"FUNC006","packages.invocation_canceled","invocation canceled");return -1;}return runi_deadline_seconds(c)>0?0:-1;}
const char *runi_workspace(RuniContext *c) {return text(runi_get(c->request,"workspace_path"));}
const char *runi_operation_key(RuniContext *c,const char *explicit_key) {const char *key=explicit_key?explicit_key:text(runi_get(c->request,"idempotency_key"));if(!key||!key[strspn(key," \t\r\n")]){invalid(c,"an idempotency key is required");return NULL;}return key;}
static int send_frame(RuniContext *c,RuniValue *frame) {const char *encoded=json_object_to_json_string_ext(frame,JSON_C_TO_STRING_PLAIN);if(!encoded){invalid(c,"frame is not JSON");return -1;}
#ifdef _WIN32
 _lock_file(stdout);
#else
 flockfile(stdout);
#endif
 int status=fputs(encoded,stdout)<0||fputc('\n',stdout)==EOF||fflush(stdout)==EOF;
#ifdef _WIN32
 _unlock_file(stdout);
#else
 funlockfile(stdout);
#endif
 return status?-1:0;
}
int runi_emit(RuniContext *c,RuniValue *event) {if(runi_checkpoint(c))return -1;RuniValue *frame=runi_object();runi_set(frame,"protocol",runi_integer(1));runi_set(frame,"kind",runi_string("event"));runi_set(frame,"event",json_object_get(event));int status=send_frame(c,frame);runi_release(frame);return status;}
int runi_message(RuniContext *c,const char *message) {RuniValue *event=runi_object();runi_set(event,"type",runi_string("message"));runi_set(event,"message",runi_string(message));int status=runi_emit(c,event);runi_release(event);return status;}
int runi_progress(RuniContext *c,const char *kind,RuniValue *payload) {RuniValue *event=runi_object();runi_set(event,"type",runi_string("progress"));runi_set(event,"kind",runi_string(kind));runi_set(event,"payload",json_object_get(payload));int status=runi_emit(c,event);runi_release(event);return status;}
char *runi_artifact(RuniContext *c,const char *name,const void *content,size_t size,const char *mime,RuniValue *metadata) {
 if(!name||!name[0]||!strcmp(name,".")||!strcmp(name,"..")||strchr(name,'/')||strchr(name,'\\')){invalid(c,"artifact name must be a filename");return NULL;}
 if(runi_checkpoint(c))return NULL;const char *root=text(runi_get(c->request,"artifact_dir"));if(!root){invalid(c,"artifact directory is required");return NULL;}
#ifdef _WIN32
 if(!CreateDirectoryA(root,NULL)&&GetLastError()!=ERROR_ALREADY_EXISTS){invalid(c,"artifact directory could not be created");return NULL;}
#else
 if(mkdir(root,0700)&&errno!=EEXIST){invalid(c,"artifact directory could not be created");return NULL;}
#endif
 char *target=joined(root,name);if(!target)return NULL;FILE *file=fopen(target,"wbx");if(!file){free(target);invalid(c,"artifact already exists or is unwritable");return NULL;}
 int failed=fwrite(content,1,size,file)!=size;if(fclose(file))failed=1;if(failed){free(target);invalid(c,"artifact write failed");return NULL;}
 RuniValue *event=runi_object();runi_set(event,"type",runi_string("artifact"));runi_set(event,"name",runi_string(name));runi_set(event,"uri",runi_string(target));runi_set(event,"size_bytes",runi_integer((int64_t)size));runi_set(event,"mime_type",runi_string(mime?mime:"application/octet-stream"));runi_set(event,"metadata",metadata?json_object_get(metadata):runi_object());int status=runi_emit(c,event);runi_release(event);if(status){free(target);return NULL;}return target;
}
static RuniValue *read_json(RuniContext *c,const char *path) {FILE *file=fopen(path,"rb");if(!file){invalid(c,"JSON document could not be read");return NULL;}char *bytes=malloc(MAX_BYTES+1);if(!bytes){fclose(file);return NULL;}size_t size=fread(bytes,1,MAX_BYTES+1,file);int failed=ferror(file);fclose(file);if(failed||size>MAX_BYTES){free(bytes);invalid(c,"JSON document exceeded 8 MiB");return NULL;}
 struct json_tokener *parser=json_tokener_new_ex(64);json_tokener_set_flags(parser,JSON_TOKENER_STRICT|JSON_TOKENER_VALIDATE_UTF8);RuniValue *value=json_tokener_parse_ex(parser,bytes,(int)size);enum json_tokener_error error=json_tokener_get_error(parser);size_t end=json_tokener_get_parse_end(parser);while(end<size&&strchr(" \t\r\n",bytes[end]))end++;if(error!=json_tokener_success||end!=size){runi_release(value);value=NULL;invalid(c,"invalid JSON document");}json_tokener_free(parser);free(bytes);return value;
}
RuniValue *runi_exec(RuniContext *c,RuniValue *request) {
 if(runi_checkpoint(c))return NULL;RuniValue *argv=runi_get(request,"argv");if(json_object_get_type(argv)!=json_type_array||!json_object_array_length(argv)){invalid(c,"argv must not be empty");return NULL;}
 for(size_t i=0;i<json_object_array_length(argv);i++){RuniValue *arg=json_object_array_get_idx(argv,i);const char *value=text(arg);if(!value||strlen(value)!=(size_t)json_object_get_string_len(arg)){invalid(c,"invalid argv");return NULL;}}
 static atomic_ulong counter=0;char id[80],name[100];snprintf(id,sizeof id,"%08lx%016llx%08lx",(unsigned long)getpid()&0xfffffffful,(unsigned long long)(monotonic_seconds()*1e6),atomic_fetch_add(&counter,1)&0xfffffffful);snprintf(name,sizeof name,"host-%s.json",id);char *response=sibling(c,name);if(!response)return NULL;
 RuniValue *frame=runi_object();runi_set(frame,"protocol",runi_integer(1));runi_set(frame,"kind",runi_string("host_request"));runi_set(frame,"id",runi_string(id));runi_set(frame,"service",runi_string("process"));runi_set(frame,"argv",json_object_get(argv));runi_set(frame,"cwd",json_object_get(runi_get(request,"cwd")));runi_set(frame,"environment",has(request,"environment")?json_object_get(runi_get(request,"environment")):runi_object());runi_set(frame,"remove_environment",has(request,"remove_environment")?json_object_get(runi_get(request,"remove_environment")):json_object_new_array());int sent=send_frame(c,frame);runi_release(frame);if(sent){free(response);return NULL;}
 struct stat info;while(stat(response,&info)){if(errno!=ENOENT||runi_checkpoint(c)){free(response);return NULL;}pause_poll();}if(runi_checkpoint(c)){free(response);return NULL;}frame=read_json(c,response);remove(response);free(response);if(!frame)return NULL;
 const char *kind=text(runi_get(frame,"kind")),*reported_id=text(runi_get(frame,"id"));if(json_object_get_int(runi_get(frame,"protocol"))!=1||!kind||strcmp(kind,"host_response")||!reported_id||strcmp(reported_id,id)){runi_release(frame);invalid(c,"invalid host response frame");return NULL;}
 if(has(frame,"error")){runi_error(c,"FUNC004","packages.reported_error",text(runi_get(frame,"error"))?text(runi_get(frame,"error")):"host service failed");runi_release(frame);return NULL;}RuniValue *result=json_object_get(runi_get(frame,"result"));runi_release(frame);return result;
}
static RuniValue *validate(RuniContext *c,RuniValue *schema,RuniValue *value,unsigned depth) {
 if(depth>64){invalid(c,"schema exceeded maximum depth");return NULL;}const char *type=text(runi_get(schema,"type"));if(!type){invalid(c,"schema has no type");return NULL;}enum json_type actual=json_object_get_type(value);
 int valid=!strcmp(type,"any")||(!strcmp(type,"null")&&actual==json_type_null)||(!strcmp(type,"string")&&actual==json_type_string)||(!strcmp(type,"boolean")&&actual==json_type_boolean)||(!strcmp(type,"integer")&&actual==json_type_int)||(!strcmp(type,"number")&&(actual==json_type_int||actual==json_type_double)&&isfinite(json_object_get_double(value)));
 if(valid)return json_object_get(value);
 if(!strcmp(type,"enum")){RuniValue *items=runi_get(schema,"values");for(size_t i=0;i<json_object_array_length(items);i++)if(json_object_equal(value,json_object_array_get_idx(items,i)))return json_object_get(value);}
 if(!strcmp(type,"union")){RuniValue *variants=runi_get(schema,"variants");for(size_t i=0;i<json_object_array_length(variants);i++){c->code[0]=0;RuniValue *result=validate(c,json_object_array_get_idx(variants,i),value,depth+1);if(!c->code[0])return result;runi_release(result);}}
 if(!strcmp(type,"array")&&actual==json_type_array){RuniValue *result=json_object_new_array();for(size_t i=0;i<json_object_array_length(value);i++){RuniValue *item=validate(c,runi_get(schema,"items"),json_object_array_get_idx(value,i),depth+1);if(c->code[0]){runi_release(result);return NULL;}json_object_array_add(result,item);}return result;}
 if((!strcmp(type,"map")||!strcmp(type,"struct"))&&actual==json_type_object){RuniValue *result=runi_object();RuniValue *fields=runi_get(schema,"fields");if(fields){json_object_object_foreach(fields,name,field){if(has(value,name))continue;if(has(field,"default_value")){RuniValue *item=validate(c,runi_get(field,"ty"),runi_get(field,"default_value"),depth+1);if(c->code[0]){runi_release(result);return NULL;}runi_set(result,name,item);}else if(json_object_get_boolean(runi_get(field,"required"))){runi_release(result);invalid(c,"required field is missing");return NULL;}}}
 json_object_object_foreach(value,name,item){RuniValue *inner=!strcmp(type,"map")?runi_get(schema,"values"):runi_get(runi_get(fields,name),"ty");if(!inner)inner=runi_get(schema,"additional");if(!inner){runi_release(result);invalid(c,"unknown field");return NULL;}RuniValue *mapped=validate(c,inner,item,depth+1);if(c->code[0]){runi_release(result);return NULL;}runi_set(result,name,mapped);}return result;}
 invalid(c,"value does not match declared type");return NULL;
}
RuniValue *runi_validate(RuniContext *c,RuniValue *schema,RuniValue *value){c->code[0]=0;return validate(c,schema,value,0);}
static RuniValue *record_schema(RuniValue *metadata,int input){RuniValue *schema=runi_object(),*fields=runi_object();runi_set(schema,"type",runi_string("struct"));runi_set(schema,"fields",fields);for(size_t i=0;i<json_object_array_length(metadata);i++){RuniValue *field=json_object_array_get_idx(metadata,i),*mapped=runi_object();runi_set(mapped,"ty",json_object_get(runi_get(field,"type")));runi_set(mapped,"required",runi_boolean(!input||json_object_get_boolean(runi_get(field,"required"))));if(has(field,"default_value"))runi_set(mapped,"default_value",json_object_get(runi_get(field,"default_value")));const char *name=text(runi_get(field,"name"));if(name)runi_set(fields,name,mapped);else runi_release(mapped);}return schema;}
static int write_json(const char *path,RuniValue *value){FILE *file=fopen(path,"wb");if(!file)return -1;const char *encoded=json_object_to_json_string_ext(value,JSON_C_TO_STRING_PLAIN);int failed=fputs(encoded,file)<0;if(fclose(file))failed=1;return failed?-1:0;}
int runi_run(const RuniAction *actions,size_t count){RuniContext c={0};c.started=monotonic_seconds();const char *input_path=getenv("RUNINATOR_INPUT"),*output_path=getenv("RUNINATOR_OUTPUT"),*package=getenv("RUNINATOR_PACKAGE"),*handler=getenv("RUNINATOR_HANDLER");if(!input_path||!output_path||!package||!handler){fprintf(stderr,"SDK invocation environment is incomplete\n");return 1;}
 RuniValue *payload=read_json(&c,input_path),*manifest=NULL,*schema=NULL,*input=NULL,*output=NULL;char *manifest_path=joined(package,"runinator-package.json");if(!payload||!manifest_path)goto finished;manifest=read_json(&c,manifest_path);if(!manifest)goto finished;const char *kind=text(runi_get(payload,"kind"));if(json_object_get_int(runi_get(payload,"protocol"))!=1||!kind||strcmp(kind,"invoke")){invalid(&c,"unsupported invocation protocol");goto finished;}c.request=runi_get(runi_get(payload,"context"),"request");if(!c.request){invalid(&c,"missing request context");goto finished;}
 RuniHandler callback=NULL;for(size_t i=0;i<count;i++)if(!strcmp(actions[i].name,handler)){if(callback){invalid(&c,"duplicate export");goto finished;}callback=actions[i].handler;}RuniValue *exports=runi_get(manifest,"exports"),*declaration=NULL;for(size_t i=0;i<json_object_array_length(exports);i++){RuniValue *item=json_object_array_get_idx(exports,i);const char *name=text(runi_get(item,"handler"));if(name&&!strcmp(name,handler))declaration=item;}if(!callback||!declaration){invalid(&c,"unknown export");goto finished;}
 schema=record_schema(runi_get(declaration,"input"),1);input=runi_validate(&c,schema,runi_get(payload,"input"));runi_release(schema);schema=NULL;if(c.code[0])goto finished;
 output=callback(input,&c);if(c.code[0])goto finished;if(!output)output=runi_object();else if(json_object_get_type(output)!=json_type_object){RuniValue *wrapped=runi_object();runi_set(wrapped,"result",output);output=wrapped;}
 schema=record_schema(runi_get(declaration,"output"),0);RuniValue *validated=runi_validate(&c,schema,output);if(c.code[0]){runi_error(&c,"FUNC007","packages.invalid_output","result does not match its declared type");runi_release(validated);goto finished;}if(write_json(output_path,validated))runi_error(&c,"FUNC007","packages.invalid_output","output write failed");runi_release(validated);
finished:
 if(c.code[0]){char *target=joined(".","unused");free(target);const char *slash=strrchr(output_path,'/');char *directory=strdup(output_path);if(slash)directory[slash-output_path]=0;else strcpy(directory,".");target=joined(directory,"error.json");char *temporary=joined(directory,"error.json.partial");RuniValue *frame=runi_object();runi_set(frame,"protocol",runi_integer(1));runi_set(frame,"kind",runi_string("error"));runi_set(frame,"code",runi_string(c.code));runi_set(frame,"key",runi_string(c.key));runi_set(frame,"message",runi_string(c.message));if(!write_json(temporary,frame))rename(temporary,target);runi_release(frame);free(target);free(temporary);free(directory);fprintf(stderr,"%s\n",c.message);}
 free(manifest_path);runi_release(schema);runi_release(input);runi_release(output);runi_release(manifest);runi_release(payload);return c.code[0]?1:0;
}
int runi_run_one(const char *name,RuniHandler callback){RuniAction action={name,callback};return runi_run(&action,1);}

const char *runi_encode(RuniValue *value){return json_object_to_json_string_ext(value,JSON_C_TO_STRING_PLAIN);}
RuniValue *runi_decode(RuniContext *c,const char *encoded){struct json_tokener *parser=json_tokener_new_ex(64);json_tokener_set_flags(parser,JSON_TOKENER_STRICT|JSON_TOKENER_VALIDATE_UTF8);RuniValue *value=json_tokener_parse_ex(parser,encoded,(int)strlen(encoded)+1);if(json_tokener_get_error(parser)!=json_tokener_success){invalid(c,"invalid JSON value");runi_release(value);value=NULL;}json_tokener_free(parser);return value;}
void runi_free(void *pointer){free(pointer);}
char *runi_call_json(RuniContext *c,const char *operation,const char *arguments){
 c->code[0]=0;RuniValue *args=runi_decode(c,arguments),*result=NULL;
 if(!c->code[0]){
  if(!strcmp(operation,"checkpoint")){runi_checkpoint(c);}
  else if(!strcmp(operation,"deadline")){double remaining=runi_deadline_seconds(c);result=json_object_new_double(remaining);}
  else if(!strcmp(operation,"workspace")){const char *value=runi_workspace(c);result=value?runi_string(value):NULL;}
  else if(!strcmp(operation,"operation_key")){const char *key=runi_operation_key(c,text(args));result=key?runi_string(key):NULL;}
  else if(!strcmp(operation,"message")){const char *message=text(args);if(!message)invalid(c,"message must be a string");else runi_message(c,message);}
  else if(!strcmp(operation,"progress")){const char *kind=text(runi_get(args,"kind"));if(!kind)invalid(c,"progress kind must be a string");else runi_progress(c,kind,runi_get(args,"payload"));}
  else if(!strcmp(operation,"emit")){runi_emit(c,args);}
  else if(!strcmp(operation,"exec")){result=runi_exec(c,args);}
  else if(!strcmp(operation,"artifact")){
   const char *name=text(runi_get(args,"name")),*mime=text(runi_get(args,"mime_type"));RuniValue *content=runi_get(args,"content");
   if(!name||json_object_get_type(content)!=json_type_array){invalid(c,"artifact requires name and byte array");}
   else {size_t length=json_object_array_length(content);unsigned char *bytes=malloc(length?length:1);if(!bytes)invalid(c,"artifact allocation failed");else {
    for(size_t i=0;i<length;i++){RuniValue *item=json_object_array_get_idx(content,i);int64_t byte=json_object_get_int64(item);if(json_object_get_type(item)!=json_type_int||byte<0||byte>255){invalid(c,"artifact content must contain bytes");break;}bytes[i]=(unsigned char)byte;}
    if(!c->code[0]){char *target=runi_artifact(c,name,bytes,length,mime,runi_get(args,"metadata"));if(target){result=runi_string(target);free(target);}}
    free(bytes);
   }}
  } else {invalid(c,"unknown SDK service");}
 }
 RuniValue *response=runi_object();runi_set(response,"ok",runi_boolean(!c->code[0]));
 if(c->code[0]){runi_set(response,"code",runi_string(c->code));runi_set(response,"key",runi_string(c->key));runi_set(response,"message",runi_string(c->message));}
 else {runi_set(response,"result",result);result=NULL;}
 char *encoded=strdup(runi_encode(response));runi_release(response);runi_release(result);runi_release(args);c->code[0]=0;return encoded;
}
int runi_string_length(const char *value){size_t length=strlen(value);return length>2147483647u?-1:(int)length;}
