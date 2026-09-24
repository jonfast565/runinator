param(
    [Parameter(Mandatory = $true)]
    [string]$Version,

    [Parameter(Mandatory = $true)]
    [string]$AssetSuffix,

    [string]$Workspace = (Split-Path -Parent $PSScriptRoot),
    [string]$ReleaseDir,
    [string]$TauriBundleDir,
    [string]$PersonalTauriBundleDir,
    [string]$BackendAppsDir,
    [string]$DistRoot
)

$ErrorActionPreference = "Stop"

if (-not $ReleaseDir) {
    $ReleaseDir = Join-Path $Workspace "target/release"
}
if (-not $DistRoot) {
    $DistRoot = Join-Path $Workspace "dist"
}

$runnerOs = $env:RUNNER_OS
if (-not $runnerOs) {
    if ($IsWindows) {
        $runnerOs = "Windows"
    } elseif ($IsMacOS) {
        $runnerOs = "macOS"
    } else {
        $runnerOs = "Linux"
    }
}

if (-not $TauriBundleDir) {
    $tauriCandidates = @(
        (Join-Path $Workspace "runinator-command-center/src-tauri/target/release/bundle"),
        (Join-Path $Workspace "target/release/bundle")
    )
    $TauriBundleDir = $tauriCandidates | Where-Object { Test-Path $_ } | Select-Object -First 1
}

$editionManifestPath = Join-Path $Workspace "scripts/release-editions.json"
$editions = Get-Content -Raw $editionManifestPath | ConvertFrom-Json -AsHashtable
$readmeSource = Join-Path $Workspace "README.md"
$pluginName = switch ($runnerOs) {
    "Windows" { "runinator_plugin_console.dll" }
    "macOS" { "libruninator_plugin_console.dylib" }
    default { "libruninator_plugin_console.so" }
}

function Copy-RequiredFile {
    param([string]$Source, [string]$Destination)

    if (-not (Test-Path -LiteralPath $Source -PathType Leaf)) {
        throw "Missing release file: $Source"
    }
    Copy-Item -LiteralPath $Source -Destination $Destination -Force
}

function Copy-RequiredDirectory {
    param([string]$Source, [string]$Destination)

    if (-not (Test-Path -LiteralPath $Source -PathType Container)) {
        throw "Missing release directory: $Source"
    }
    Copy-Item -LiteralPath $Source -Destination $Destination -Recurse -Force
}

New-Item -ItemType Directory -Path $DistRoot -Force | Out-Null

foreach ($entry in $editions.GetEnumerator()) {
    $edition = $entry.Key
    $definition = $entry.Value
    $bundleName = "Runinator-$($definition.displayName)-$Version-$AssetSuffix"
    $bundleDir = Join-Path $DistRoot $bundleName

    if (Test-Path -LiteralPath $bundleDir) {
        Remove-Item -LiteralPath $bundleDir -Recurse -Force
    }
    New-Item -ItemType Directory -Path $bundleDir -Force | Out-Null

    foreach ($binary in $definition.binaries) {
        $fileName = if ($runnerOs -eq "Windows") { "$binary.exe" } else { $binary }
        Copy-RequiredFile (Join-Path $ReleaseDir $fileName) (Join-Path $bundleDir $fileName)
    }

    if ($definition.desktopAgent) {
        if ($runnerOs -eq "macOS") {
            if (-not $BackendAppsDir) {
                throw "BackendAppsDir is required when packaging macOS editions"
            }
            $desktopAgentApp = Get-ChildItem -LiteralPath $BackendAppsDir -Filter "Runinator Desktop Agent.app" -Directory -Recurse | Select-Object -First 1
            if (-not $desktopAgentApp) {
                throw "Runinator Desktop Agent app bundle was not found under $BackendAppsDir"
            }
            Copy-RequiredDirectory $desktopAgentApp.FullName (Join-Path $bundleDir $desktopAgentApp.Name)
        } else {
            $agentName = if ($runnerOs -eq "Windows") { "runinator-desktop-agent.exe" } else { "runinator-desktop-agent" }
            Copy-RequiredFile (Join-Path $ReleaseDir $agentName) (Join-Path $bundleDir $agentName)
        }
    }

    if ($definition.commandCenter) {
        $editionTauriBundleDir = if ($edition -eq "personal" -and $PersonalTauriBundleDir) { $PersonalTauriBundleDir } else { $TauriBundleDir }
        if (-not $TauriBundleDir) {
            throw "Tauri bundle directory was not found"
        }
        $commandCenterDir = Join-Path $bundleDir "runinator-command-center"
        New-Item -ItemType Directory -Path $commandCenterDir -Force | Out-Null
        Get-ChildItem -LiteralPath $editionTauriBundleDir | ForEach-Object {
            Copy-Item -LiteralPath $_.FullName -Destination (Join-Path $commandCenterDir $_.Name) -Recurse -Force
        }
        $commandCenterItems = Get-ChildItem -LiteralPath $commandCenterDir -Recurse
        if (-not $commandCenterItems) {
            throw "No Runinator Command Center artifacts were copied from $TauriBundleDir"
        }
        $desktopArtifacts = switch ($runnerOs) {
            "Windows" {
                $commandCenterItems | Where-Object { -not $_.PSIsContainer -and $_.Extension -in @(".exe", ".msi") }
            }
            "macOS" {
                $commandCenterItems | Where-Object {
                    ($_.PSIsContainer -and $_.Name.EndsWith(".app")) -or
                    (-not $_.PSIsContainer -and $_.Extension -eq ".dmg")
                }
            }
            default {
                $commandCenterItems | Where-Object { -not $_.PSIsContainer -and $_.Extension -in @(".AppImage", ".deb", ".rpm") }
            }
        }
        if (-not $desktopArtifacts) {
            throw "No platform desktop artifacts were found in $commandCenterDir"
        }
    }

    if ($definition.consolePlugin) {
        Copy-RequiredFile (Join-Path $ReleaseDir $pluginName) (Join-Path $bundleDir $pluginName)
    }

    if ($definition.starterPacks) {
        Copy-RequiredDirectory (Join-Path $Workspace "packs") (Join-Path $bundleDir "packs")
    }

    if ($definition.kubernetes) {
        Copy-RequiredDirectory (Join-Path $Workspace "deploy/k8s") (Join-Path $bundleDir "k8s")
    }

    if ($definition.supervisorConfig) {
        Copy-RequiredFile (Join-Path $Workspace "runinator-supervisor.json") (Join-Path $bundleDir "runinator-supervisor.json")
    }

    Copy-RequiredFile $readmeSource (Join-Path $bundleDir "README.md")

    $editionInfo = [ordered]@{
        edition = $edition
        display_name = $definition.displayName
        version = $Version
        description = $definition.description
        operating_profile = $edition
        data_root = $definition.dataRoot
        runtime_binaries = @($definition.binaries)
        includes_desktop_agent = [bool]$definition.desktopAgent
        includes_command_center = [bool]$definition.commandCenter
        includes_kubernetes = [bool]$definition.kubernetes
        includes_supervisor_config = [bool]$definition.supervisorConfig
    }
    $editionInfo | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath (Join-Path $bundleDir "edition.json") -Encoding utf8NoBOM

    $archivePath = Join-Path $DistRoot "$bundleName.zip"
    if (Test-Path -LiteralPath $archivePath) {
        Remove-Item -LiteralPath $archivePath -Force
    }
    Compress-Archive -Path (Join-Path $bundleDir "*") -DestinationPath $archivePath -Force
}
