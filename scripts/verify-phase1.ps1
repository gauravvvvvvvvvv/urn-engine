# Local Windows validation only. No hosted CI, uploads, or automatic installs.
[CmdletBinding()]
param(
    [switch]$Baseline,
    [string[]]$WptPaths = @(),
    [switch]$Package
)

$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false
if (-not $IsWindows -or -not [Environment]::Is64BitProcess) {
    throw 'Run this script from PowerShell 7 x64 on Windows.'
}

$root = Split-Path -Parent $PSScriptRoot
$stamp = [DateTime]::UtcNow.ToString('yyyyMMdd-HHmmss-fff')
$reportDir = Join-Path $root "target/verification/$stamp"
New-Item -ItemType Directory -Path $reportDir -Force | Out-Null
$results = [System.Collections.Generic.List[object]]::new()

function Invoke-Check {
    param([string]$Name, [string[]]$CommandArgs)
    Write-Host "`n== $Name ==" -ForegroundColor Cyan
    $log = Join-Path $reportDir "$Name.log"
    $timer = [Diagnostics.Stopwatch]::StartNew()
    $code = -1
    try {
        & cargo @CommandArgs 2>&1 | Tee-Object -FilePath $log
        $code = $LASTEXITCODE
    } catch {
        $_ | Out-String | Add-Content -LiteralPath $log
        Write-Warning $_.Exception.Message
    } finally {
        $timer.Stop()
        $status = if ($code -eq 0) { 'passed' } else { 'failed' }
        $results.Add([ordered]@{
            name = $Name; status = $status; exit_code = $code
            elapsed_ms = $timer.ElapsedMilliseconds; log = "$Name.log"
            args = $CommandArgs
        })
    }
}
function Add-Skipped {
    param([string]$Name, [string]$Reason)
    $results.Add([ordered]@{ name = $Name; status = 'skipped'; reason = $Reason })
}

Push-Location $root
try {
    $revision = (& git rev-parse HEAD | Out-String).Trim()
    if ($LASTEXITCODE -ne 0) { throw 'Cannot identify source revision.' }
    $dirty = [bool](& git status --porcelain)
    if ($LASTEXITCODE -ne 0) { throw 'Cannot inspect source status.' }
    Invoke-Check 'doctor' @('xtask', 'doctor')
    Invoke-Check 'format-lint' @('xtask', 'check')
    Invoke-Check 'workspace-tests' @('test', '--locked')
    Invoke-Check 'isolation-probe' @('xtask', 'security')
    if ($Baseline) {
        Invoke-Check 'upstream-pin' @('xtask', 'upstream')
        Invoke-Check 'upstream-build' @('xtask', 'baseline')
    } else { Add-Skipped 'upstream-build' 'Pass -Baseline to build the pinned upstream checkout.' }
    Invoke-Check 'native-build' @('xtask', 'build')
    if (($results | Where-Object name -eq 'native-build').status -eq 'passed') {
        Invoke-Check 'engine-tests' @('xtask', 'test', '--', '--nocapture')
        Invoke-Check 'full-lint' @('xtask', 'check-engine')
    } else {
        Add-Skipped 'engine-tests' 'Native build failed.'
        Add-Skipped 'full-lint' 'Native build failed.'
    }
    Invoke-Check 'dependency-audit' @('xtask', 'audit')
    if ($WptPaths.Count -gt 0) {
        Invoke-Check 'upstream-wpt' (@('xtask', 'wpt') + $WptPaths)
    } else { Add-Skipped 'upstream-wpt' 'Pass -WptPaths with explicit test paths.' }
    if ($Package -and (($results | Where-Object name -eq 'engine-tests').status -eq 'passed') -and
        (($results | Where-Object name -eq 'full-lint').status -eq 'passed')) {
        Invoke-Check 'preview-package' @('xtask', 'package')
    } else { Add-Skipped 'preview-package' 'Not requested or native verification did not pass.' }
} finally {
    $report = [ordered]@{
        schema_version = 1
        revision = $revision
        dirty_checkout = $dirty
        platform = [Runtime.InteropServices.RuntimeInformation]::OSDescription
        generated_utc = [DateTime]::UtcNow.ToString('o')
        scope = 'Local developer verification; not a production or sandbox certification.'
        results = @($results.ToArray())
    }
    $report | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath (Join-Path $reportDir 'report.json') -Encoding utf8
    Pop-Location
    Write-Host "`nEvidence: $reportDir"
}
$results | ForEach-Object { [pscustomobject]$_ } |
    Format-Table name, status, exit_code, elapsed_ms
if ($results | Where-Object status -eq 'failed') { exit 1 }
exit 0
