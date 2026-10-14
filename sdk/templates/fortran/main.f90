module actions
 use runinator
 implicit none
 contains
 function greet(input,context) bind(c) result(output)
  type(c_ptr),value :: input,context
  type(c_ptr) :: output
  character(:),allocatable :: name
  integer(c_int) :: status
  name=get_string(input,'name',context)
  status=message(context,'Preparing greeting'//c_null_char)
  output=new_object()
  call set_field(output,'message'//c_null_char,json_string('Hello '//name//c_null_char))
 end function
end module
program main
 use actions
 call run_action('greet',c_funloc(greet))
end program
