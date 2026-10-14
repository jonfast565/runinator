#ifndef RUNINATOR_SDK_H
#define RUNINATOR_SDK_H
#include <stddef.h>
#include <stdint.h>
#include <json-c/json.h>
#ifdef __cplusplus
extern "C" {
#endif

typedef struct json_object RuniValue;
typedef struct RuniContext {
 RuniValue *request;
 double started;
 char code[32];
 char key[128];
 char message[8193];
} RuniContext;
typedef RuniValue *(*RuniHandler)(RuniValue *, RuniContext *);
typedef struct {const char *name; RuniHandler handler;} RuniAction;

int runi_run(const RuniAction *actions, size_t count);
int runi_run_one(const char *name, RuniHandler handler);
int runi_checkpoint(RuniContext *context);
double runi_deadline_seconds(RuniContext *context);
const char *runi_workspace(RuniContext *context);
const char *runi_operation_key(RuniContext *context, const char *explicit_key);
void runi_error(RuniContext *context, const char *code, const char *key, const char *message);
RuniValue *runi_get(RuniValue *record, const char *field);
const char *runi_get_string(RuniValue *record, const char *field, RuniContext *context);
int64_t runi_get_integer(RuniValue *record, const char *field, RuniContext *context);
int runi_get_boolean(RuniValue *record, const char *field, RuniContext *context);
RuniValue *runi_object(void);
RuniValue *runi_string(const char *value);
RuniValue *runi_integer(int64_t value);
RuniValue *runi_boolean(int value);
void runi_set(RuniValue *record, const char *field, RuniValue *value);
void runi_release(RuniValue *value);
int runi_message(RuniContext *context, const char *message);
int runi_progress(RuniContext *context, const char *kind, RuniValue *payload);
int runi_emit(RuniContext *context, RuniValue *event);
char *runi_artifact(RuniContext *context, const char *name, const void *content, size_t size, const char *mime_type, RuniValue *metadata);
RuniValue *runi_exec(RuniContext *context, RuniValue *request);
RuniValue *runi_validate(RuniContext *context, RuniValue *schema, RuniValue *value);
const char *runi_encode(RuniValue *value);
RuniValue *runi_decode(RuniContext *context, const char *json);
char *runi_call_json(RuniContext *context, const char *operation, const char *arguments);
void runi_free(void *pointer);
int runi_string_length(const char *value);
#ifdef __cplusplus
}
#endif
#endif
