#pragma once
#include "../native/runinator.h"
#include <functional>
#include <memory>
#include <stdexcept>
#include <string>
#include <unordered_map>
#include <vector>
#include <optional>
#include <map>

namespace runinator {
class ProviderError : public std::runtime_error {
public:
 std::string code, key;
 ProviderError(std::string code, std::string key, std::string message) : std::runtime_error(message),code(std::move(code)),key(std::move(key)) {}
};
struct ErrorDescriptor {
 std::string code, key, summary;
 ProviderError error(const std::optional<std::string>& detail=std::nullopt) const {return ProviderError(code,key,detail?summary+": "+*detail:summary);}
};
struct ProcessRequest {
 std::vector<std::string> argv;
 std::optional<std::string> cwd;
 std::map<std::string,std::string> environment;
 std::vector<std::string> remove_environment;
};
struct ProcessResult {std::string stdout_text, stderr_text; int status;};
class Value {
 std::shared_ptr<RuniValue> value_;
public:
 explicit Value(RuniValue* value = nullptr) : value_(value,runi_release) {}
 static Value object() {return Value(runi_object());}
 static Value string(const std::string& value) {return Value(runi_string(value.c_str()));}
 static Value integer(int64_t value) {return Value(runi_integer(value));}
 static Value boolean(bool value) {return Value(runi_boolean(value));}
 RuniValue* native() const {return value_.get();}
 void set(const std::string& name,const Value& value) {runi_set(native(),name.c_str(),json_object_get(value.native()));}
 Value get(const std::string& name) const {return Value(json_object_get(runi_get(native(),name.c_str())));}
 std::string string(const std::string& name,RuniContext* context) const {const char* text=runi_get_string(native(),name.c_str(),context);if(!text)throw ProviderError(context->code,context->key,context->message);return text;}
 int64_t integer(const std::string& name,RuniContext* context) const {auto value=runi_get_integer(native(),name.c_str(),context);if(context->code[0])throw ProviderError(context->code,context->key,context->message);return value;}
};
class Context {
 RuniContext* context_;
 void check(int status) const {if(status)throw ProviderError(context_->code,context_->key,context_->message);}
public:
 explicit Context(RuniContext* context): context_(context) {}
 RuniContext* native() const {return context_;}
 void checkpoint() const {check(runi_checkpoint(context_));}
 double deadline_seconds() const {auto value=runi_deadline_seconds(context_);if(value<=0)check(-1);return value;}
 std::string workspace() const {auto value=runi_workspace(context_);return value?value:"";}
 std::string operation_key(const char* explicit_key=nullptr) const {auto value=runi_operation_key(context_,explicit_key);if(!value)check(-1);return value;}
 void message(const std::string& value) const {check(runi_message(context_,value.c_str()));}
 void progress(const std::string& kind,const Value& payload) const {check(runi_progress(context_,kind.c_str(),payload.native()));}
 void emit(const Value& event) const {check(runi_emit(context_,event.native()));}
 std::string artifact(const std::string& name,const void* content,size_t size,const std::string& mime="application/octet-stream",const Value& metadata=Value::object()) const {
  auto value=runi_artifact(context_,name.c_str(),content,size,mime.c_str(),metadata.native());if(!value)check(-1);std::string path(value);runi_free(value);return path;
 }
 Value exec(const Value& request) const {auto result=runi_exec(context_,request.native());if(!result)check(-1);return Value(result);}
 ProcessResult exec(const ProcessRequest& request) const {
  auto data=Value::object();
  auto argv=json_object_new_array();for(const auto& argument:request.argv)json_object_array_add(argv,runi_string(argument.c_str()));
  runi_set(data.native(),"argv",argv);
  runi_set(data.native(),"cwd",request.cwd?runi_string(request.cwd->c_str()):nullptr);
  auto environment=runi_object();for(const auto& [name,value]:request.environment)runi_set(environment,name.c_str(),runi_string(value.c_str()));
  runi_set(data.native(),"environment",environment);
  auto removed=json_object_new_array();for(const auto& name:request.remove_environment)json_object_array_add(removed,runi_string(name.c_str()));
  runi_set(data.native(),"remove_environment",removed);
  auto result=exec(data);
  return {result.string("stdout",context_),result.string("stderr",context_),static_cast<int>(result.integer("status",context_))};
 }
};
class Registry {
 std::unordered_map<std::string,std::function<Value(const Value&,Context&)>> actions_;
 inline static thread_local std::function<Value(const Value&,Context&)>* current_=nullptr;
 static RuniValue* dispatch(RuniValue* input,RuniContext* native_context) {
  try {Context context(native_context);Value args(json_object_get(input));auto result=(*current_)(args,context);return json_object_get(result.native());}
  catch(const ProviderError& error) {runi_error(native_context,error.code.c_str(),error.key.c_str(),error.what());}
  catch(const std::exception& error) {runi_error(native_context,"FUNC004","packages.reported_error",error.what());}
  return nullptr;
 }
public:
 template<class I,class O,class Decoder,class Encoder,class Handler>
 void register_action(const std::string& name,Decoder decode,Encoder encode,Handler handler) {
  if(!actions_.emplace(name,[=](const Value& input,Context& context){I args=decode(input,context);O output=handler(args,context);return encode(output);}).second)
   throw ProviderError("FUNC001","packages.invalid_request","duplicate export "+name);
 }
 int run() {
  const char* name=std::getenv("RUNINATOR_HANDLER");auto found=actions_.find(name?name:"");if(found==actions_.end())throw ProviderError("FUNC001","packages.invalid_request","unknown export");
  current_=&found->second;int status=runi_run_one(found->first.c_str(),dispatch);current_=nullptr;return status;
 }
};
}
