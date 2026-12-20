param(
 [Parameter(Mandatory=$true)][string]$Exe,
 [string]$ReferenceGame="C:\RayLinkGames\Anomaly\game",
 [string]$Cache="$env:LOCALAPPDATA\RayLinkModSetup\downloads"
)
$ErrorActionPreference="Stop"
$Exe=(Resolve-Path -LiteralPath $Exe).Path
$dir=Join-Path ([IO.Path]::GetTempPath()) ("workshop-test-"+[guid]::NewGuid().ToString("N"))
$game=Join-Path $dir game
New-Item -ItemType Directory -Path "$game\bin","$game\gamedata" | Out-Null
Write-Output "Test folder $dir"
Copy-Item "$ReferenceGame\bin\AnomalyCoopDX11AVX.exe" "$game\bin"
Copy-Item "$ReferenceGame\fsgame.ltx" $game
function Invoke-WorkshopFixture([string]$action,[string]$argPath=""){
 $log=Join-Path $dir ("$action-"+[guid]::NewGuid().ToString("N")+".log")
 & $Exe $action $game $Cache $log $argPath | Out-Null
 Get-Content -Encoding UTF8 $log | Write-Host
 if($LASTEXITCODE -ne 0){throw "Failed $action"}
}
Invoke-WorkshopFixture sync
Invoke-WorkshopFixture import "$PSScriptRoot\v1.zip"
Invoke-WorkshopFixture audit
$path=Join-Path $game "gamedata\scripts\workshop_world_sprint.script"
$want=(Get-FileHash $path).Hash
Set-Content -LiteralPath $path -Value "local-test"
Invoke-WorkshopFixture sync
if((Get-FileHash $path).Hash -ne $want){throw 'Wrong SHA-256'}
Invoke-WorkshopFixture restore
if((Get-Content $path -Raw).Trim() -ne 'local-test'){throw 'Rollback failed'}
Write-Output "Passed. Test files and logs remain in $dir"

