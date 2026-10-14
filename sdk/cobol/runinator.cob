identification division.
program-id. "Runinator-Get-String".
environment division.
configuration section.
repository. function all intrinsic.
data division.
working-storage section.
01 c-name pic x(256).
linkage section.
01 input-value usage pointer.
01 field-name pic x any length.
01 context-value usage pointer.
01 result-pointer usage pointer.
procedure division using input-value field-name context-value result-pointer.
 move low-values to c-name
 string trim(field-name) x"00" into c-name end-string
 call static "runi_get_string" using by value input-value by reference c-name by value context-value returning result-pointer
 goback.
end program "Runinator-Get-String".

identification division.
program-id. "Runinator-Get-Integer".
environment division.
configuration section.
repository. function all intrinsic.
data division.
working-storage section.
01 c-name pic x(256).
linkage section.
01 input-value usage pointer.
01 field-name pic x any length.
01 context-value usage pointer.
01 result-value usage binary-long-long signed.
procedure division using input-value field-name context-value result-value.
 move low-values to c-name
 string trim(field-name) x"00" into c-name end-string
 call static "runi_get_integer" using by value input-value by reference c-name by value context-value returning result-value
 goback.
end program "Runinator-Get-Integer".

identification division.
program-id. "Runinator-Message".
environment division.
configuration section.
repository. function all intrinsic.
data division.
working-storage section.
01 c-text pic x(8193).
linkage section.
01 context-value usage pointer.
01 message-text pic x any length.
01 result-status usage binary-long.
procedure division using context-value message-text result-status.
 move low-values to c-text
 string trim(message-text) x"00" into c-text end-string
 call static "runi_message" using by value context-value by reference c-text returning result-status
 goback.
end program "Runinator-Message".
