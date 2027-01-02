# In each round a word is typed into a field and Tab is pressed: does the app's shortcut hear it, and does the focus move?
$at = [ordered]@{ once = 40; again = 100 }
$words = 0x58, 0x48, 0x44
function Slow($keys) { foreach ($k in $keys) { [Real]::Key($k) }; Start-Sleep -Milliseconds 700 }
function Fast($keys) { [Real]::Hold = 3; [Real]::Gap = 3; foreach ($k in $keys) { [Real]::Key($k) }; [Real]::Hold = 40; [Real]::Gap = 110 }
function Rounds([string]$what, [scriptblock]$type, [int]$rounds) {
  foreach ($from in $at.Keys) {
    $heard = 0; $moved = 0; $shown = 0
    for ($i = 1; $i -le $rounds; $i++) {
      [Real]::Click($window, 100, $at[$from]); [void](Look 0.1)
      & $type; $a = Look 0.4
      if ($a -match "$from Tab") { $heard++ }; if ($a -match 'last focus') { $moved++ }
      if ($a -notmatch 'last focus' -and $shown++ -lt 2) { Write-Host "  round $i, in front $([Real]::GetForegroundWindow() -eq $window): $a" }
      if ($i -eq 1 -and $shown -eq 0) { Write-Host "  round 1: $a" }
    }
    Write-Host "--- $what, Tab bound $(if ($from -eq 'once') { 'once' } else { 'again at each change' }): of $rounds, heard $heard, moved $moved"
  }
}
Rounds 'Korean, a syllable open for 0.7 s' { Slow $words; [Real]::Key(9) } 20
Rounds 'Korean, fast' { Fast ($words + 9) } 20
[Real]::Click($window, 100, 160); [Real]::Key($hangul); Start-Sleep -Milliseconds 500
Rounds 'Latin, 0.7 s before Tab' { Slow $words; [Real]::Key(9) } 15
Rounds 'Latin, fast' { Fast ($words + 9) } 20
Shot 'end'
