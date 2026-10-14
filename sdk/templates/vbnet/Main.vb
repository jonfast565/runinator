Imports Runinator
Public Class GreetingInput
 Public Property Name As String
End Class
Public Class GreetingOutput
 Public Property Message As String
End Class
Public Module Program
 Public Function Greet(input As GreetingInput, context As Context) As GreetingOutput
  context.Message("Preparing greeting")
  Return New GreetingOutput With {.Message = "Hello " & input.Name}
 End Function
 Public Sub Main()
  Dim registry = New Registry()
  registry.Register(Of GreetingInput,GreetingOutput)("Greet", AddressOf Greet)
  registry.RunAsync().GetAwaiter().GetResult()
 End Sub
End Module
