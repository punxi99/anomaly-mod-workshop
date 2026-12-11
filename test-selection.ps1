param([string]$InstalledGame)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName PresentationFramework,PresentationCore,WindowsBase
$asm=[Reflection.Assembly]::LoadFrom((Join-Path $PSScriptRoot 'RayLink-Mod-Setup.exe'))
$ctor=$asm.GetType('LauncherWindow').GetConstructor('Instance,NonPublic',$null,[type[]]@([string],[string]),$null)
$fixture=Join-Path ([IO.Path]::GetTempPath()) ('workshop-selection-'+[guid]::NewGuid().ToString('N'))
$empty=Join-Path $fixture game
$settings=Join-Path $fixture preferences
function Open-Workshop($root,$prefs){$ctor.Invoke([string[]]@($root,$prefs)).Window}
function Box($w,$name){@($w.FindName('ModRows').Children | Where-Object {[Windows.Automation.AutomationProperties]::GetName($_) -eq $name})[0]}
function Press($w,$button){$w.FindName($button).RaiseEvent([Windows.RoutedEventArgs]::new([Windows.Controls.Primitives.ButtonBase]::ClickEvent))}
function Require($value,$msg){if(!$value){throw $msg}}
$pda='iTheon PDA Taskboard'
$w=Open-Workshop $empty $settings
Require ($w.FindName('HomePage').Visibility -eq 'Visible' -and $w.FindName('AdvancedBody').Visibility -eq 'Collapsed') 'simple mode at startup'
Press $w Advanced
Require ($w.FindName('AdvancedBody').Visibility -eq 'Visible' -and $w.FindName('HomePage').Visibility -eq 'Collapsed') 'advanced mode'
Press $w BackHome
Require ($w.FindName('HomePage').Visibility -eq 'Visible') 'return to simple mode'
Press $w Advanced
Require (!((Box $w $pda).IsChecked)) 'clean profile'
(Box $w $pda).IsChecked=$true
Press $w NavLog
Press $w NavFriends
$w.FindName('Code').Text='RLM1-DE2D6BF76CE1-SORT'
Require ((Box $w $pda).IsChecked) 'navigation and typing'
$w.Close()
$w=Open-Workshop $empty $settings
Require ((Box $w $pda).IsChecked) 'manual selection lost after restart'
$stale=Open-Workshop $empty $settings
(Box $w $pda).IsChecked=$false
(Box $stale 'Sorting Plus').IsChecked=$false
$stale.Close(); $w.Close()
$w=Open-Workshop $empty $settings
Require ((!((Box $w $pda).IsChecked)) -and (!((Box $w 'Sorting Plus').IsChecked))) 'stale window overwrote clicks'
$w.FindName('Code').Text='RLM1-DE2D6BF76CE1-SORT.TASKBOARD'
Press $w ApplyCode
$w.Close()
$w=Open-Workshop $empty $settings
Require (((Box $w $pda).IsChecked) -and (@($w.FindName('ModRows').Children | Where-Object IsChecked).Count -eq 2)) 'friend code with PDA'
$w.FindName('Code').Text='RLM1-DE2D6BF76CE1-SORT'
Press $w ApplyCode
$w.Close()
$w=Open-Workshop $empty $settings
Require ((!((Box $w $pda).IsChecked)) -and ((Box $w 'Sorting Plus').IsChecked)) 'friend code without PDA'
(Box $w 'Sorting Plus').IsChecked=$false
$w.Close()
$w=Open-Workshop $empty $settings
Require (@($w.FindName('ModRows').Children | Where-Object IsChecked).Count -eq 0) 'empty selection'
$w.Close()
if($InstalledGame){
 $prefs=Join-Path $fixture migration
 $w=Open-Workshop $InstalledGame $prefs
 Require ((Box $w $pda).IsChecked) 'installed PDA was not detected'
 (Box $w $pda).IsChecked=$false
 $w.Close()
 $w=Open-Workshop $InstalledGame $prefs
 Require (!((Box $w $pda).IsChecked)) 'stored override was lost'
 $w.Close()
}
"Selection regression checks passed."
