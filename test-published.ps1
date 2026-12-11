param(
    [Parameter(Mandatory=$true)][string]$ReferenceGame,
    [string]$ArchiveCache=(Join-Path $env:LOCALAPPDATA 'RayLinkModSetup/downloads')
)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Web.Extensions
$asm=[Reflection.Assembly]::LoadFrom((Join-Path $PSScriptRoot 'RayLink-Mod-Setup.exe'))
$fixture=Join-Path ([IO.Path]::GetTempPath()) ('workshop-sync-'+[guid]::NewGuid().ToString('N'))
$game=Join-Path $fixture game
$bin=New-Item -ItemType Directory -Path "$game/bin" -Force
Copy-Item -LiteralPath "$ReferenceGame/bin/AnomalyCoopDX11AVX.exe" -Destination $bin.FullName
Copy-Item -LiteralPath "$ReferenceGame/fsgame.ltx" -Destination $game
$logs=[Collections.Generic.List[string]]::new()
$requests=[Collections.Generic.List[string]]::new()
$report=[Action[string]]{param($message) $logs.Add($message)}
$ctor=$asm.GetType('Engine').GetConstructor([type[]]@([string],[string],[Action[string]],[bool],[Collections.Generic.IEnumerable[string]]))
$engine=$ctor.Invoke(@([string]$game,[string]$ArchiveCache,$report,$false,$null))
$serializer=[Web.Script.Serialization.JavaScriptSerializer]::new()
$channel=Join-Path $PSScriptRoot 'packages/b73'
$index=$serializer.Deserialize([IO.File]::ReadAllText("$channel/index.json"),$asm.GetType('PublishedIndex'))
foreach($key in @($index.groups.Keys)){if($key -notin @('sort','host')){$null=$index.groups.Remove($key)}}
$sync=$engine.GetType().GetMethod('SyncPublished',[Reflection.BindingFlags]'Instance,NonPublic')
$delegateType=$sync.GetParameters()[1].ParameterType
$fetch=[Management.Automation.LanguagePrimitives]::ConvertTo({
    param($item,$dest)
    $requests.Add($item.path)
    if($broken){[IO.File]::WriteAllText($dest,'invalid payload')}
    else{[IO.File]::Copy("$channel/files/$($item.sha)",$dest)}
},$delegateType)
function Sync-Fixture { $sync.Invoke($engine,@($index,$fetch)) }
$broken=$true
try{Sync-Fixture;throw 'Accepted invalid payload'}catch{if($_.Exception.ToString() -notmatch 'Повреждена загрузка'){throw}}
if(Test-Path "$game/gamedata"){throw 'Changed game before integrity verification'}
$broken=$false
$requests.Clear()
Sync-Fixture
if($requests.Count -ne $index.overrides.Length){throw 'Initial request count'}
$requests.Clear()
Sync-Fixture
if($requests.Count -or $logs[-1] -notmatch 'сборки: 0'){throw 'Repeat installation fetched payload'}
$target=$index.overrides[0]
[IO.File]::WriteAllText("$game/gamedata/$($target.path)",'local edit')
Sync-Fixture
if($requests.Count -ne 1 -or $requests[0] -ne $target.path){throw 'Incorrect repair requests'}
$backup=@(Get-ChildItem "$game/.anomaly-community-mods-v1" -Directory -Filter 'before-sync-*')
if($backup.Count -ne 1 -or [IO.File]::ReadAllText((Join-Path $backup[0].FullName $target.path)) -ne 'local edit'){throw 'Missing local backup'}
if((Get-FileHash "$game/gamedata/$($target.path)").Hash -ne $target.sha){throw 'Incorrect repaired content'}
$index.groups['sort']='0'*64
try{Sync-Fixture;throw 'Accepted invalid mod checksum'}catch{if($_.Exception.ToString() -notmatch 'расходится с индексом'){throw}}
"Verified initial installation, rejected corrupt data, zero repeated downloads, single file repair and backup."
