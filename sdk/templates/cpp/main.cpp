#include ".runinator-sdk/cpp/runinator.hpp"
struct GreetingInput {std::string name;};
struct GreetingOutput {std::string message;};
GreetingOutput greet(GreetingInput input,runinator::Context& context) {
 context.message("Preparing greeting");return {"Hello "+input.name};
}
int main() {
 runinator::Registry registry;
 registry.register_action<GreetingInput,GreetingOutput>("greet",
  [](const runinator::Value& value,runinator::Context& context){return GreetingInput{value.string("name",context.native())};},
  [](const GreetingOutput& value){auto output=runinator::Value::object();output.set("message",runinator::Value::string(value.message));return output;},greet);
 return registry.run();
}
