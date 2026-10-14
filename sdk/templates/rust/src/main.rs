mod greeting_input;
mod greeting_output;
use greeting_input::GreetingInput;
use greeting_output::GreetingOutput;
use runinator_sdk::{Context,Registry,Result};
fn greet(input: GreetingInput, context: &Context) -> Result<GreetingOutput> {
 context.message("Preparing greeting")?;
 Ok(GreetingOutput {message: format!("Hello {}",input.name)})
}
fn main() {
 let mut registry=Registry::default();
 if let Err(error)=registry.register("greet",greet).and_then(|()|registry.run()) {
  eprintln!("{error}");std::process::exit(1);
 }
}
