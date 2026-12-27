param(
    [Parameter(Mandatory)][string]$HostExe,
    [Parameter(Mandatory)][string]$Out
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
Add-Type -AssemblyName System.Drawing
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class Win {
    [StructLayout(LayoutKind.Sequential)] public struct Rect { public int Left, Top, Right, Bottom; }
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string cls, string title);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hwnd, out Rect rect);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr hwnd, uint msg, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr hwnd);
    [DllImport("user32.dll")] public static extern IntPtr SetProcessDpiAwarenessContext(IntPtr value);
    [DllImport("user32.dll", EntryPoint = "GetWindowLongPtrW")] public static extern IntPtr GetWindowLongPtr(IntPtr hwnd, int index);
}
'@
[void][Win]::SetProcessDpiAwarenessContext([IntPtr](-4))

function Assert([bool]$ok, [string]$what) {
    if (-not $ok) { throw "failed: $what" }
    Write-Host "ok: $what"
}

function Wait-For([scriptblock]$check, [string]$what) {
    $deadline = (Get-Date).AddSeconds(20)
    while ((Get-Date) -lt $deadline) {
        $value = & $check
        if ($value) { return $value }
        Start-Sleep -Milliseconds 200
    }
    throw "timed out: $what"
}

function Utf8([string]$path, [string]$text) {
    [IO.File]::WriteAllText($path, $text, [Text.UTF8Encoding]::new($false))
}

New-Item -ItemType Directory -Force $Out | Out-Null
$store = Join-Path (Resolve-Path $Out) 'store'
$kind = Join-Path $store 'nsh\widgets\Board'
New-Item -ItemType Directory -Force $kind | Out-Null
Utf8 (Join-Path $kind 'snapshot.json') @'
{"v":1,"url":"nshwidgets://widget/Board","root":{"t":"col","style":{"gap":8},"children":[
  {"t":"row","style":{"gap":6},"children":[{"t":"icon","name":"flame"},{"t":"text","text":"Count {count}","style":{"size":22,"weight":"bold"}},{"t":"spacer"},{"t":"clock"}]},
  {"t":"progress","key":"progress","style":{"height":8}},
  {"t":"bars","key":"week","style":{"height":40,"gap":6}},
  {"t":"toggle","text":"Ship it","key":"t1"},
  {"t":"list","key":"events","max":12,"style":{"gap":4},"children":[{"t":"text","text":"{item.time}  {item.title}"}]},
  {"t":"row","style":{"gap":8},"children":[{"t":"button","text":"+1","action":"inc:count","style":{"pad":[6,14,6,14],"bg":["#2563eb","#60a5fa"],"fg":["#ffffff","#ffffff"],"radius":8}}]}
]}}
'@
$events = (0..11 | ForEach-Object { '{"time":"' + (8 + $_) + ':00","title":"Event ' + $_ + '"}' }) -join ','
Utf8 (Join-Path $kind 'data.json') "{`"schema`":1,`"data`":{`"count`":1,`"progress`":0.5,`"week`":[2,5,3,8],`"t1`":false,`"events`":[$events]}}"

function Show-Picture([string]$path) {
    $image = [Drawing.Bitmap]::new($path)
    for ($y = 4; $y -lt $image.Height; $y += 8) {
        $line = for ($x = 2; $x -lt $image.Width; $x += 4) {
            $p = $image.GetPixel($x, $y)
            if ($p.A -lt 128) { ' ' } else { '@%#*+=-:. '[[int][Math]::Floor($p.GetBrightness() * 9.99)] }
        }
        Write-Host (-join $line)
    }
    $image.Dispose()
}

$HostExe = (Resolve-Path $HostExe).Path
$Out = (Resolve-Path $Out).Path
$light = & $HostExe window Board --dir $store --family large --png "$Out\light.png" | Out-String | ConvertFrom-Json
$dark = & $HostExe window Board --dir $store --family large --dark --png "$Out\dark.png" | Out-String | ConvertFrom-Json
foreach ($shot in @(@('light', '#FFFFFFFF', $light), @('dark', '#FF1C1C1E', $dark))) {
    $name, $background, $scene = $shot
    $image = [Drawing.Bitmap]::new("$Out\$name.png")
    Assert ($image.Width -eq 340 -and $image.Height -ge 360) "$name picture is $($image.Width)x$($image.Height)"
    Assert ($image.GetPixel(0, 0).A -eq 0) "$name has rounded corners"
    $pixel = $image.GetPixel(6, [int]($image.Height / 2))
    Assert (('#{0:X8}' -f $pixel.ToArgb()) -eq $background) "$name background is $background"
    $colors = @{}
    for ($x = 0; $x -lt $image.Width; $x += 2) {
        for ($y = 0; $y -lt $image.Height; $y += 2) { $colors[$image.GetPixel($x, $y).ToArgb()] = 1 }
    }
    Assert ($colors.Count -gt 20) "$name draws content ($($colors.Count) colors)"
    $image.Dispose()
    Show-Picture "$Out\$name.png"
}
$actions = @($light.hits | ForEach-Object { $_.action })
foreach ($action in 'inc:count', 'toggle:t1', 'open:nshwidgets://widget/Board') {
    Assert ($actions -contains $action) "the widget can be pressed: $action"
}

$title = "nsh-widgets $store Board"
$process = Start-Process -FilePath $HostExe -ArgumentList @('window', 'Board', '--dir', "`"$store`"", '--family', 'large') -PassThru
try {
    $hwnd = Wait-For { $h = [Win]::FindWindow('NshWidgetWindow', $title); if ($h -ne [IntPtr]::Zero) { $h } } 'the window opens'
    Wait-For { [Win]::IsWindowVisible($hwnd) } 'the window shows' | Out-Null
    $ex = [Win]::GetWindowLongPtr($hwnd, -20).ToInt64()
    Assert (($ex -band 0x80) -ne 0) 'the window is not on the taskbar'
    Assert (($ex -band 0x80000) -ne 0) 'the window is layered'
    $scale = [Win]::GetDpiForWindow($hwnd) / 96
    $rect = [Win+Rect]::new()
    [void][Win]::GetWindowRect($hwnd, [ref]$rect)
    Assert (($rect.Right - $rect.Left) -eq [int][Math]::Round(340 * $scale)) "the window is $($rect.Right - $rect.Left)x$($rect.Bottom - $rect.Top) at scale $scale"

    function Press([string]$action) {
        $hit = $light.hits | Where-Object { $_.action -eq $action } | Select-Object -First 1
        $x = [int](($hit.x + $hit.w / 2) * $scale)
        $y = [int](($hit.y + $hit.h / 2) * $scale)
        $at = [IntPtr](($y -shl 16) -bor $x)
        [void][Win]::PostMessage($hwnd, 0x201, [IntPtr]1, $at)
        [void][Win]::PostMessage($hwnd, 0x202, [IntPtr]0, $at)
    }
    [void][Win]::SetCursorPos(0, 0)
    Press 'inc:count'
    Wait-For { (Get-Content "$kind\data.json" -Raw | ConvertFrom-Json).data.count -eq 2 } 'a press on +1 counts' | Out-Null
    Press 'toggle:t1'
    Wait-For { (Get-Content "$kind\data.json" -Raw | ConvertFrom-Json).data.t1 -eq $true } 'a press on the toggle switches it' | Out-Null
    $queued = Get-Content "$store\nsh\widgets\actions.jsonl" | ForEach-Object { ($_ | ConvertFrom-Json).action }
    Assert (($queued -join ' ') -eq 'inc:count toggle:t1') "the app can take the presses: $queued"

    [void][Win]::GetWindowRect($hwnd, [ref]$rect)
    [void][Win]::SetCursorPos($rect.Left + 20, $rect.Top + 20)
    [void][Win]::PostMessage($hwnd, 0x201, [IntPtr]1, [IntPtr]((20 -shl 16) -bor 20))
    Start-Sleep -Milliseconds 300
    [void][Win]::SetCursorPos($rect.Left - 180, $rect.Top + 70)
    [void][Win]::PostMessage($hwnd, 0x200, [IntPtr]1, [IntPtr]0)
    Start-Sleep -Milliseconds 300
    [void][Win]::PostMessage($hwnd, 0x202, [IntPtr]0, [IntPtr]0)
    $saved = Wait-For { if (Test-Path "$kind\window.json") { Get-Content "$kind\window.json" -Raw | ConvertFrom-Json } } 'a drag is remembered'
    Assert ($saved.x -eq $rect.Left - 200 -and $saved.y -eq $rect.Top + 50) "the window moved to $($saved.x),$($saved.y)"

    Add-Type -AssemblyName System.Windows.Forms
    $bounds = [Windows.Forms.Screen]::PrimaryScreen.Bounds
    $screen = [Drawing.Bitmap]::new($bounds.Width, $bounds.Height)
    $graphics = [Drawing.Graphics]::FromImage($screen)
    (New-Object -ComObject Shell.Application).MinimizeAll()
    Start-Sleep -Seconds 1
    $graphics.CopyFromScreen($bounds.Location, [Drawing.Point]::Empty, $bounds.Size)
    $screen.Save("$Out\screen.png")

    & $HostExe window Board --dir $store --close | Out-Null
    Assert ($LASTEXITCODE -eq 0) 'close succeeds'
    Wait-For { $process.HasExited } 'the window process ends' | Out-Null
} finally {
    if (-not $process.HasExited) { $process.Kill() }
}
Write-Host 'the Windows widget window works'
