param(
    [string]$Destination = (Join-Path (Split-Path -Parent $PSScriptRoot) 'target/release/python'),
    [string]$Cache = (Join-Path (Split-Path -Parent $PSScriptRoot) 'target/managed-python')
)
$ErrorActionPreference = 'Stop'
$manifest = Get-Content -Raw (Join-Path $PSScriptRoot 'managed-python.json') | ConvertFrom-Json -AsHashtable
$architecture = [System.Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture.ToString()
$cpu = switch ($architecture) { 'X64' { 'x86_64' } 'Arm64' { 'aarch64' } default { throw "Unsupported managed Python architecture: $architecture" } }
$platform = if ($IsWindows) { 'pc-windows-msvc' } elseif ($IsMacOS) { 'apple-darwin' } else { 'unknown-linux-gnu' }
$target = "$cpu-$platform"
$distribution = $manifest.targets[$target]
if (-not $distribution) { throw "Managed Python is unavailable for $target" }
New-Item -ItemType Directory -Path $Cache -Force | Out-Null
$archive = Join-Path $Cache "python-$($manifest.version)-$($manifest.release)-$target.tar.gz"
if (-not (Test-Path -LiteralPath $archive) -or (Get-FileHash -Algorithm SHA256 -LiteralPath $archive).Hash.ToLowerInvariant() -ne $distribution.sha256) {
    Invoke-WebRequest -Uri $distribution.url -OutFile "$archive.partial"
    if ((Get-FileHash -Algorithm SHA256 -LiteralPath "$archive.partial").Hash.ToLowerInvariant() -ne $distribution.sha256) { Remove-Item "$archive.partial"; throw 'Managed Python checksum mismatch' }
    Move-Item -LiteralPath "$archive.partial" -Destination $archive -Force
}
$temporary = Join-Path $Cache ("extract-" + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $temporary | Out-Null
try {
    & tar -xzf $archive -C $temporary
    if ($LASTEXITCODE -ne 0) { throw 'Managed Python extraction failed' }
    $source = Join-Path $temporary 'python'
    $python = Join-Path $source $(if ($IsWindows) { 'python.exe' } else { 'bin/python3' })
    $version = & $python --version
    if ($LASTEXITCODE -ne 0 -or $version -ne "Python $($manifest.version)") { throw "Managed Python version mismatch: $version" }
    & $python -m ensurepip --default-pip
    if ($LASTEXITCODE -ne 0) { throw 'Managed Python ensurepip failed' }
    if (Test-Path -LiteralPath $Destination) { Remove-Item -LiteralPath $Destination -Recurse -Force }
    New-Item -ItemType Directory -Path (Split-Path -Parent $Destination) -Force | Out-Null
    Move-Item -LiteralPath $source -Destination $Destination
    $manifest | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $Destination 'runinator-runtime.json') -Encoding utf8NoBOM
} finally {
    Remove-Item -LiteralPath $temporary -Recurse -Force
}
Write-Host "Staged pinned Python $($manifest.version) for $target at $Destination"
