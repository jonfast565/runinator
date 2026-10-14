import {Context} from "./.runinator-sdk/javascript/index.mjs";
interface GreetingInput {name: string;}
interface GreetingOutput {message: string;}
export function greet(input: GreetingInput, context: Context): GreetingOutput {
 context.message("Preparing greeting");
 return {message: "Hello " + input.name};
}
