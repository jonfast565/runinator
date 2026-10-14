#define _POSIX_C_SOURCE 200809L
#include "../runinator.h"
#include <assert.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

int main(int argc,char**argv) {
 assert(argc==2);
 struct timespec stamp;clock_gettime(CLOCK_MONOTONIC,&stamp);
 RuniContext context={0};context.started=(double)stamp.tv_sec+(double)stamp.tv_nsec/1e9;
 context.request=runi_object();runi_set(context.request,"timeout_secs",runi_integer(30));
 char events[4096],artifacts[4096];snprintf(events,sizeof events,"%s/events.jsonl",argv[1]);snprintf(artifacts,sizeof artifacts,"%s/artifacts",argv[1]);
 runi_set(context.request,"events_jsonl_path",runi_string(events));runi_set(context.request,"artifact_dir",runi_string(artifacts));runi_set(context.request,"idempotency_key",runi_string("key"));
 assert(runi_checkpoint(&context)==0);assert(!strcmp(runi_operation_key(&context,NULL),"key"));
 assert(runi_message(&context,"hello")==0);assert(runi_progress(&context,"working",NULL)==0);
 const unsigned char bytes[]={0,255};char* path=runi_artifact(&context,"data.bin",bytes,2,NULL,NULL);assert(path);runi_free(path);
 RuniValue* request=runi_object();RuniValue* args=json_object_new_array();json_object_array_add(args,runi_string("printf"));json_object_array_add(args,runi_string("ok"));runi_set(request,"argv",args);
 RuniValue* result=runi_exec(&context,request);assert(result);assert(!strcmp(runi_get_string(result,"stdout",&context),"ok"));runi_release(result);runi_release(request);
 assert(!runi_artifact(&context,"../escape",bytes,2,NULL,NULL));assert(!strcmp(context.code,"FUNC001"));context.code[0]=0;
 char cancel[4096];snprintf(cancel,sizeof cancel,"%s/cancel.signal",argv[1]);FILE* file=fopen(cancel,"wb");assert(file);fclose(file);
 assert(runi_checkpoint(&context)!=0);assert(!strcmp(context.code,"FUNC006"));remove(cancel);
 runi_set(context.request,"timeout_secs",runi_integer(0));assert(runi_checkpoint(&context)!=0);assert(!strcmp(context.code,"FUNC005"));
 runi_release(context.request);return 0;
}
