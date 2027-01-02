# Types Korean into the app with keys as from a keyboard, and prints what the app and its window heard of each step.
param([string]$runtime, [string]$name)
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @'
using System; using System.Runtime.InteropServices; using System.Threading;
public static class Real {
  [StructLayout(LayoutKind.Sequential)] public struct Point { public int X, Y; }
  [DllImport("user32.dll")] static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
  [DllImport("user32.dll")] static extern uint MapVirtualKey(uint key, uint how);
  [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] static extern void mouse_event(uint flags, uint x, uint y, int data, UIntPtr extra);
  [DllImport("user32.dll")] static extern bool ClientToScreen(IntPtr window, ref Point at);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string kind, string title);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr window);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr window, IntPtr after, int x, int y, int w, int h, uint flags);
  public static bool Scan = true; public static int Hold = 40, Gap = 110;
  static void Put(int key, bool down) {
    uint extended = key >= 0x21 && key <= 0x2E ? 1u : 0u;
    keybd_event((byte)key, Scan ? (byte)MapVirtualKey((uint)key, 0) : (byte)0, extended | (down ? 0u : 2u), UIntPtr.Zero);
  }
  public static void Key(int key) { Put(key, true); Thread.Sleep(Hold); Put(key, false); Thread.Sleep(Gap); }
  public static void With(int held, int key) { Put(held, true); Thread.Sleep(60); Key(key); Put(held, false); Thread.Sleep(110); }
  public static void Roll(params int[] keys) {
    for (int i = 0; i < keys.Length; i++) { Put(keys[i], true); Thread.Sleep(25); if (i > 0) { Put(keys[i - 1], false); Thread.Sleep(25); } }
    Put(keys[keys.Length - 1], false);
  }
  public static void Type(string letters) { foreach (char c in letters.ToUpperInvariant()) Key(c); }
  public static Point On(IntPtr window, int x, int y) { var p = new Point { X = x, Y = y }; ClientToScreen(window, ref p); return p; }
  public static void Click(IntPtr window, int x, int y) {
    var p = On(window, x, y); SetCursorPos(p.X, p.Y); Thread.Sleep(200);
    mouse_event(2, 0, 0, 0, UIntPtr.Zero); Thread.Sleep(40); mouse_event(4, 0, 0, 0, UIntPtr.Zero); Thread.Sleep(300);
  }
}
'@
$seen = "$PWD\pictures\$name"; New-Item -ItemType Directory -Force $seen | Out-Null
$log = "$env:RUNNER_TEMP\$name.log"; $script:read = 0
function Heard([string]$step, [double]$wait = 0.8) {
  Start-Sleep $wait
  $f = [IO.File]::Open($log, 'Open', 'Read', 'ReadWrite'); $f.Position = $script:read
  $r = New-Object IO.StreamReader $f, ([Text.Encoding]::UTF8); $t = $r.ReadToEnd(); $script:read = $f.Position; $r.Dispose()
  Write-Host "--- $step"
  $t -split "`r?`n" | Where-Object { $_ -match 'TRACE|HEARD|rror' } | ForEach-Object { Write-Host "  $_" }
  $script:last = $t
}
function Look([double]$wait) {
  Start-Sleep -Milliseconds ([int]($wait * 1000))
  $f = [IO.File]::Open($log, 'Open', 'Read', 'ReadWrite'); $f.Position = $script:read
  $r = New-Object IO.StreamReader $f, ([Text.Encoding]::UTF8); $t = $r.ReadToEnd(); $script:read = $f.Position; $r.Dispose()
  ($t -split "`r?`n" | Where-Object { $_ -match 'HEARD|rror' } | ForEach-Object { ($_ -replace '.*HEARD ', '').Trim() }) -join ' | '
}
function Shot([string]$what) {
  $p = [Real]::On($window, 0, 0); $b = New-Object System.Drawing.Bitmap 400, 380
  [System.Drawing.Graphics]::FromImage($b).CopyFromScreen($p.X, $p.Y, 0, 0, $b.Size); $b.Save("$seen\$what.png")
}
$cli = (Get-ChildItem "rt\$runtime" -Recurse -Filter nsh.exe | Select-Object -First 1).FullName
if ($cli) { Remove-Item Env:NSH_RUNTIME -ErrorAction SilentlyContinue } else { $cli = "$PWD\target\debug\nsh.exe"; $env:NSH_RUNTIME = "$PWD\rt\$runtime" }
Write-Host "$(& $cli --version) $cli"
$app = Start-Process cmd -PassThru -WindowStyle Hidden -ArgumentList '/c', "$cli run App.tsx --target windows > $log 2>&1" -WorkingDirectory "$PWD\probe\app"
$window = [IntPtr]::Zero
for ($i = 0; $i -lt 60 -and $window -eq [IntPtr]::Zero; $i++) { Start-Sleep 1; $window = [Real]::FindWindow([NullString]::Value, 'Korean') }
Get-Process wsl -ErrorAction SilentlyContinue | Stop-Process -Force
[void][Real]::SetWindowPos($window, [IntPtr](-1), 300, 60, 0, 0, 1); [void][Real]::SetForegroundWindow($window); Start-Sleep 2
Write-Host "window $window, in front: $([Real]::GetForegroundWindow() -eq $window)"
if ($window -eq [IntPtr]::Zero) { Get-Content $log -Tail 40 | ForEach-Object { Write-Host "  $_" }; taskkill /F /T /PID $app.Id 2>&1 | Out-Null; return }
$tab = 9; $enter = 13; $escape = 27; $back = 8; $hangul = 0x15; $control = 0x11; $shift = 0x10; $left = 0x25
Heard 'started'
[Real]::Click($window, 100, 40); [Real]::Type('dk'); Heard 'dk'
$latin = $script:last -match 'text \[dk\]'; [Real]::Key($back); [Real]::Key($back); if ($latin) { [Real]::Key($hangul) }; Heard "back to nothing, was Latin: $latin"
$screen = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $b = New-Object System.Drawing.Bitmap $screen.Width, $screen.Height
[System.Drawing.Graphics]::FromImage($b).CopyFromScreen(0, 0, 0, 0, $b.Size); $b.Save("$seen\screen.png")
. "$PSScriptRoot\steps.ps1"
taskkill /F /T /PID $app.Id 2>&1 | Out-Null
