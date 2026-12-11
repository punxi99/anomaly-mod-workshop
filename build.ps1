$ErrorActionPreference='Stop'
Push-Location $PSScriptRoot
try {
 $framework="$env:WINDIR/Microsoft.NET/Framework64/v4.0.30319"
 $libs=@('WPF/PresentationCore','WPF/PresentationFramework','WPF/WindowsBase','System.Xaml','System','System.Core','System.Windows.Forms','System.Drawing','System.Web.Extensions','System.IO.Compression','System.IO.Compression.FileSystem') | ForEach-Object { "/reference:$framework/$_.dll" }
 & "$framework/csc.exe" /nologo /target:winexe /platform:x64 /win32icon:workshop.ico /resource:workshop-mark.png,workshop-mark.png /optimize+ /utf8output /codepage:65001 @libs /resource:baseline.gz,baseline.gz /resource:pack.gz,pack.gz /resource:Shell.xaml,Shell.xaml /resource:zone.jpg,zone.jpg /resource:network/network.zip,network.zip /out:RayLink-Mod-Setup.exe Engine.cs HostZip.cs PublishedPack.cs Launcher.cs SelectionStore.cs InternetDownload.cs
 if($LASTEXITCODE){throw 'Compilation failed'}
}finally{Pop-Location}
