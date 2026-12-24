param(
    [Parameter(Mandatory)][int]$Root,
    [string]$Game = 'HITMAN3',
    [int]$PlayingMask = 0xF00,
    [string]$Lock = 'C:\Projects\Tickora\work\gpu.lock',
    [int]$EverySeconds = 5,
    [int]$AwaySeconds = 120,
    [switch]$Once
)

$fullMask = [int]([math]::Pow(2, [Environment]::ProcessorCount) - 1)
$ownsLock = $false
$state = ''

Add-Type -Namespace GameMode -Name Input -MemberDefinition @'
[StructLayout(LayoutKind.Sequential)] public struct Last { public uint Size; public uint Tick; }
[DllImport("user32.dll")] static extern bool GetLastInputInfo(ref Last last);
[DllImport("kernel32.dll")] static extern uint GetTickCount();
public static uint IdleSeconds() {
    Last last = new Last();
    last.Size = 8;
    GetLastInputInfo(ref last);
    return unchecked(GetTickCount() - last.Tick) / 1000;
}
'@

function Get-Workers {
    $all = Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId, Name, ExecutablePath, CommandLine
    $children = $all | Group-Object ParentProcessId -AsHashTable -AsString
    $found = @{}
    $queue = [System.Collections.Queue]::new()
    $queue.Enqueue($Root)
    while ($queue.Count) {
        $id = $queue.Dequeue()
        if ($found.ContainsKey($id)) { continue }
        $found[$id] = $true
        foreach ($child in $children["$id"]) { $queue.Enqueue([int]$child.ProcessId) }
    }
    foreach ($one in $all) {
        $ours = $one.ExecutablePath -like 'C:\Projects\Tickora\*'
        $builds = $one.Name -in 'cargo.exe', 'rustc.exe', 'clippy-driver.exe', 'rustdoc.exe' -and $one.CommandLine -match 'Projects[\\/]Tickora'
        if ($ours -or $builds) { $found[[int]$one.ProcessId] = $true }
    }
    $cargo = @{}
    $all | Where-Object Name -eq 'cargo.exe' | ForEach-Object { $cargo[[int]$_.ProcessId] = $true }
    foreach ($one in $all) {
        $parent = [int]$one.ParentProcessId
        if ($found.ContainsKey([int]$one.ProcessId) -and $cargo.ContainsKey($parent)) { $found[$parent] = $true }
    }
    $found.Keys
}

function Set-Workers($mask, $class) {
    $count = 0
    foreach ($id in Get-Workers) {
        try {
            $process = Get-Process -Id $id -ErrorAction Stop
            if ([int]$process.ProcessorAffinity -ne $mask) { $process.ProcessorAffinity = $mask }
            if ("$($process.PriorityClass)" -ne $class) { $process.PriorityClass = $class }
            $count++
        } catch { continue }
    }
    $count
}

try {
    while (Get-Process -Id $Root -ErrorAction SilentlyContinue) {
        $running = [bool](Get-Process -Name $Game -ErrorAction SilentlyContinue)
        $playing = $running -and [GameMode.Input]::IdleSeconds() -lt $AwaySeconds
        if ($playing) {
            $count = Set-Workers $PlayingMask 'BelowNormal'
            if (-not $ownsLock -and -not (Test-Path $Lock)) {
                try { New-Item -ItemType Directory -Path $Lock -ErrorAction Stop | Out-Null; $ownsLock = $true; 'gpu measurements paused' } catch { }
            }
        } else {
            if ($state -ne 'free') { $count = Set-Workers $fullMask 'Normal' }
            if ($ownsLock) { Remove-Item $Lock; $ownsLock = $false; 'gpu measurements allowed' }
        }
        $now = if ($playing) { 'limited' } else { 'free' }
        if ($now -ne $state) { "$now, $count processes"; $state = $now }
        if ($Once) { break }
        Start-Sleep -Seconds $EverySeconds
    }
} finally {
    if ($ownsLock) { Remove-Item $Lock }
    if (-not $Once -and $state -eq 'limited') { Set-Workers $fullMask 'Normal' | Out-Null }
}
