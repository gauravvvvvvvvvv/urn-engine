# SPDX-License-Identifier: MPL-2.0
# Dot-source from PowerShell to configure the current process.
param(
    [string] $LlvmBin = $env:URN_LLVM_BIN,
    [string] $MozJsArchive = $env:MOZJS_ARCHIVE
)

if (!$IsWindows -or [Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture -ne 'X64') {
    throw 'Use x64 PowerShell 7 on Windows.'
}

if (!$LlvmBin) {
    $compiler = Get-Command clang-cl.exe -CommandType Application -ErrorAction SilentlyContinue
    $LlvmBin = if ($compiler) { Split-Path $compiler.Source } else { Join-Path $env:ProgramFiles 'LLVM/bin' }
}
$LlvmBin = (Resolve-Path -LiteralPath $LlvmBin -ErrorAction Stop).Path
foreach ($tool in 'clang-cl.exe', 'libclang.dll') {
    if (!(Test-Path -LiteralPath (Join-Path $LlvmBin $tool) -PathType Leaf)) {
        throw "LLVM $tool missing in $LlvmBin. Set URN_LLVM_BIN to the correct x64 LLVM bin directory."
    }
}
$resourceDir = & (Join-Path $LlvmBin 'clang-cl.exe') /clang:-print-resource-dir
if ($LASTEXITCODE -ne 0 -or !$resourceDir -or !(Test-Path -LiteralPath (Join-Path $resourceDir 'include/xmmintrin.h'))) {
    throw 'Clang or its resource headers are unavailable.'
}

$pinFile = Join-Path $PSScriptRoot '../upstream/servo.lock'
$pins = @{}
Get-Content -LiteralPath $pinFile | ForEach-Object {
    if ($_ -match '^(mozjs_archive|mozjs_sha256) = "([^"]+)"$') {
        $pins[$Matches[1]] = $Matches[2]
    }
}
if (!$pins.mozjs_archive -or !$pins.mozjs_sha256) {
    throw "SpiderMonkey archive name or SHA-256 missing in $pinFile."
}
if (!$MozJsArchive) {
    $MozJsArchive = Join-Path $env:USERPROFILE "Downloads/$($pins.mozjs_archive)"
}
if (!(Test-Path -LiteralPath $MozJsArchive -PathType Leaf)) {
    throw 'Set MOZJS_ARCHIVE or pass -MozJsArchive with the pinned local archive path.'
}
$MozJsArchive = (Resolve-Path -LiteralPath $MozJsArchive -ErrorAction Stop).Path
if ((Get-FileHash -LiteralPath $MozJsArchive -Algorithm SHA256).Hash -ne $pins.mozjs_sha256) {
    throw "The SpiderMonkey archive does not match upstream/servo.lock."
}

$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio/Installer/vswhere.exe'
if (!(Test-Path -LiteralPath $vswhere -PathType Leaf)) {
    throw 'Visual Studio Installer and vswhere are required.'
}
$vs = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if ($LASTEXITCODE -ne 0 -or !$vs) { throw 'Visual Studio x64 C++ Build Tools are missing.' }
Import-Module (Join-Path $vs 'Common7/Tools/Microsoft.VisualStudio.DevShell.dll') -ErrorAction Stop
Enter-VsDevShell -VsInstallPath $vs -SkipAutomaticLocation -DevCmdArguments '-arch=x64 -host_arch=x64' -ErrorAction Stop
$sdk = $env:WindowsSDKVersion
if (!$env:WindowsSdkDir -or !$sdk -or
    !(Test-Path -LiteralPath (Join-Path $env:WindowsSdkDir "Include/${sdk}um/Windows.h")) -or
    !(Test-Path -LiteralPath (Join-Path $env:WindowsSdkDir "Lib/${sdk}um/x64/kernel32.lib"))) {
    throw 'An installed Windows SDK with x64 headers and libraries is required.'
}

$cmakeTools = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.CMake.Project -property installationPath
if ($LASTEXITCODE -eq 0 -and $cmakeTools) {
    $toolsRoot = Join-Path $cmakeTools 'Common7/IDE/CommonExtensions/Microsoft/CMake'
    foreach ($toolPath in 'CMake/bin/cmake.exe', 'Ninja/ninja.exe') {
        $installedTool = Join-Path $toolsRoot $toolPath
        $toolName = Split-Path -Leaf $installedTool
        if (!(Get-Command $toolName -CommandType Application -ErrorAction SilentlyContinue) -and
            (Test-Path -LiteralPath $installedTool -PathType Leaf)) {
            $env:Path = "$(Split-Path $installedTool);$env:Path"
        }
    }
}

$env:LIBCLANG_PATH = $LlvmBin
$env:MOZJS_ARCHIVE = $MozJsArchive
if ($LlvmBin -notin ($env:Path -split ';')) {
    $env:Path = "$LlvmBin;$env:Path"
}
Write-Output "Windows SDK $($sdk.TrimEnd('\')) and pinned SpiderMonkey archive verified."
