with Interfaces.C.Strings; use Interfaces.C.Strings;
package body Runinator is
 use type chars_ptr;
 function String_Native(Text : chars_ptr) return Value with Import, Convention => C, External_Name => "runi_string";
 procedure Set_Native(Record_Value : Value; Name : chars_ptr; Item : Value) with Import, Convention => C, External_Name => "runi_set";
 function Get_String_Native(Record_Value : Value; Name : chars_ptr; Services : Context) return chars_ptr with Import, Convention => C, External_Name => "runi_get_string";
 function Get_Integer_Native(Record_Value : Value; Name : chars_ptr; Services : Context) return Interfaces.C.long_long with Import, Convention => C, External_Name => "runi_get_integer";
 function Workspace_Native(Services : Context) return chars_ptr with Import, Convention => C, External_Name => "runi_workspace";
 function Key_Native(Services : Context; Explicit_Key : chars_ptr) return chars_ptr with Import, Convention => C, External_Name => "runi_operation_key";
 function Message_Native(Services : Context; Text : chars_ptr) return Interfaces.C.int with Import, Convention => C, External_Name => "runi_message";
 function Progress_Native(Services : Context; Kind : chars_ptr; Payload : Value) return Interfaces.C.int with Import, Convention => C, External_Name => "runi_progress";
 function Artifact_Native(Services : Context; Name : chars_ptr; Content : System.Address; Size : Interfaces.C.size_t; Mime : chars_ptr; Metadata : Value) return chars_ptr with Import, Convention => C, External_Name => "runi_artifact";
 procedure Error_Native(Services : Context; Code : chars_ptr; Key : chars_ptr; Message : chars_ptr) with Import, Convention => C, External_Name => "runi_error";
 function Run_Native(Name : chars_ptr; Callback : System.Address) return Interfaces.C.int with Import, Convention => C, External_Name => "runi_run_one";
 function To_String(Pointer : chars_ptr) return String is
 begin
  if Pointer = Null_Ptr then return ""; end if;
  return Interfaces.C.Strings.Value(Pointer);
 end To_String;
 function String_Value(Text : String) return Value is
  Pointer : chars_ptr := New_String(Text);
  Result : constant Value := String_Native(Pointer);
 begin Free(Pointer); return Result; end String_Value;
 procedure Set_Field(Record_Value : Value; Name : String; Item : Value) is
  Pointer : chars_ptr := New_String(Name);
 begin Set_Native(Record_Value,Pointer,Item); Free(Pointer); end Set_Field;
 function Get_String(Record_Value : Value; Name : String; Services : Context) return String is
  Pointer : chars_ptr := New_String(Name);
  Result : constant String := To_String(Get_String_Native(Record_Value,Pointer,Services));
 begin Free(Pointer); return Result; end Get_String;
 function Get_Integer(Record_Value : Value; Name : String; Services : Context) return Interfaces.C.long_long is
  Pointer : chars_ptr := New_String(Name);
  Result : constant Interfaces.C.long_long := Get_Integer_Native(Record_Value,Pointer,Services);
 begin Free(Pointer); return Result; end Get_Integer;
 function Workspace(Services : Context) return String is
 begin return To_String(Workspace_Native(Services)); end Workspace;
 function Operation_Key(Services : Context) return String is
 begin return To_String(Key_Native(Services,Null_Ptr)); end Operation_Key;
 function Message(Services : Context; Text : String) return Interfaces.C.int is
  Pointer : chars_ptr := New_String(Text);
  Result : constant Interfaces.C.int := Message_Native(Services,Pointer);
 begin Free(Pointer); return Result; end Message;
 function Progress(Services : Context; Kind : String; Payload : Value) return Interfaces.C.int is
  Pointer : chars_ptr := New_String(Kind);
  Result : constant Interfaces.C.int := Progress_Native(Services,Pointer,Payload);
 begin Free(Pointer); return Result; end Progress;
 function Artifact(Services : Context; Name : String; Content : String; Mime_Type : String := "application/octet-stream"; Metadata : Value := Null_Value) return String is
  Name_Ptr : chars_ptr := New_String(Name);
  Mime_Ptr : chars_ptr := New_String(Mime_Type);
  Path : chars_ptr := Artifact_Native(Services,Name_Ptr,Content'Address,Interfaces.C.size_t(Content'Length),Mime_Ptr,Metadata);
  Result : constant String := To_String(Path);
 begin Free(Name_Ptr);Free(Mime_Ptr);Free(Path);return Result;end Artifact;
 procedure Report_Error(Services : Context; Code : String; Key : String; Message : String) is
  Code_Ptr : chars_ptr := New_String(Code);Key_Ptr : chars_ptr := New_String(Key);Message_Ptr : chars_ptr := New_String(Message);
 begin Error_Native(Services,Code_Ptr,Key_Ptr,Message_Ptr);Free(Code_Ptr);Free(Key_Ptr);Free(Message_Ptr);end Report_Error;
 function Run_Action(Name : String; Callback : System.Address) return Interfaces.C.int is
  Pointer : chars_ptr := New_String(Name);Result : constant Interfaces.C.int := Run_Native(Pointer,Callback);
 begin Free(Pointer);return Result;end Run_Action;
end Runinator;
