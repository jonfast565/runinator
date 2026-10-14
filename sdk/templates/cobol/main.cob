identification division.
program-id. runinator-package.
data division.
working-storage section.
01 action-name pic x(6) value z"greet".
01 action-status usage binary-long.
procedure division.
 call static "runi_run_cobol" using by reference action-name returning action-status
 move action-status to return-code
 goback.
end program runinator-package.

identification division.
program-id. greet.
environment division.
configuration section.
repository. function all intrinsic.
data division.
working-storage section.
01 field-name pic x(5) value z"name".
01 message-key pic x(8) value z"message".
01 name-pointer usage pointer.
01 greeting-pointer usage pointer.
01 greeting pic x(8193).
01 name-length usage binary-long.
linkage section.
01 input-value usage pointer.
01 context-value usage pointer.
01 output-value usage pointer.
01 name-bytes pic x(8192).
procedure division using input-value context-value output-value.
 call static "runi_get_string" using by value input-value by reference field-name by value context-value returning name-pointer
 if name-pointer = null goback end-if
 set address of name-bytes to name-pointer
 call static "runi_string_length" using by value name-pointer returning name-length
 if name-length > 8185 move 1 to return-code goback end-if
 move low-values to greeting
 string "Hello " name-bytes(1:name-length) x"00" into greeting end-string
 call static "runi_object" returning output-value
 call static "runi_string" using by reference greeting returning greeting-pointer
 call static "runi_set" using by value output-value by reference message-key by value greeting-pointer
 move 0 to return-code
 goback.
end program greet.
