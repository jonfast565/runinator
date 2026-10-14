#include <libcob.h>
#include "../native/runinator.h"
static const char *current_handler;
static RuniValue *invoke_cobol(RuniValue *input,RuniContext *context) {
 RuniValue *output=NULL;
 void *arguments[]={&input,&context,&output};
 int status=cob_call(current_handler,3,arguments);
 if(status)runi_error(context,"FUNC004","packages.reported_error","COBOL handler returned an error");
 return output;
}
int runi_run_cobol(const char *name) {current_handler=name;return runi_run_one(name,invoke_cobol);}
