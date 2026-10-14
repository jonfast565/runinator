#include <caml/mlvalues.h>
#include <caml/memory.h>
#include <caml/alloc.h>
#include <caml/callback.h>
#include <caml/fail.h>
#include <caml/misc.h>
#include <string.h>
#include <stdlib.h>
#include "../native/runinator.h"
static value *current_callback;
static RuniValue *invoke_ocaml(RuniValue *input,RuniContext *context){
 CAMLparam0();CAMLlocal3(encoded,services,result);
 encoded=caml_copy_string(runi_encode(input));services=caml_copy_nativeint((intnat)context);
 result=caml_callback2_exn(*current_callback,encoded,services);
 if(Is_exception_result(result)) {char *message=caml_format_exception(Extract_exception(result));runi_error(context,"FUNC004","packages.reported_error",message);caml_stat_free(message);CAMLreturnT(RuniValue*,NULL);}
 RuniValue *output=runi_decode(context,String_val(result));CAMLreturnT(RuniValue*,output);
}
CAMLprim value runinator_ocaml_run(value name,value callback){
 CAMLparam2(name,callback);current_callback=&callback;int status=runi_run_one(String_val(name),invoke_ocaml);current_callback=NULL;CAMLreturn(Val_int(status));
}
CAMLprim value runinator_ocaml_service(value context,value operation,value arguments){
 CAMLparam3(context,operation,arguments);CAMLlocal1(result);
 char *response=runi_call_json((RuniContext*)Nativeint_val(context),String_val(operation),String_val(arguments));
 if(!response)caml_failwith("SDK service allocation failed");result=caml_copy_string(response);runi_free(response);CAMLreturn(result);
}
CAMLprim value runinator_ocaml_error(value context,value code,value key,value message){
 CAMLparam4(context,code,key,message);runi_error((RuniContext*)Nativeint_val(context),String_val(code),String_val(key),String_val(message));CAMLreturn(Val_unit);
}
