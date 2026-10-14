#include ".runinator-sdk/native/runinator.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
typedef struct GreetingInput {const char* name;} GreetingInput;
typedef struct GreetingOutput {char* message;} GreetingOutput;
GreetingOutput greet(GreetingInput input, RuniContext *context) {
 runi_message(context,"Preparing greeting");
 size_t length=strlen(input.name)+7;
 char *message=malloc(length);
 if(message)snprintf(message,length,"Hello %s",input.name);
 return (GreetingOutput){message};
}
static RuniValue* invoke_greet(RuniValue* input,RuniContext* context) {
 const char* name=runi_get_string(input,"name",context);
 if(!name)return NULL;
 GreetingOutput result=greet((GreetingInput){name},context);
 if(!result.message){runi_error(context,"FUNC004","packages.reported_error","allocation failed");return NULL;}
 RuniValue* output=runi_object();runi_set(output,"message",runi_string(result.message));free(result.message);return output;
}
int main(void) {return runi_run_one("greet",invoke_greet);}
