using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Markup;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Windows.Shell;
using Microsoft.Win32;

public static class FriendCode {
    public static string Encode(string version, Archive[] catalog, IEnumerable<string> selected) {
        var ids=new HashSet<string>(selected);
        if(ids.Count==0 || ids.Any(id=>!catalog.Any(a=>a.name==id))) throw new IOException("Сначала выберите моды из каталога.");
        return "RLM1-"+version+"-"+String.Join(".",catalog.Where(a=>ids.Contains(a.name)).Select(a=>a.name.ToUpperInvariant()));
    }
    public static string[] Decode(string raw,string version,Archive[] catalog) {
        var fields=(raw??"").Trim().ToUpperInvariant().Split('-');
        if(fields.Length!=3 || fields[0]!="RLM1") throw new IOException("Код должен начинаться с RLM1. Скопируйте его целиком.");
        if(fields[1]!=version) throw new IOException("Версии каталога различаются. Откройте тот же выпуск мастерской, что и у друга.");
        var ids=fields[2].ToLowerInvariant().Split('.');
        if(ids.Length!=ids.Distinct().Count() || ids.Any(id=>!catalog.Any(a=>a.name==id))) throw new IOException("Код содержит неизвестный или повторяющийся мод.");
        return ids;
    }
}

public class LauncherWindow {
    public readonly Window Window;
    readonly TextBox folder,code,log;
    readonly TextBlock status,count;
    readonly ProgressBar progress;
    readonly Engine catalog;
    readonly Dictionary<string,CheckBox> rows=new Dictionary<string,CheckBox>();
    static readonly Dictionary<string,string> Notes=new Dictionary<string,string> {
        {"bhs","Здоровье  /  быстрое лечение"},{"sort","Инвентарь  /  сортировка предметов"},
        {"skills","Персонаж  /  развитие навыков"},{"fdda","Анимации  /  еда, аптечки и напитки"},
        {"sound","Звук  /  окружение Зоны"},{"sss","Графика  /  освещение и шейдеры"},
        {"taskboard","КПК  /  объявления и задания"}};
    readonly SelectionStore preferences;
    bool busy, loadingSelection;
    T Get<T>(string name) where T:class {return (T)Window.FindName(name);}
    static SolidColorBrush Color(string hex) {return (SolidColorBrush)new BrushConverter().ConvertFromString(hex);}
    static Stream AssetStream(string name) {return Assembly.GetExecutingAssembly().GetManifestResourceStream(name);}
    public LauncherWindow() : this(Engine.DefaultRoot, Path.GetDirectoryName(Engine.DefaultCache)) {}
    internal LauncherWindow(string initialRoot,string preferencesDirectory) {
        preferences=new SelectionStore(preferencesDirectory);
        using(var stream=AssetStream("Shell.xaml")) Window=(Window)XamlReader.Load(stream);
        WindowChrome.SetWindowChrome(Window,new WindowChrome {CaptionHeight=0,ResizeBorderThickness=new Thickness(5),GlassFrameThickness=new Thickness(0),CornerRadius=new CornerRadius(0),UseAeroCaptionButtons=false});
        var area=SystemParameters.WorkArea;
        Window.Width=Math.Min(Window.Width,area.Width);Window.Height=Math.Min(Window.Height,area.Height);
        Window.MinWidth=Math.Min(760,area.Width);Window.MinHeight=Math.Min(485,area.Height);
        Window.SizeChanged+=(s,e)=>Get<RowDefinition>("HeroRow").Height=new GridLength(Window.ActualHeight<620?100:212);
        using(var stream=AssetStream("workshop-mark.png")) {
            var mark=BitmapFrame.Create(stream,BitmapCreateOptions.PreservePixelFormat,BitmapCacheOption.OnLoad);
            mark.Freeze();
            Window.Icon=mark;
            Get<Image>("WorkshopMark").Source=mark;
        }
        using(var stream=AssetStream("zone.jpg")) {
            var image=new BitmapImage();image.BeginInit();image.CacheOption=BitmapCacheOption.OnLoad;image.StreamSource=stream;image.EndInit();image.Freeze();
            Get<Image>("Hero").Source=image; Get<Image>("HomeHero").Source=image;
        }
        folder=Get<TextBox>("Folder");folder.Text=initialRoot; code=Get<TextBox>("Code");log=Get<TextBox>("Log");
        status=Get<TextBlock>("Status");count=Get<TextBlock>("Count");progress=Get<ProgressBar>("Progress");
        catalog=new Engine(initialRoot,Engine.DefaultCache,Report);
        string[] initial;
        try { initial=preferences.Update(InitialSelection,ids=>false); }
        catch(Exception ex) { initial=InitialSelection(); Report("Не удалось прочитать выбор модов: "+ex.Message); }
        foreach(var a in catalog.Catalog) AddRow(a,initial.Contains(a.name));
        RefreshCount(); Page("Catalog"); SetAdvanced(false);
        Click("Advanced",()=>SetAdvanced(true)); Click("BackHome",()=>SetAdvanced(false));
        foreach(var page in new[]{"Catalog","Friends","Log"}) {
            string target=page; Click("Nav"+page,()=>Page(target));
        }
        Click("OpenFriends",()=>Page("Friends"));
        Click("Min",()=>Window.WindowState=WindowState.Minimized);Click("Max",Maximize);Click("CloseWin",()=>Window.Close());
        Get<Grid>("TitleBar").MouseLeftButtonDown+=(s,e)=>{if(e.ClickCount==2) Maximize();else if(e.LeftButton==MouseButtonState.Pressed) Window.DragMove();};
        Window.Closing+=(s,e)=>{if(busy){e.Cancel=true;status.Text="Дождитесь окончания операции."; }};
        Click("Browse",()=>BrowseFolder()); Click("HomeBrowse",()=>BrowseFolder());
        foreach(var name in new[]{"Install","Download","Check","Restore","ShareInstalled"}) {
            string mode=name;Get<Button>(name).Click+=async(s,e)=>await Operate(mode);
        }
        Get<Button>("InstallPublished").Click+=async(s,e)=>await InstallPublished();
        Get<Button>("HostExport").Click+=async(s,e)=>await HostTransfer(true);
        Get<Button>("HostImport").Click+=async(s,e)=>await HostTransfer(false);
        Click("ShareSelected",()=>CopyCode(Selected()));
        Click("ApplyCode",()=>{
            var ids=FriendCode.Decode(code.Text,catalog.CatalogId,catalog.Catalog);
            preferences.Update(Selected,current=>{current.Clear();current.UnionWith(ids);return true;});
            loadingSelection=true;
            try { foreach(var pair in rows) pair.Value.IsChecked=ids.Contains(pair.Key); }
            finally { loadingSelection=false; }
            RefreshCount(); Page("Catalog"); Report("Набор друга выбран и сохранён. Нажмите «Скачать архивы» или «Установить».");
        });
    }
    class Owner:System.Windows.Forms.IWin32Window {
        public IntPtr Handle {get;private set;}
        public Owner(Window window){Handle=new System.Windows.Interop.WindowInteropHelper(window).Handle;}
    }
    void Maximize(){Window.WindowState=Window.WindowState==WindowState.Maximized?WindowState.Normal:WindowState.Maximized;}
    void Click(string name,Action action){Get<Button>(name).Click+=(s,e)=>{try {action();}catch(Exception ex){Error(ex);}};}
    void Error(Exception ex){Report("Ошибка · "+ex.Message);MessageBox.Show(Window,ex.Message,"Мастерская модов",MessageBoxButton.OK,MessageBoxImage.Warning);}
    bool BrowseFolder(){
        using(var dialog=new System.Windows.Forms.FolderBrowserDialog{SelectedPath=folder.Text,Description="Выберите папку game сборки RayLink Anomaly Co-op b73"}) {
            if(dialog.ShowDialog(new Owner(Window))!=System.Windows.Forms.DialogResult.OK) return false;
            folder.Text=dialog.SelectedPath;
            return true;
        }
    }
    void SetAdvanced(bool advanced){
        var visibility=advanced?Visibility.Visible:Visibility.Collapsed;
        foreach(var name in new[]{"Rail","AdvancedHero","AdvancedBody","BackHome"}) Get<UIElement>(name).Visibility=visibility;
        Get<ColumnDefinition>("RailWidth").Width=new GridLength(advanced?62:0);
        Get<Grid>("HomePage").Visibility=advanced?Visibility.Collapsed:Visibility.Visible;
        if(advanced) Page("Catalog");
    }
    void Page(string page){
        foreach(var name in new[]{"Catalog","Friends","Log"}){
            Get<Grid>(name+"Page").Visibility=name==page?Visibility.Visible:Visibility.Collapsed;
            Get<Button>("Nav"+name).Background=Color(name==page?"#383B2F":"#141715");
            Get<Button>("Nav"+name).Foreground=Color(name==page?"#F4BE48":"#A4A99F");
        }
    }
    string[] InitialSelection(){
        bool installed=false;
        try { installed=catalog.IsModInstalled("taskboard"); }
        catch(IOException) {} catch(UnauthorizedAccessException) {}
        return catalog.Catalog.Where(a=>a.name!="taskboard" || installed).Select(a=>a.name).ToArray();
    }
    void AddRow(Archive a,bool selected){
        var box=new CheckBox{IsChecked=selected,MinHeight=49}; AutomationProperties.SetName(box,a.DisplayName);
        var text=new StackPanel();
        text.Children.Add(new TextBlock{Text=a.DisplayName,TextWrapping=TextWrapping.Wrap,FontSize=14,FontWeight=FontWeights.SemiBold});
        text.Children.Add(new TextBlock{Text=Notes[a.name],FontSize=11,Foreground=Color("#AEB4A6")});
        var detail=new DockPanel{LastChildFill=true};
        long bytes=a.Size;
        var size=new TextBlock{VerticalAlignment=VerticalAlignment.Center,Foreground=Color("#AEB4A6"),FontFamily=new FontFamily("Consolas"),FontSize=11,Text=bytes>=1048576?String.Format("{0:0.#} МиБ",bytes/1048576.0):String.Format("{0:0} КиБ",bytes/1024.0)};
        DockPanel.SetDock(size,Dock.Right);detail.Children.Add(size);detail.Children.Add(text);
        box.Content=detail;rows.Add(a.name,box);Get<StackPanel>("ModRows").Children.Add(box);
        RoutedEventHandler changed=(s,e)=>{
            if(loadingSelection) return;
            RefreshCount();
            try { preferences.Update(Selected,ids=>box.IsChecked==true?ids.Add(a.name):ids.Remove(a.name)); }
            catch(Exception ex){Report("Не удалось сохранить выбор модов: "+ex.Message);}
        };
        box.Checked+=changed;box.Unchecked+=changed;
    }
    string[] Selected(){return catalog.Catalog.Where(a=>rows[a.name].IsChecked==true).Select(a=>a.name).ToArray();}
    void RefreshCount(){
        var ids=rows.Where(x=>x.Value.IsChecked==true).Select(x=>x.Key).ToArray();
        count.Text=String.Format("Выбрано: {0}   ·   Архивы: {1:0.#} МиБ",ids.Length,catalog.Catalog.Where(a=>ids.Contains(a.name)).Sum(a=>a.Size)/1048576.0);
        foreach(var name in new[]{"Install","Download","Check","ShareSelected"}) Get<Button>(name).IsEnabled=!busy && ids.Length>0;
    }
    void SetBusy(bool value){
        busy=value;foreach(var name in new[]{"InstallPublished","HomeBrowse","HostExport","HostImport","Browse","Restore","ShareInstalled","ApplyCode","Folder","Code","ModRows"}) Get<UIElement>(name).IsEnabled=!busy;
        progress.Visibility=busy?Visibility.Visible:Visibility.Collapsed;progress.IsIndeterminate=busy;progress.Value=0;RefreshCount();
    }
    void CopyCode(string[] ids){
        if(ids.Length==0) throw new IOException("В папке игры не найдено полностью установленных модов этой версии каталога.");
        string result=FriendCode.Encode(catalog.CatalogId,catalog.Catalog,ids);code.Text=result;code.SelectAll();Clipboard.SetText(result);
        Report("Код скопирован. Модов в наборе: "+ids.Length+".");
    }
    async Task InstallPublished(){
        if(busy) return;

        SetBusy(true);
        try {
            if(!File.Exists(Path.Combine(folder.Text,"fsgame.ltx")) && !BrowseFolder()) return;
            var engine=new Engine(folder.Text,Engine.DefaultCache,Report);
            Report("Проверяю опубликованную сборку b73…");
            var release=await Task.Run(()=>PublishedPack.Latest(engine.CatalogId));
            await Task.Run(()=>release.Install(engine,Report));
        } catch(Exception ex){Error(ex);} finally{SetBusy(false);}
    }
    async Task HostTransfer(bool create){
        if(busy) return;
        FileDialog dialog;
        if(create) dialog=new SaveFileDialog{FileName="RayLink-b73-patch.zip"};
        else dialog=new OpenFileDialog();
        dialog.Filter="ZIP мастерской (*.zip)|*.zip";
        if(dialog.ShowDialog(Window)!=true) return;
        if(!create && MessageBox.Show(Window,"Применить доработки хоста? Для недостающих файлов мастерская использует кэш или скачает архивы модов из интернета. Файлы, которые хост удалил из исходной сборки, также будут удалены. Используйте архив от знакомого хоста.","Доработки хоста",MessageBoxButton.YesNo,MessageBoxImage.Question)!=MessageBoxResult.Yes) return;
        SetBusy(true);
        try {
            var engine=new Engine(folder.Text,Engine.DefaultCache,Report);
            await Task.Run(()=>engine.HostZip(dialog.FileName,create));
        } catch(Exception ex){Error(ex);} finally{SetBusy(false);}
    }
    async Task Operate(string mode){
        if(busy) return;
        if(mode=="Restore" && MessageBox.Show(Window,"Восстановить исходные файлы всех модов, установленных мастерской в этой папке?","Откат установки",MessageBoxButton.YesNo,MessageBoxImage.Question)!=MessageBoxResult.Yes) return;
        var ids=Selected();var path=mode=="Download"?Engine.DefaultRoot:folder.Text;SetBusy(true);
        try {
            var engine=new Engine(path,Engine.DefaultCache,Report,false,ids);
            if(mode=="ShareInstalled"){Report("Проверяю установленные версии…"); CopyCode(await Task.Run(()=>engine.InstalledMods()));}
            else if(mode=="Download"){await Task.Run(()=>engine.DownloadSelected((n,total)=>Window.Dispatcher.Invoke(new Action(()=>{progress.IsIndeterminate=false;progress.Value=100.0*n/total;}))));}
            else await Task.Run(()=>engine.Run(mode.ToLowerInvariant()));
        }catch(OperationCanceledException ex){Report(ex.Message);}catch(Exception ex){Error(ex);}finally{SetBusy(false);}
    }
    void Report(string line){
        if(!Window.Dispatcher.CheckAccess()){Window.Dispatcher.Invoke(new Action(()=>Report(line)));return;}
        status.Text=line;status.ToolTip=line;log.AppendText(DateTime.Now.ToString("HH:mm")+"   "+line+Environment.NewLine);log.ScrollToEnd();
    }
}
