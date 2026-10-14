import {Context} from "./.runinator-sdk/javascript/index.mjs";
/** @typedef {Object} GreetingInput
 * @property {string} name
 */
/** @typedef {Object} GreetingOutput
 * @property {string} message
 */
/**
 * @param {GreetingInput} input
 * @param {Context} context
 * @returns {GreetingOutput}
 */
export function greet(input, context) {
  context.message("Preparing greeting");
  return {message: "Hello " + input.name};
}
