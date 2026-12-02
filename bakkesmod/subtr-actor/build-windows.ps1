param(
    [string]$BuildDir = "",
    [string]$Configuration = "Release",
    [string]$BakkesModSdkDir = "",
    [switch]$Install,
    [switch]$EnableAutoload,
    [string]$BakkesModRoot = ""
)

$ErrorActionPreference = "Stop"

$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$RepoRoot = Resolve-Path (Join-Path $ScriptDir "../..")

if ($BuildDir -eq "") {
    $BuildDir = Join-Path $ScriptDir "build"
}

if ($BakkesModRoot -eq "") {
    $BakkesModRoot = Join-Path $env:APPDATA "bakkesmod\bakkesmod"
}

Push-Location $RepoRoot
try {
    cargo build -p subtr-actor-bakkesmod --release
    if ($LASTEXITCODE -ne 0) {
        throw "cargo build failed with exit code $LASTEXITCODE"
    }

    $cmakeArgs = @(
        "-S", $ScriptDir,
        "-B", $BuildDir,
        "-G", "Visual Studio 17 2022",
        "-A", "x64",
        "-DSUBTR_ACTOR_TESTBED=OFF"
    )

    if ($BakkesModSdkDir -ne "") {
        $cmakeArgs += "-DBAKKESMOD_SDK_DIR=$BakkesModSdkDir"
    }

    cmake @cmakeArgs
    if ($LASTEXITCODE -ne 0) {
        throw "cmake configure failed with exit code $LASTEXITCODE"
    }

    cmake --build $BuildDir --config $Configuration
    if ($LASTEXITCODE -ne 0) {
        throw "cmake build failed with exit code $LASTEXITCODE"
    }

    $PluginOutDir = Join-Path $BuildDir $Configuration
    New-Item -ItemType Directory -Force -Path $PluginOutDir | Out-Null
    Copy-Item `
        -Force `
        -Path (Join-Path $RepoRoot "target/release/subtr_actor_bakkesmod.dll") `
        -Destination (Join-Path $PluginOutDir "subtr_actor_bakkesmod.dll")

    $InstallLayoutDir = Join-Path $PluginOutDir "bakkesmod-install"
    $InstallLayoutPluginsDir = Join-Path $InstallLayoutDir "plugins"
    $InstallLayoutDataDir = Join-Path $InstallLayoutDir "data\subtr-actor"
    New-Item -ItemType Directory -Force -Path $InstallLayoutPluginsDir | Out-Null
    New-Item -ItemType Directory -Force -Path $InstallLayoutDataDir | Out-Null
    Copy-Item `
        -Force `
        -Path (Join-Path $PluginOutDir "SubtrActorPlugin.dll") `
        -Destination (Join-Path $InstallLayoutPluginsDir "SubtrActorPlugin.dll")
    Copy-Item `
        -Force `
        -Path (Join-Path $PluginOutDir "subtr_actor_bakkesmod.dll") `
        -Destination (Join-Path $InstallLayoutDataDir "subtr_actor_bakkesmod.dll")

    $FontSourceDir = Join-Path $PSScriptRoot "assets\fonts"
    $InstallLayoutFontsDir = Join-Path $InstallLayoutDir "data\fonts\subtr-actor"
    New-Item -ItemType Directory -Force -Path $InstallLayoutFontsDir | Out-Null
    Copy-Item -Force -Path (Join-Path $FontSourceDir "*") -Destination $InstallLayoutFontsDir

    Write-Host "Built plugin artifacts in $PluginOutDir"
    Write-Host "Prepared install layout in $InstallLayoutDir"

    if ($Install) {
        $BakkesModPluginsDir = Join-Path $BakkesModRoot "plugins"
        $BakkesModDataDir = Join-Path $BakkesModRoot "data\subtr-actor"
        $BakkesModPluginsCfg = Join-Path $BakkesModRoot "cfg\plugins.cfg"
        if (-not (Test-Path $BakkesModPluginsDir)) {
            throw "BakkesMod plugins directory not found: $BakkesModPluginsDir"
        }

        New-Item -ItemType Directory -Force -Path $BakkesModDataDir | Out-Null
        Copy-Item `
            -Force `
            -Path (Join-Path $PluginOutDir "SubtrActorPlugin.dll") `
            -Destination (Join-Path $BakkesModPluginsDir "SubtrActorPlugin.dll")
        Copy-Item `
            -Force `
            -Path (Join-Path $PluginOutDir "subtr_actor_bakkesmod.dll") `
            -Destination (Join-Path $BakkesModDataDir "subtr_actor_bakkesmod.dll")

        $BakkesModFontsDir = Join-Path $BakkesModRoot "data\fonts\subtr-actor"
        New-Item -ItemType Directory -Force -Path $BakkesModFontsDir | Out-Null
        Copy-Item -Force -Path (Join-Path $FontSourceDir "*") -Destination $BakkesModFontsDir

        Write-Host "Installed SubtrActorPlugin.dll to $BakkesModPluginsDir"
        Write-Host "Installed subtr_actor_bakkesmod.dll to $BakkesModDataDir"

        if ($EnableAutoload) {
            if (-not (Test-Path $BakkesModPluginsCfg)) {
                New-Item -ItemType File -Force -Path $BakkesModPluginsCfg | Out-Null
            }

            $AutoloadCommand = "plugin load SubtrActorPlugin"
            $ExistingAutoload = Get-Content $BakkesModPluginsCfg | Where-Object {
                $_.Trim().ToLowerInvariant() -eq $AutoloadCommand.ToLowerInvariant()
            }
            if (-not $ExistingAutoload) {
                Add-Content -Path $BakkesModPluginsCfg -Value $AutoloadCommand
                Write-Host "Added SubtrActorPlugin to $BakkesModPluginsCfg"
            }
        }
    }
}
finally {
    Pop-Location
}
