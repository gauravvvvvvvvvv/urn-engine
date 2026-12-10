# SPDX-License-Identifier: MPL-2.0
# Launch matched alternating runs against the existing local performance fixture.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string] $Baseline,
    [Parameter(Mandatory)][string] $Candidate,
    [Parameter(Mandatory)][string] $Output,
    [ValidateRange(10, 100)][int] $Pairs = 10,
    [Parameter(Mandatory)][string] $Machine,
    [Parameter(Mandatory)][string] $Viewport,
    [ValidateSet('warm','cold-manual')][string] $Condition = 'warm',
    [ValidateSet('single','multi')][string] $ProcessMode = 'multi',
    [uri] $Url = 'http://127.0.0.1:8000/performance/'
)
$ErrorActionPreference = 'Stop'
if ($Condition -ne 'warm') {
    throw 'This runner cannot establish cold OS caches. Use individually controlled cold runs and the comparison tool.'
}
if (!$Url.IsLoopback -or $Url.Scheme -notin 'http','https') { throw 'Use trusted loopback fixture only.' }
if (Test-Path -LiteralPath $Output) { throw 'Output already exists; choose a fresh evidence path.' }
$baselinePath = (Resolve-Path -LiteralPath $Baseline).Path
$candidatePath = (Resolve-Path -LiteralPath $Candidate).Path
$fixture = Join-Path $PSScriptRoot '../tests/fixtures/performance/index.html'
$fixtureHash = (Get-FileHash -LiteralPath $fixture -Algorithm SHA256).Hash.ToLowerInvariant()
$served = (Invoke-WebRequest -Uri $Url -UseBasicParsing).Content
if ($served -notmatch 'URN performance fixture') { throw 'Wrong loopback fixture.' }
$keys = @('URN_SESSION_FILE','URN_LIBRARY_FILE','URN_SITE_PROFILE_DIR','URN_ADBLOCK_FILTERS','URN_EXPERIMENTAL_MULTIPROCESS','URN_DOCUMENT_INSPECTOR')
$original = @{}
foreach ($key in $keys) { $original[$key] = [Environment]::GetEnvironmentVariable($key,'Process') }
$records = [Collections.Generic.List[object]]::new()
try {
    foreach ($key in $keys) { Remove-Item -LiteralPath "Env:$key" -ErrorAction SilentlyContinue }
    if ($ProcessMode -eq 'multi') { $env:URN_EXPERIMENTAL_MULTIPROCESS = '1' }
    for ($i=0; $i -lt $Pairs; $i++) {
        $order = if ($i % 2 -eq 0) { @('baseline','candidate') } else { @('candidate','baseline') }
        foreach ($variant in $order) {
            $exe = if ($variant -eq 'baseline') { $baselinePath } else { $candidatePath }
            $sample = (& "$PSScriptRoot/profile-browser.ps1" -Executable $exe -Url $Url -Label $variant | Out-String) | ConvertFrom-Json -AsHashtable
            $sample.variant = $variant
            $sample.condition = $Condition
            $sample.machine = $Machine
            $sample.viewport = $Viewport
            $sample.process_mode = $ProcessMode
            $sample.fixture_sha256 = $fixtureHash
            $records.Add($sample)
            Write-Host "Pair $($i+1)/$Pairs $variant collected"
        }
    }
    $json = ConvertTo-Json -InputObject @($records.ToArray()) -Depth 10
    $stream = [IO.File]::Open($Output, [IO.FileMode]::CreateNew)
    try {
        $writer = [IO.StreamWriter]::new($stream, [Text.UTF8Encoding]::new($false))
        try { $writer.WriteLine($json) } finally { $writer.Dispose() }
    } finally { $stream.Dispose() }
} finally {
    foreach ($key in $keys) {
        if ($null -eq $original[$key]) {
            Remove-Item -LiteralPath "Env:$key" -ErrorAction SilentlyContinue
        } else {
            Set-Item -LiteralPath "Env:$key" -Value $original[$key]
        }
    }
}
