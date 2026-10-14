package main
import (
 "fmt"
 "os"
 runinator "runinator.local/sdk"
)
type GreetingInput struct { Name string `json:"name"` }
type GreetingOutput struct { Message string `json:"message"` }
func Greet(input GreetingInput, context *runinator.Context) (GreetingOutput, error) {
 if err := context.Message("Preparing greeting"); err != nil {return GreetingOutput{},err}
 return GreetingOutput{Message: "Hello " + input.Name},nil
}
func main() {
 registry := runinator.NewRegistry()
 if err := runinator.Register(registry,"Greet",Greet);err!=nil {fmt.Fprintln(os.Stderr,err);os.Exit(1)}
 if err := registry.Run();err!=nil {fmt.Fprintln(os.Stderr,err);os.Exit(1)}
}
