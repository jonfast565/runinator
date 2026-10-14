using Runinator;
public record GreetingInput(string Name);
public record GreetingOutput(string Message);
public static class Actions {
 public static GreetingOutput Greet(GreetingInput input, Context context) {
  context.Message("Preparing greeting");
  return new GreetingOutput("Hello " + input.Name);
 }
}
public static class Program {
 public static async Task Main() {
  var registry = new Registry();
  registry.Register<GreetingInput,GreetingOutput>("Greet", Actions.Greet);
  await registry.RunAsync();
 }
}
