# SPDX-License-Identifier: MPL-2.0
[CmdletBinding()]
param(
    [string] $Executable = (Join-Path $PSScriptRoot '../target/debug/urn-engine-demo.exe'),
    [uri] $Url = 'http://127.0.0.1:8000/performance/',
    [string] $Label = 'dev',
    [ValidateRange(1, 60)] [int] $SampleSeconds = 5,
    [ValidateRange(5, 120)] [int] $StartupTimeoutSeconds = 30,
    [switch] $SampleGpu
)

if (!$Url.IsLoopback -or $Url.Scheme -notin 'http', 'https') {
    throw 'Use a local HTTP or HTTPS fixture for profiling.'
}
$exe = (Resolve-Path -LiteralPath $Executable -ErrorAction Stop).Path
$expectedTitle = 'URN performance fixture ready'
$watch = [Diagnostics.Stopwatch]::StartNew()
$browser = Start-Process -FilePath $exe -ArgumentList $Url.AbsoluteUri -PassThru
try {
    $windowMs = $null
    $fixtureMs = $null
    $pageTimings = @{}
    while ($watch.Elapsed.TotalSeconds -lt $StartupTimeoutSeconds) {
        $browser.Refresh()
        if ($browser.HasExited) { throw "Browser exited with code $($browser.ExitCode) during launch." }
        if ($null -eq $windowMs -and $browser.MainWindowHandle -ne 0) { $windowMs = $watch.Elapsed.TotalMilliseconds }
        $title = $browser.MainWindowTitle
        if ($title.StartsWith($expectedTitle, [StringComparison]::Ordinal)) {
            $fixtureMs = $watch.Elapsed.TotalMilliseconds
            if ($title -match '\[dom=([^,]+),load=([^,]+),response=([^,]+),fcp=([^\]]+)\]') {
                foreach ($measurement in @(@('dom', 1), @('load', 2), @('response', 3), @('fcp', 4))) {
                    $value = 0.0
                    if ([double]::TryParse($Matches[$measurement[1]], [Globalization.NumberStyles]::AllowDecimalPoint,
                            [Globalization.CultureInfo]::InvariantCulture, [ref]$value)) {
                        $pageTimings[$measurement[0]] = $value
                    }
                }
            }
            break
        }
        Start-Sleep -Milliseconds 25
    }
    if ($null -eq $fixtureMs) { throw 'The local fixture never reported readiness.' }

    $cpuStart = $browser.TotalProcessorTime.TotalMilliseconds
    $sampleStart = $watch.Elapsed.TotalMilliseconds
    $peakWorking = $browser.WorkingSet64
    $peakPrivate = $browser.PrivateMemorySize64
    do {
        Start-Sleep -Milliseconds 100
        $browser.Refresh()
        if ($browser.HasExited) { throw "Browser exited with code $($browser.ExitCode) during profiling." }
        $peakWorking = [Math]::Max($peakWorking, $browser.WorkingSet64)
        $peakPrivate = [Math]::Max($peakPrivate, $browser.PrivateMemorySize64)
        $wallMs = $watch.Elapsed.TotalMilliseconds - $sampleStart
    } while ($wallMs -lt ($SampleSeconds * 1000))
    $meanIdleCpu = 100 * ($browser.TotalProcessorTime.TotalMilliseconds - $cpuStart) / $wallMs
    $gpu = $null
    if ($SampleGpu) {
        $counters = @(
            '\GPU Process Memory(*)\Dedicated Usage'
            '\GPU Process Memory(*)\Shared Usage'
            '\GPU Engine(*)\Utilization Percentage'
        )
        try {
            $sample = Get-Counter -Counter $counters -SampleInterval 1 -MaxSamples 2 -ErrorAction Stop |
                Select-Object -Last 1
            $samples = $sample.CounterSamples | Where-Object {
                $_.InstanceName -like "pid_$($browser.Id)_*" -and $_.Status -in 0, 1
            }
            if ($samples) {
                $gpu = [ordered]@{
                    dedicated_bytes = ($samples | Where-Object Path -Like '*\dedicated usage' | Measure-Object CookedValue -Sum).Sum
                    shared_bytes = ($samples | Where-Object Path -Like '*\shared usage' | Measure-Object CookedValue -Sum).Sum
                    busiest_engine_percent = ($samples | Where-Object Path -Like '*\utilization percentage' | Measure-Object CookedValue -Maximum).Maximum
                }
            }
        } catch {
            Write-Warning "Windows GPU counters unavailable: $_"
        }
    }

    [ordered]@{
        build_label = $Label
        executable_sha256 = (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash.ToLowerInvariant()
        native_window_ms = [Math]::Round($windowMs, 1)
        fixture_ready_title_ms = [Math]::Round($fixtureMs, 1)
        page_dom_construction_ms = $pageTimings['dom']
        page_load_event_ms = $pageTimings['load']
        page_request_to_response_ms = $pageTimings['response']
        page_first_contentful_paint_ms = $pageTimings['fcp']
        idle_sample_ms = [Math]::Round($wallMs, 1)
        mean_idle_cpu_one_core_percent = [Math]::Round($meanIdleCpu, 2)
        peak_sampled_working_set_bytes = $peakWorking
        peak_sampled_private_bytes = $peakPrivate
        gpu_counter_sample = $gpu
    } | ConvertTo-Json
} finally {
    $browser.Refresh()
    if (!$browser.HasExited) {
        [void] $browser.CloseMainWindow()
        if (!$browser.WaitForExit(5000)) { Stop-Process -Id $browser.Id -ErrorAction SilentlyContinue }
    }
    $browser.Dispose()
}
