using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Reflection;
using System.Text;
using System.Text.RegularExpressions;

public class HostManifest {
    public string format;
    public List<Change> files;
    public string catalog;
    public string[] mods;
}
public partial class Engine {
    static readonly HashSet<string> folders = new HashSet<string>("anims configs levels materials meshes particles scripts shaders sounds textures spawns".Split());
    static readonly HashSet<string> types = new HashSet<string>(".ogg .script .dds .ltx .ogf .xml .thm .ps .h .anm .omf .vs .ini .s .snd_env .lua .ppe .json .pg .pe .ds .hs .bmp .tga .spawn .level .geom .cform .xr .ogm .seq .anm2 .object .bones .details .ai .graph .hom .dm .wav".Split());
    static bool SharedPath(string rel) {
        if(String.IsNullOrEmpty(rel) || rel.Length>220) return false;
        if(rel.Equals("meshes/dynamics/weapons/wpn_eat/food/wpn_eat_plate.ogf.bak",StringComparison.OrdinalIgnoreCase)) return true; // Distributed and verified by the FDDA catalog.
        var parts=rel.Split('/');
        if(parts.Length<2 || !folders.Contains(parts[0].ToLowerInvariant()) ||
           !types.Contains(Path.GetExtension(rel).ToLowerInvariant()) ||
           rel.Equals("configs/axr_options.ltx",StringComparison.OrdinalIgnoreCase)) return false;
        return parts.All(p=>p.Length>0 && !p.StartsWith(".") && !p.EndsWith(".") && !p.EndsWith(" ") &&
               p.IndexOfAny(Path.GetInvalidFileNameChars())<0 &&
               !Regex.IsMatch(p,@"^(CON|PRN|AUX|NUL|COM[1-9¹²³]|LPT[1-9¹²³])([.]|$)",RegexOptions.IgnoreCase));
    }
    static bool PersonalLanguage(string rel) {
        return String.Equals(rel,"configs/localization.ltx",StringComparison.OrdinalIgnoreCase);
    }
    Dictionary<string,string> Baseline() {
        using(var stream=Assembly.GetExecutingAssembly().GetManifestResourceStream("baseline.gz"))
        using(var reader=new StreamReader(new GZipStream(stream,CompressionMode.Decompress)))
            return new Dictionary<string,string>(json.Deserialize<Dictionary<string,string>>(reader.ReadToEnd()),StringComparer.OrdinalIgnoreCase);
    }
    IEnumerable<string> SharedFiles(string dir) {
        CheckLinks(dir,root);
        foreach(var f in Directory.EnumerateFiles(dir)) {
            var rel=f.Substring(data.Length+1).Replace(Path.DirectorySeparatorChar,'/');
            if(SharedPath(rel)) { CheckLinks(f,root); yield return rel; }
        }
        foreach(var d in Directory.EnumerateDirectories(dir)) {
            var name=Path.GetFileName(d);
            if(name.StartsWith(".") || (dir==data && !folders.Contains(name.ToLowerInvariant()))) continue;
            foreach(var rel in SharedFiles(d)) yield return rel;
        }
    }
    public void HostZip(string path,bool create) {
        Locked(delegate {
            if(Process.GetProcessesByName("AnomalyCoopDX11AVX").Length>0) throw new IOException("Сначала выйдите из игры.");
            if(File.Exists(pending)) throw new IOException("Сначала завершите прерванную установку каталога.");
            if(create) {
                if(File.Exists(HostPending)) throw new IOException("Сначала завершите предыдущий импорт.");
                ExportHost(path);
            } else {
                ResumeHost();
                ImportHost(path);
            }
        });
    }
    void ExportHost(string path) {
        var baseline=Baseline();
        var current=new Dictionary<string,string>(StringComparer.OrdinalIgnoreCase);
        log("Сравниваю папку игры с b73 и версиями файлов в каталоге…");
        foreach(var rel in SharedFiles(data).Where(rel=>!PersonalLanguage(rel))) current.Add(rel,Hash(GameFile(rel)));
        var catalogFiles=pack.files.Where(f=> {
            string actual, original;
            baseline.TryGetValue(f.path,out original);
            return current.TryGetValue(f.path,out actual) && actual==f.sha && actual!=original;
        });
        var mods=new HashSet<string>(catalogFiles.Select(f=>f.mod));
        foreach(var f in pack.files.Where(f=>mods.Contains(f.mod))) baseline[f.path]=f.sha;
        var list=new List<Change>();
        var temp=path+"."+Guid.NewGuid().ToString("N")+".tmp";
        if(Path.GetFullPath(path).StartsWith(root+Path.DirectorySeparatorChar,StringComparison.OrdinalIgnoreCase))
            throw new IOException("Сохраните ZIP вне папки игры.");
        try {
            using(var output=new FileStream(temp,FileMode.CreateNew))
            using(var zip=new ZipArchive(output,ZipArchiveMode.Create)) {
                foreach(var pair in current) {
                    var rel=pair.Key;
                    string original; baseline.TryGetValue(rel,out original);
                    if(pair.Value==original) continue;
                    using(var input=File.OpenRead(GameFile(rel)))
                    using(var hash=System.Security.Cryptography.SHA256.Create()) {
                        var actual=BitConverter.ToString(hash.ComputeHash(input)).Replace("-","").ToLowerInvariant();
                        if(actual!=pair.Value) throw new IOException("Файл изменился во время проверки: "+rel);
                        input.Position=0;
                        using(var dst=zip.CreateEntry("gamedata/"+rel,CompressionLevel.Optimal).Open()) input.CopyTo(dst);
                    }
                    list.Add(new Change{path=rel,before=original,after=pair.Value});
                }
                foreach(var pair in baseline.Where(p=>SharedPath(p.Key) && !PersonalLanguage(p.Key) && !current.ContainsKey(p.Key)))
                    list.Add(new Change{path=pair.Key,before=pair.Value});
                using(var writer=new StreamWriter(zip.CreateEntry("manifest.json").Open(),new UTF8Encoding(false)))
                    writer.Write(json.Serialize(new HostManifest{format="raylink-b73-v2",catalog=CatalogId,mods=mods.OrderBy(m=>m).ToArray(),files=list}));
            }
            if(File.Exists(path)) File.Replace(temp,path,null); else File.Move(temp,path);
            log(String.Format("Компактный ZIP готов. Файлов внутри: {0}, удалений: {1}, модов по ссылке на каталог: {2}. {3}",list.Count(c=>c.after!=null),list.Count(c=>c.after==null),mods.Count,path));
        } finally { if(File.Exists(temp)) File.Delete(temp); }
    }
    string HostPending { get {return Path.Combine(state,"host-pending.json");} }
    string Receipt { get {return Path.Combine(state,"host-files.json");} }
    string Stage(string id) { return Under(state,"host-"+Guid.ParseExact(id,"N").ToString("N")); }
    void ResumeHost() {
        if(!File.Exists(HostPending)) return;
        var plan=json.Deserialize<Record>(File.ReadAllText(HostPending));
        var staging=Stage(plan.transaction);
        var receipt=File.Exists(Receipt)?json.Deserialize<Dictionary<string,string>>(File.ReadAllText(Receipt)):new Dictionary<string,string>();
        foreach(var c in plan.files) {
            if(!SharedPath(c.path)) throw new IOException("Некорректный путь в журнале.");
            var dest=GameFile(c.path);
            var actual=File.Exists(dest)?Hash(dest):null;
            if(actual!=c.after) {
                if(actual!=c.before) throw new IOException("Файл изменился после проверки: "+c.path);
                if(c.after==null) File.Delete(dest);
                else {
                    var src=Under(staging,c.path);
                    CheckLinks(src,root);
                    if(!ValidArchive(src,c.after)) throw new IOException("Повреждён файл операции: "+c.path);
                    AtomicCopy(src,dest);
                }
            }
            receipt[c.path]=c.after;
        }
        var temp=Path.Combine(staging,"receipt.tmp");
        File.WriteAllText(temp,json.Serialize(receipt)); AtomicCopy(temp,Receipt);
        if(ChangesShaders(plan.files.Where(c=>c.before!=c.after))) RefreshShaders();
        File.Delete(HostPending);
        Directory.Delete(staging,true);
    }
    void ImportHost(string path) {
        log("Проверяю содержимое ZIP и пересечения с местными модами…");
        var baseline=Baseline();
        var receipt=File.Exists(Receipt)?new Dictionary<string,string>(json.Deserialize<Dictionary<string,string>>(File.ReadAllText(Receipt)),StringComparer.OrdinalIgnoreCase):new Dictionary<string,string>(StringComparer.OrdinalIgnoreCase);
        var downloads=new List<Asset>();
        var record=new Record{transaction=Guid.NewGuid().ToString("N"),files=new List<Change>()};
        var staged=Stage(record.transaction);
        Directory.CreateDirectory(staged);
        try {
            using(var zip=ZipFile.OpenRead(path)) {
                if(zip.Entries.Count>50000) throw new IOException("Слишком много файлов.");
                var entries=zip.Entries.ToDictionary(e=>e.FullName,StringComparer.OrdinalIgnoreCase);
                ZipArchiveEntry header;
                if(!entries.TryGetValue("manifest.json",out header) || header.Length>8000000) throw new IOException("Отсутствует манифест мастерской.");
                HostManifest manifest;
                using(var r=new StreamReader(header.Open())) manifest=json.Deserialize<HostManifest>(r.ReadToEnd());
                if(manifest==null || (manifest.format!="raylink-b73-v1" && manifest.format!="raylink-b73-v2") || manifest.files==null) throw new IOException("Неподходящий формат ZIP.");
                var assets=new Dictionary<string,Asset>(StringComparer.OrdinalIgnoreCase);
                if(manifest.format=="raylink-b73-v2") {
                    if(manifest.catalog!=CatalogId || manifest.mods==null || manifest.mods.Distinct().Count()!=manifest.mods.Length ||
                       manifest.mods.Any(id=>!pack.archives.Any(a=>a.name==id)))
                        throw new IOException("Каталог ZIP отличается. Откройте ту же версию мастерской, что и хост.");
                    foreach(var f in pack.files.Where(f=>manifest.mods.Contains(f.mod))) assets.Add(f.path,f);
                }
                var seen=new HashSet<string>(StringComparer.OrdinalIgnoreCase);
                long total=0;
                foreach(var c in manifest.files) {
                    if(c==null || !SharedPath(c.path) || (manifest.format=="raylink-b73-v2" && PersonalLanguage(c.path)) || !seen.Add(c.path)) throw new IOException("Некорректный путь или повтор в манифесте.");
                    string vanilla; baseline.TryGetValue(c.path,out vanilla);
                    Asset asset;
                    string original=assets.TryGetValue(c.path,out asset)?asset.sha:vanilla;
                    if(c.before!=original || c.after==original || (c.after!=null && !Regex.IsMatch(c.after,"^[a-f0-9]{64}$"))) throw new IOException("Манифест расходится с эталоном: "+c.path);
                    var current=PriorToImport(c.path,c.after,vanilla,original,receipt);
                    if(c.after!=null) {
                        var key="gamedata/"+c.path; ZipArchiveEntry entry;
                        if(!entries.TryGetValue(key,out entry) || entry.Length>1024L*1024*1024 || (total+=entry.Length)>16L*1024*1024*1024)
                            throw new IOException("Отсутствует файл или превышен лимит размера: "+c.path);
                        entries.Remove(key);
                        var file=Under(staged,c.path);
                        Directory.CreateDirectory(Path.GetDirectoryName(file));
                        using(var src=entry.Open()) using(var dst=File.Create(file)) {
                            byte[] buf=new byte[81920]; long bytes=0; int n;
                            while((n=src.Read(buf,0,buf.Length))>0) {
                                if((bytes+=n)>entry.Length) throw new IOException("Неверная длина: "+c.path);
                                dst.Write(buf,0,n);
                            }
                            if(bytes!=entry.Length) throw new IOException("Неполный файл: "+c.path);
                        }
                        if(Hash(file)!=c.after) throw new IOException("Контрольная сумма не совпала: "+c.path);
                    }
                    record.files.Add(new Change{path=c.path,before=current,after=c.after});
                }
                foreach(var f in assets.Values.Where(f=>!seen.Contains(f.path))) {
                    string vanilla; baseline.TryGetValue(f.path,out vanilla);
                    var current=PriorToImport(f.path,f.sha,vanilla,f.sha,receipt);
                    if(current==f.sha) continue;
                    downloads.Add(f);
                    record.files.Add(new Change{path=f.path,before=current,after=f.sha});
                }
                if(entries.Count!=1) throw new IOException("Лишние файлы в ZIP.");
            }
            if(downloads.Count>0) PrepareCatalogFiles(downloads,staged);
            if(record.files.All(c=>c.before==c.after)) { log("У вас уже все версии хоста."); return; }
            SaveRecord(HostPending,record);
            ResumeHost();
            log("Доработки хоста применены. Проверено записей: "+record.files.Count+".");
        } finally { if(!File.Exists(HostPending) && Directory.Exists(staged)) Directory.Delete(staged,true); }
    }
    // Earlier standalone releases also installed these files without writing a workshop receipt.
    static readonly Dictionary<string,string> priorWorkshopFiles=new Dictionary<string,string>(StringComparer.OrdinalIgnoreCase) {
        {"configs/text/eng/st_workshop_quest_items.xml","3b3867345b41488951e7644826520f4d23721b73b93eeab386fc7d54d3029de8"},
        {"configs/text/rus/st_workshop_quest_items.xml","320e9e3ef84e721cdf59a10cc3a776cd8fedc4b09606ab8ac94bff4e8582b60d"},
        {"scripts/workshop_quest_items.script","f974f819ae5b8a7ff429210ca8d938128d8bc8d3add5de08a43e35696f881bd5"},
        {"scripts/workshop_auto_unload.script","9ea2b4f668ccd0ae5503b9ae74756b0926879ecf4faff239c5d442f0492a3244"},
    };
    string PriorToImport(string rel,string target,string vanilla,string reference,Dictionary<string,string> receipt) {
        var dest=GameFile(rel);
        var current=File.Exists(dest)?Hash(dest):null;
        string previous;
        if(Directory.Exists(dest) || (current!=target && current!=vanilla && current!=reference &&
           !(receipt.TryGetValue(rel,out previous) && current==previous) &&
           !(priorWorkshopFiles.TryGetValue(rel,out previous) && current==previous)))
            throw new IOException("Конфликт с местной правкой: "+rel);
        return current;
    }
    void PrepareCatalogFiles(List<Asset> files,string staged) {
        foreach(var group in files.GroupBy(f=>f.mod)) {
            var archive=pack.archives.Single(a=>a.name==group.Key);
            var unpacked=Path.Combine(Path.GetTempPath(),"anomaly-pack-"+Guid.NewGuid().ToString("N"));
            try {
                log("Восстанавливаю нужные файлы из каталога · "+archive.DisplayName);
                Unpack(Fetch(archive),unpacked);
                foreach(var asset in group) {
                    var src=PreparedSource(unpacked,asset);
                    var dest=Under(staged,asset.path);
                    Directory.CreateDirectory(Path.GetDirectoryName(dest));
                    File.Copy(src,dest);
                }
            } finally { CleanUnpack(unpacked); }
        }
    }
}
