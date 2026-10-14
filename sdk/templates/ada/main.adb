with Runinator; with Interfaces.C; with System;
procedure Main is
 use type Interfaces.C.int;
 function Greet(Input : Runinator.Value; Services : Runinator.Context) return Runinator.Value;
 pragma Convention(C,Greet);
 function Greet(Input : Runinator.Value; Services : Runinator.Context) return Runinator.Value is
  Name : constant String := Runinator.Get_String(Input,"name",Services);
  Output : constant Runinator.Value := Runinator.Object_Value;
  Status : Interfaces.C.int;
 begin
  Status := Runinator.Message(Services,"Preparing greeting");
  Runinator.Set_Field(Output,"message",Runinator.String_Value("Hello " & Name));
  return Output;
 end Greet;
 Status : Interfaces.C.int;
begin
 Status := Runinator.Run_Action("greet",Greet'Address);
 if Status /= 0 then raise Program_Error; end if;
end Main;
