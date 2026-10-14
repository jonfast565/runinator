module runinator
 use iso_c_binding
 implicit none
 private
 public :: c_ptr, c_funptr, c_null_ptr, c_int, c_int64_t, c_size_t, c_char, c_null_char, c_funloc
 public :: run_action, get_string, get_integer, get_boolean, new_object, json_string, json_integer, json_boolean, set_field
 public :: checkpoint, deadline_seconds, workspace, operation_key, message, progress, emit, artifact, exec, release
 interface
  function native_run(name,handler) bind(c,name='runi_run_one') result(status)
   import c_char,c_funptr,c_int
   character(c_char),intent(in) :: name(*)
   type(c_funptr),value :: handler
   integer(c_int) :: status
  end function
  function get_string_native(value,name,context) bind(c,name='runi_get_string') result(pointer)
   import c_ptr,c_char
   type(c_ptr),value :: value,context
   character(c_char),intent(in) :: name(*)
   type(c_ptr) :: pointer
  end function
  function get_integer(value,name,context) bind(c,name='runi_get_integer') result(number)
   import c_ptr,c_char,c_int64_t
   type(c_ptr),value :: value,context
   character(c_char),intent(in) :: name(*)
   integer(c_int64_t) :: number
  end function
  function get_boolean(value,name,context) bind(c,name='runi_get_boolean') result(boolean)
   import c_ptr,c_char,c_int
   type(c_ptr),value :: value,context
   character(c_char),intent(in) :: name(*)
   integer(c_int) :: boolean
  end function
  function new_object() bind(c,name='runi_object') result(value)
   import c_ptr
   type(c_ptr) :: value
  end function
  function json_string(text) bind(c,name='runi_string') result(value)
   import c_ptr,c_char
   character(c_char),intent(in) :: text(*)
   type(c_ptr) :: value
  end function
  function json_integer(number) bind(c,name='runi_integer') result(value)
   import c_ptr,c_int64_t
   integer(c_int64_t),value :: number
   type(c_ptr) :: value
  end function
  function json_boolean(boolean) bind(c,name='runi_boolean') result(value)
   import c_ptr,c_int
   integer(c_int),value :: boolean
   type(c_ptr) :: value
  end function
  subroutine set_field(value,name,item) bind(c,name='runi_set')
   import c_ptr,c_char
   type(c_ptr),value :: value,item
   character(c_char),intent(in) :: name(*)
  end subroutine
  subroutine release(value) bind(c,name='runi_release')
   import c_ptr
   type(c_ptr),value :: value
  end subroutine
  function checkpoint(context) bind(c,name='runi_checkpoint') result(status)
   import c_ptr,c_int
   type(c_ptr),value :: context
   integer(c_int) :: status
  end function
  function deadline_seconds(context) bind(c,name='runi_deadline_seconds') result(seconds)
   import c_ptr,c_double
   type(c_ptr),value :: context
   real(c_double) :: seconds
  end function
  function workspace_native(context) bind(c,name='runi_workspace') result(pointer)
   import c_ptr
   type(c_ptr),value :: context
   type(c_ptr) :: pointer
  end function
  function operation_key_native(context,explicit) bind(c,name='runi_operation_key') result(pointer)
   import c_ptr
   type(c_ptr),value :: context,explicit
   type(c_ptr) :: pointer
  end function
  function message(context,text) bind(c,name='runi_message') result(status)
   import c_ptr,c_char,c_int
   type(c_ptr),value :: context
   character(c_char),intent(in) :: text(*)
   integer(c_int) :: status
  end function
  function progress(context,kind,payload) bind(c,name='runi_progress') result(status)
   import c_ptr,c_char,c_int
   type(c_ptr),value :: context,payload
   character(c_char),intent(in) :: kind(*)
   integer(c_int) :: status
  end function
  function emit(context,event) bind(c,name='runi_emit') result(status)
   import c_ptr,c_int
   type(c_ptr),value :: context,event
   integer(c_int) :: status
  end function
  function artifact(context,name,content,size,mime,metadata) bind(c,name='runi_artifact') result(pointer)
   import c_ptr,c_char,c_size_t
   type(c_ptr),value :: context,content,metadata
   character(c_char),intent(in) :: name(*),mime(*)
   integer(c_size_t),value :: size
   type(c_ptr) :: pointer
  end function
  function exec(context,request) bind(c,name='runi_exec') result(value)
   import c_ptr
   type(c_ptr),value :: context,request
   type(c_ptr) :: value
  end function
  function string_length(pointer) bind(c,name='strlen') result(length)
   import c_ptr,c_size_t
   type(c_ptr),value :: pointer
   integer(c_size_t) :: length
  end function
 end interface
 contains
 function from_c(pointer) result(text)
  type(c_ptr),value :: pointer
  character(:),allocatable :: text
  character(c_char),pointer :: bytes(:)
  integer :: index,length
  if (.not.c_associated(pointer)) then
   text=''
   return
  end if
  length=int(string_length(pointer))
  call c_f_pointer(pointer,bytes,[length])
  allocate(character(length) :: text)
  do index=1,length
   text(index:index)=bytes(index)
  end do
 end function
 function get_string(value,name,context) result(text)
  type(c_ptr),value :: value,context
  character(*),intent(in) :: name
  character(:),allocatable :: text
  text=from_c(get_string_native(value,trim(name)//c_null_char,context))
 end function
 function workspace(context) result(text)
  type(c_ptr),value :: context
  character(:),allocatable :: text
  text=from_c(workspace_native(context))
 end function
 function operation_key(context) result(text)
  type(c_ptr),value :: context
  character(:),allocatable :: text
  text=from_c(operation_key_native(context,c_null_ptr))
 end function
 subroutine run_action(name,handler)
  character(*),intent(in) :: name
  type(c_funptr),value :: handler
  integer(c_int) :: status
  status=native_run(trim(name)//c_null_char,handler)
  if(status/=0) stop 1
 end subroutine
end module
