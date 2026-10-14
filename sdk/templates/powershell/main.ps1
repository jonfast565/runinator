using module './.runinator-sdk/powershell/Runinator.psm1'
$ErrorActionPreference='Stop'
$registry=[RuninatorRegistry]::new()
$registry.Register('greet',{
 param([hashtable] $arguments,[RuninatorContext] $context)
 $context.Message('Preparing greeting')
 return @{message='Hello '+$arguments.name}
})
$registry.Run()
