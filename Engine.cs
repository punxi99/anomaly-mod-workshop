using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Net;
using System.Reflection;
using System.Security.Cryptography;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;
using System.Threading.Tasks;
using System.Web.Script.Serialization;
using System.Windows.Forms;

public class Asset { public string mod, path, src, sha, original; public bool easy; }
public class Archive {
    public string name, file, sha;
    public int id;
    static readonly Dictionary<string,long> Sizes=new Dictionary<string,long> {
        {"bhs",6612076},{"sort",25883},{"skills",131011},{"fdda",195488634},{"sound",355695647},{"sss",160300234},{"taskboard",32719}};
    public long Size { get {return Sizes[name];} }
    public string DisplayName {
        get {
            switch(name) {
                case "bhs": return "Body Health System Redux";
                case "sort": return "Sorting Plus";
                case "skills": return "Haruka Skill System";
                case "fdda": return "Food, Drug and Drinks Animations";
                case "sound": return "Soundscape Overhaul 3.0";
                case "sss": return "Screen Space Shaders";
                case "taskboard": return "iTheon PDA Taskboard";
                default: return name;
            }
        }
    }
}
public class Pack { public string engine; public Archive[] archives; public Asset[] files; }
public class Change { public string path, before, after; }

public class Record { public string transaction; public List<Change> files; }

public partial class Engine {
    public static readonly string DefaultRoot = @"C:\RayLinkGames\Anomaly\game";
    public static readonly string DefaultCache = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"RayLinkModSetup","downloads");
    readonly string root, cache, state, data, journal;
    readonly Action<string> log;
    readonly Pack pack;
    readonly Asset[] selected;
    readonly string pending;
    readonly JavaScriptSerializer json = new JavaScriptSerializer { MaxJsonLength = 10000000 };
    public Engine(string target, string downloads, Action<string> report, bool taskboard=false, IEnumerable<string> mods=null) {
        root=Path.GetFullPath(target).TrimEnd(Path.DirectorySeparatorChar);
        cache=Path.GetFullPath(downloads); data=Path.Combine(root,"gamedata");
        state=Path.Combine(root,".anomaly-community-mods-v1"); journal=Path.Combine(state,"install.json"); log=report; pending=Path.Combine(state,"pending.json");
        using(var stream=Assembly.GetExecutingAssembly().GetManifestResourceStream("pack.gz"))
        using(var reader=new StreamReader(new GZipStream(stream,CompressionMode.Decompress)))
            pack=json.Deserialize<Pack>(reader.ReadToEnd());
        var ids=mods==null ? pack.archives.Where(a=>taskboard || a.name!="taskboard").Select(a=>a.name).ToArray() : mods.ToArray();
        if(ids.Any(id=>!pack.archives.Any(a=>a.name==id))) throw new IOException("Неизвестный мод в наборе.");
        selected=pack.files.Where(f=>ids.Contains(f.mod)).ToArray();
    }
    public Archive[] Catalog { get { return pack.archives; } }
    public string CatalogId {
        get {
            using(var src=Assembly.GetExecutingAssembly().GetManifestResourceStream("pack.gz"))
            using(var hash=SHA256.Create()) return BitConverter.ToString(hash.ComputeHash(src),0,6).Replace("-","");
        }
    }
    public bool IsModInstalled(string id) {
        var files=pack.files.Where(f=>f.mod==id);
        return files.Any() && files.All(f=>ValidArchive(GameFile(f.path),f.sha));
    }
    public string[] InstalledMods() {
        ValidateRoot();
        if(File.Exists(pending)) throw new IOException("Сначала завершите прерванную установку.");
        return pack.archives.Where(a=>IsModInstalled(a.name)).Select(a=>a.name).ToArray();
    }
    public void DownloadSelected(Action<int,int> progress) {
        var ids=new HashSet<string>(selected.Select(f=>f.mod));
        var archives=pack.archives.Where(a=>ids.Contains(a.name)).ToArray();
        if(archives.Length==0) throw new IOException("Выберите хотя бы один мод.");
        for(int i=0;i<archives.Length;i++) {
            var a=archives[i];
            log("Архив "+(i+1)+" из "+archives.Length+" · "+a.DisplayName);
            Fetch(a);
            progress(i+1,archives.Length);
        }
        log("Архивы проверены и готовы к установке.");
    }
    static string Hash(string path) {
        using(var stream=File.OpenRead(path)) using(var h=SHA256.Create())
            return BitConverter.ToString(h.ComputeHash(stream)).Replace("-","").ToLowerInvariant();
    }
    static string Under(string parent,string rel) {
        var path=Path.GetFullPath(Path.Combine(parent,rel));
        if(!path.StartsWith(parent+Path.DirectorySeparatorChar,StringComparison.OrdinalIgnoreCase)) throw new IOException("Некорректный путь: "+rel);
        return path;
    }
    static void CheckLinks(string p,string limit) {
        for(var s=p; s!=null && s.Length>=limit.Length; s=Path.GetDirectoryName(s))
            if((File.Exists(s)||Directory.Exists(s)) && (File.GetAttributes(s)&FileAttributes.ReparsePoint)!=0)
                throw new IOException("Обнаружена переадресация пути: "+s);
    }
    string GameFile(string rel) {
        var p=Under(data,rel); CheckLinks(p,root); return p;
    }
    void ValidateRoot() {
        var exe=Path.Combine(root,"bin","AnomalyCoopDX11AVX.exe");
        if(!File.Exists(Path.Combine(root,"fsgame.ltx")) || !File.Exists(exe) || Hash(exe)!=pack.engine)
            throw new IOException("Выберите папку game установленной RayLink Anomaly Co-op b73. Версия движка должна совпадать.");
        CheckLinks(state,root);
    }
    static void AtomicCopy(string src,string dest) {
        Directory.CreateDirectory(Path.GetDirectoryName(dest));
        var temp=dest+".tmp-"+Guid.NewGuid().ToString("N");
        try {
            File.Copy(src,temp);
            File.SetAttributes(temp,FileAttributes.Normal);
            if(File.Exists(dest)) File.Replace(temp,dest,null); else File.Move(temp,dest);
        } finally { if(File.Exists(temp)) File.Delete(temp); }
    }
    List<Change> Inspect() {
        var plan=new List<Change>();
        foreach(var f in selected) {
            var dest=GameFile(f.path);
            if(Directory.Exists(dest)) throw new IOException("На месте файла находится каталог: "+f.path);
            var before=File.Exists(dest)?Hash(dest):null;
            if(before==f.sha) continue;
            if(before!=null && before!=f.original) throw new IOException("Конфликт с другим модом: "+f.path);
            plan.Add(new Change{path=f.path,before=before,after=f.sha});
        }
        return plan;
    }
    bool ValidArchive(string p,string hash) { return File.Exists(p) && Hash(p)==hash; }
    string Fetch(Archive a) {
        var dest=Path.Combine(cache,a.file);
        if(ValidArchive(dest,a.sha)) { log("Уже скачан · "+a.DisplayName); return dest; }
        Directory.CreateDirectory(cache);
        var tmp=dest+".part-"+Guid.NewGuid().ToString("N");
        try {
            log("Скачиваю из "+(a.id==0?"GitHub":"ModDB")+" · "+a.DisplayName);
            InternetDownload.Fetch(a,tmp,log);
            if(!ValidArchive(tmp,a.sha)) throw new IOException("Скачанная версия не совпадает с каталогом: "+a.DisplayName);
            try {
                if(File.Exists(dest)) File.Replace(tmp,dest,null); else File.Move(tmp,dest);
            } catch(IOException) {
                if(!ValidArchive(dest,a.sha)) throw;
            }
        } finally { if(File.Exists(tmp)) File.Delete(tmp); }
        return dest;
    }
    static void Unpack(string archive,string dir) {
        Directory.CreateDirectory(dir);
        var tar=Path.Combine(Environment.SystemDirectory,"tar.exe");
        var args="-xf \""+archive+"\" -C \""+dir+"\"";
        using(var p=Process.Start(new ProcessStartInfo(tar,args){UseShellExecute=false,CreateNoWindow=true,RedirectStandardError=true})) {
            string error=p.StandardError.ReadToEnd(); p.WaitForExit();
            if(p.ExitCode!=0) throw new IOException("Ошибка распаковки: "+error);
        }
    }
    static void CleanUnpack(string tmp) {
        if(!Directory.Exists(tmp)) return;
        var parent=Path.GetFullPath(Path.GetTempPath()).TrimEnd(Path.DirectorySeparatorChar);
        var full=Path.GetFullPath(tmp);
        Guid token;
        const string prefix="anomaly-pack-";
        var name=Path.GetFileName(full);
        if(!String.Equals(Path.GetDirectoryName(full),parent,StringComparison.OrdinalIgnoreCase) ||
           !name.StartsWith(prefix,StringComparison.Ordinal) || !Guid.TryParseExact(name.Substring(prefix.Length),"N",out token))
            throw new IOException("Некорректная временная папка.");
        foreach(var entry in Directory.EnumerateFileSystemEntries(full,"*",SearchOption.AllDirectories)) {
            var attr=File.GetAttributes(entry);
            if((attr & FileAttributes.ReadOnly)!=0) File.SetAttributes(entry,attr & ~FileAttributes.ReadOnly);
        }
        Directory.Delete(full,true);
    }
    static string PreparedSource(string unpacked,Asset f) {
        var src=Under(unpacked,f.src);
        if(f.easy) {
            var enc=Encoding.GetEncoding(28591);
            var text=enc.GetString(File.ReadAllBytes(src)).Replace("local easyhealing=false","local easyhealing=true");
            File.WriteAllBytes(src,enc.GetBytes(text));
        }
        if(!File.Exists(src) || Hash(src)!=f.sha) throw new IOException("Контрольная сумма файла не совпала: "+f.path);
        return src;
    }
    void ValidateJournal(List<Change> changes) {
        var allowed=pack.files.ToDictionary(f=>f.path,StringComparer.OrdinalIgnoreCase);
        var seen=new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        foreach(var c in changes) {
            Asset f;
            if(!seen.Add(c.path)||!allowed.TryGetValue(c.path,out f)||c.after!=f.sha||(c.before!=null && c.before!=f.original))
                throw new IOException("Журнал установки не соответствует набору.");
        }
    }
    Record ReadRecord(string path) {
        var text=File.ReadAllText(path);
        var record=text.TrimStart().StartsWith("[")
            ? new Record{files=json.Deserialize<List<Change>>(text)} : json.Deserialize<Record>(text);
        if(record==null || record.files==null) throw new IOException("Повреждён журнал установки.");
        ValidateJournal(record.files);
        return record;
    }
    void SaveRecord(string path,Record record) {
        Directory.CreateDirectory(state);
        var temp=Under(state,"record-"+Guid.NewGuid().ToString("N")+".tmp");
        try {
            File.WriteAllText(temp,json.Serialize(record));
            if(File.Exists(path)) File.Replace(temp,path,null); else File.Move(temp,path);
        } finally { if(File.Exists(temp)) File.Delete(temp); }
    }
    bool ChangesShaders(IEnumerable<Change> changes) {
        var paths=new HashSet<string>(changes.Select(c=>c.path),StringComparer.OrdinalIgnoreCase);
        return pack.files.Any(f=>f.mod=="sss" && paths.Contains(f.path));
    }
    void Recover() {
        var operation=ReadRecord(pending);
        if(String.IsNullOrEmpty(operation.transaction)) throw new IOException("Повреждён журнал незавершённой установки.");
        if(!File.Exists(journal) || ReadRecord(journal).transaction!=operation.transaction) {
            log("Возвращаю файлы в состояние до прерванной установки…");
            Restore(operation.files);
        }
        File.Delete(pending);
    }
    void RefreshShaders() {
        var cfg=Path.Combine(root,"fsgame_a.ltx");
        if(!File.Exists(cfg)) return;
        var line=File.ReadLines(cfg).FirstOrDefault(s=>s.TrimStart().StartsWith("$app_data_root$"));
        if(line==null) return;
        var field=line.Split('|').Last().Trim().TrimEnd('\\','/');
        if(!Path.IsPathRooted(field)) return;
        var profile=Path.GetFullPath(field);
        var profiles=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData),"RayLink","profiles");
        if(!profile.StartsWith(profiles+"\\",StringComparison.OrdinalIgnoreCase) && !profile.StartsWith(root+"\\",StringComparison.OrdinalIgnoreCase)) return;
        var shaders=Under(profile,"shaders_cache");
        if(!Directory.Exists(shaders)) return;
        CheckLinks(shaders,profile.StartsWith(root+"\\",StringComparison.OrdinalIgnoreCase)?root:profiles);
        Directory.Move(shaders,Under(profile,"shaders_cache.before-mods-"+Guid.NewGuid().ToString("N")));
        log("Старый кэш шейдеров сохранён рядом с профилем. Игра создаст новый при запуске.");
    }
    void Restore(List<Change> changes) {
        foreach(var c in changes) {
            var dest=GameFile(c.path);
            var now=File.Exists(dest)?Hash(dest):null;
            if(now!=c.after && now!=c.before && now!=null) throw new IOException("После установки файл изменился: "+c.path);
            if(now!=c.before && c.before!=null && !ValidArchive(Under(state,"backup/"+c.path),c.before)) throw new IOException("Не найдена резервная копия: "+c.path);
        }
        foreach(var c in changes) {
            var dest=GameFile(c.path);
            if((File.Exists(dest)?Hash(dest):null)==c.before) continue;
            if(c.before!=null) AtomicCopy(Under(state,"backup/"+c.path),dest);
            else if(File.Exists(dest)) {
                File.SetAttributes(dest,File.GetAttributes(dest)&~FileAttributes.ReadOnly);
                File.Delete(dest);
            }
        }

    }
    public void Run(string mode) {
        Locked(delegate {
            if(File.Exists(HostPending)) {
                if(mode=="check" || Process.GetProcessesByName("AnomalyCoopDX11AVX").Length>0)
                    throw new IOException("Сначала завершите перенос доработок при закрытой игре.");
                ResumeHost();
            }
            RunLocked(mode);
        });
    }
    void Locked(Action action) {
        ValidateRoot();
        string lockName="RayLinkCommunityMods-"+BitConverter.ToString(SHA256.Create().ComputeHash(Encoding.UTF8.GetBytes(root.ToUpperInvariant()))).Replace("-","");
        using(var mutex=new Mutex(false,lockName)) {
            bool acquired;
            try { acquired=mutex.WaitOne(0); } catch(AbandonedMutexException) { acquired=true; }
            if(!acquired) throw new IOException("Уже работает другой экземпляр установщика.");
            try { action(); } finally { mutex.ReleaseMutex(); }
        }
    }
    void RunLocked(string mode) {
        if(mode!="check" && Process.GetProcessesByName("AnomalyCoopDX11AVX").Length>0) throw new IOException("Сначала выйдите из игры.");
        if(File.Exists(pending)) {
            if(mode=="check") throw new IOException("Предыдущая установка прервана. Нажмите «Установить» или «Откатить» для восстановления.");
            Recover();
        }
        if(mode=="restore") {
            if(!File.Exists(journal)) { log("Нет изменений этого установщика для отката."); return; }
            var owned=ReadRecord(journal).files; Restore(owned); if(ChangesShaders(owned)) RefreshShaders(); File.Delete(journal); log("Исходные файлы восстановлены."); return;
        }
        log("Проверяю сборку и пересечения с установленными модами…");
        var plan=Inspect();
        log("Проверено файлов: "+selected.Length+". Совпадают: "+(selected.Length-plan.Count)+". Требуют установки: "+plan.Count+".");
        if(mode=="check" || plan.Count==0) return;
        var changed=new HashSet<string>(plan.Select(p=>p.path),StringComparer.OrdinalIgnoreCase);
        var needed=pack.files.Where(f=>changed.Contains(f.path)).ToArray();
        var tmp=Path.Combine(Path.GetTempPath(),"anomaly-pack-"+Guid.NewGuid().ToString("N"));
        Directory.CreateDirectory(tmp);
        try {
            foreach(var a in pack.archives.Where(a=>needed.Any(f=>f.mod==a.name))) {
                log("Проверяю архив и распаковываю: "+a.DisplayName);
                var archive=Fetch(a); Unpack(archive,Under(tmp,a.name));
            }
            foreach(var f in needed) {
                PreparedSource(Under(tmp,f.mod),f);
            }
            var changes=File.Exists(journal)?ReadRecord(journal).files:new List<Change>();
            var ownedPaths=new HashSet<string>(changes.Select(c=>c.path),StringComparer.OrdinalIgnoreCase);
            foreach(var c in plan) {
                if(c.before!=null) {
                    var backup=Under(state,"backup/"+c.path);
                    CheckLinks(backup,root);
                    if(!ValidArchive(backup,c.before)) AtomicCopy(GameFile(c.path),backup);
                    if(!ValidArchive(backup,c.before)) throw new IOException("Исходный файл изменился: "+c.path);
                }
                if(ownedPaths.Add(c.path)) changes.Add(c);
            }
            var operation=new Record{transaction=Guid.NewGuid().ToString("N"),files=plan};
            var applied=new List<Change>();
            SaveRecord(pending,operation);
            try {
                log("Устанавливаю подготовленные файлы…");
                for(int i=0;i<needed.Length;i++) {
                    var f=needed[i]; var dest=GameFile(f.path);
                    if((File.Exists(dest)?Hash(dest):null)!=plan[i].before) throw new IOException("Файл изменился в ходе установки: "+f.path);
                    AtomicCopy(Under(Under(tmp,f.mod),f.src),dest);
                    applied.Add(plan[i]);
                }
                if(Inspect().Count!=0) throw new IOException("Итоговая проверка файлов не прошла.");
                if(ChangesShaders(plan)) RefreshShaders();
                SaveRecord(journal,new Record{transaction=operation.transaction,files=changes});
            } catch {
                Restore(applied);
                File.Delete(pending);
                throw;
            }
            File.Delete(pending);
            log("Готово. Контрольные суммы всех файлов совпали.");
        } finally {
            CleanUnpack(tmp);
        }
    }
}

public static class Program {
    [STAThread] public static int Main(string[] args) {
        ServicePointManager.SecurityProtocol|=SecurityProtocolType.Tls12;
        if((args.Length==4 || (args.Length==5 && args[4]=="--taskboard")) && new[]{"check","install","restore"}.Contains(args[0])) {
            try { using(var w=new StreamWriter(args[3],false,new UTF8Encoding(true)) { AutoFlush=true }) {
                try { new Engine(args[1],args[2],w.WriteLine,args.Length==5).Run(args[0]); return 0; }
                catch(Exception e){w.WriteLine(e.Message);return 1;}
            }} catch { return 1; }
        }
        if(args.Length!=0) return 2;
        return new System.Windows.Application().Run(new LauncherWindow().Window);
    }
}

