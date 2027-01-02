# The first start of Windows asks about privacy over everything else: its button for going on is pressed until it is gone.
Add-Type -AssemblyName System.Windows.Forms, UIAutomationClient, UIAutomationTypes
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Press {
  [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] static extern void mouse_event(uint flags, uint x, uint y, int data, UIntPtr extra);
  public static void At(int x, int y) { SetCursorPos(x, y); System.Threading.Thread.Sleep(200); mouse_event(2, 0, 0, 0, UIntPtr.Zero); System.Threading.Thread.Sleep(40); mouse_event(4, 0, 0, 0, UIntPtr.Zero); }
}
'@
$b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; "screen $($b.Width)x$($b.Height)"
for ($i = 0; $i -lt 10; $i++) {
  $all = [Windows.Automation.AutomationElement]::RootElement.FindAll('Children', [Windows.Automation.Condition]::TrueCondition)
  if (!$i) { "windows: " + (($all | ForEach-Object { "$($_.Current.ClassName) '$($_.Current.Name)'" }) -join ', ') }
  if (!($all | Where-Object { $_.Current.ClassName -eq 'Shell_OOBEProxy' })) { break }
  $x, $y = $(if ($b.Width -gt 1100) { 0.755, 0.794 } else { 0.847, 0.855 })
  [Press]::At([int]($b.Width * $x), [int]($b.Height * $y)); Start-Sleep 2
}
"asked $i times"
[System.Windows.Forms.SendKeys]::SendWait('{ESC}'); Start-Sleep 1
