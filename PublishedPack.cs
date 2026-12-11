using System;
using System.IO;
using System.Collections.Generic;
using System.Diagnostics;
using System.Linq;
using System.Net;
using System.Security.Cryptography;
using System.Text;
using System.Text.RegularExpressions;
using System.Web.Script.Serialization;

public sealed class PublishedPack {
    const string RawRepo = "https://raw.githubusercontent.com/punxi99/anomaly-mod-workshop/";
    const int MaxPackageBytes = 32 * 1024 * 1024;
    public string indexSha256 { get; set; }
    public int indexBytes { get; set; }
    public string tag { get; set; }
    public string sha256 { get; set; }
    public int bytes { get; set; }
    public string catalog { get; set; }

    static void Download(string url, Stream target, int limit) {
        var request = (HttpWebRequest)WebRequest.Create(url);
        request.UserAgent = "RayLink-Mod-Workshop";
        request.Timeout = 20000;
        request.ReadWriteTimeout = 30000;
        using(var response = (HttpWebResponse)request.GetResponse())
        using(var stream = response.GetResponseStream()) {
            if(response.ContentLength > limit) throw new IOException("Файл на GitHub превышает ожидаемый размер.");
            var buffer = new byte[32768];
            int total = 0, count;
            while((count = stream.Read(buffer,0,buffer.Length)) > 0) {
                total += count;
                if(total > limit) throw new IOException("Загрузка превысила ожидаемый размер.");
                target.Write(buffer,0,count);
            }
        }
    }

    public static PublishedPack Latest(string catalogId) {
        using(var data = new MemoryStream()) {
            Download(RawRepo+"main/packages/b73/channel.json",data,8192);
            var pack = new JavaScriptSerializer().Deserialize<PublishedPack>(Encoding.UTF8.GetString(data.ToArray()));
            if(pack == null || !Regex.IsMatch(pack.tag ?? "",@"\Av[0-9]{1,5}\.[0-9]{1,5}\.[0-9]{1,5}\z") ||
               !Regex.IsMatch(pack.sha256 ?? "",@"\A[0-9a-f]{64}\z") || pack.bytes < 1 || pack.bytes > MaxPackageBytes)
                throw new IOException("Некорректное описание набора на GitHub.");
            if(pack.catalog != catalogId) throw new IOException("Для опубликованного набора обновите мастерскую со страницы Releases на GitHub.");
            return pack;
        }
    }

    internal static bool IsDigest(string value) {
        return Regex.IsMatch(value ?? "",@"\A[0-9a-f]{64}\z");
    }
    void Verified(string name, Stream target, int length, string digest) {
        Download(RawRepo+tag+"/packages/b73/"+name,target,length);
        target.Position=0;
        using(var hash=SHA256.Create()) {
            if(target.Length!=length || BitConverter.ToString(hash.ComputeHash(target)).Replace("-","").ToLowerInvariant()!=digest)
                throw new IOException("Содержимое с GitHub не совпало с SHA-256: "+name);
        }
    }
    public void Install(Engine engine,Action<string> report) {
        if(!IsDigest(indexSha256) || indexBytes<1 || indexBytes>2*1024*1024)
            throw new IOException("На GitHub отсутствует совместимый индекс сборки.");
        report("Сверяю индекс сборки "+tag+"…");
        PublishedIndex index;
        using(var meta=new MemoryStream()) {
            Verified("index.json",meta,indexBytes,indexSha256);
            index=new JavaScriptSerializer().Deserialize<PublishedIndex>(Encoding.UTF8.GetString(meta.ToArray()));
        }
        engine.SyncPublished(index,delegate(PublishedFile file,string path) {
            report("Скачиваю правку хоста · "+file.path);
            using(var output=new FileStream(path,FileMode.CreateNew,FileAccess.ReadWrite,FileShare.None))
                Verified("files/"+file.sha,output,file.size,file.sha);
        });
    }
}
public class PublishedFile {
    public string path,sha;
    public int size;
}
public class PublishedIndex {
    public int format;
    public string catalog;
    public Dictionary<string,string> groups;
    public PublishedFile[] overrides;
}
public partial class Engine {
    static string GroupDigest(IEnumerable<KeyValuePair<string,string>> files) {
        var text=new StringBuilder();
        foreach(var f in files.OrderBy(f=>f.Key,StringComparer.Ordinal))
            text.Append(f.Key).Append('\0').Append(f.Value ?? "-").Append('\n');
        using(var hash=SHA256.Create())
            return BitConverter.ToString(hash.ComputeHash(Encoding.UTF8.GetBytes(text.ToString()))).Replace("-","").ToLowerInvariant();
    }
    internal void SyncPublished(PublishedIndex index, Action<PublishedFile,string> fetch) {
        Locked(delegate {
            if(Process.GetProcessesByName("AnomalyCoopDX11AVX").Length>0) throw new IOException("Сначала выйдите из игры.");
            if(File.Exists(pending)) Recover();
            ResumeHost();
            if(index==null || index.format!=1 || index.catalog!=CatalogId || index.groups==null || index.overrides==null ||
               !index.groups.ContainsKey("host") || index.groups.Keys.Any(id=>id!="host" && !pack.archives.Any(a=>a.name==id)))
                throw new IOException("Неподходящий индекс набора хоста.");
            var assets=pack.files.Where(f=>index.groups.ContainsKey(f.mod)).ToDictionary(f=>f.path,StringComparer.OrdinalIgnoreCase);
            var custom=new Dictionary<string,PublishedFile>(StringComparer.OrdinalIgnoreCase);
            foreach(var f in index.overrides) {
                if(f==null || !SharedPath(f.path) || PersonalLanguage(f.path) || custom.ContainsKey(f.path) ||
                   (f.sha==null ? f.size!=0 : !PublishedPack.IsDigest(f.sha) || f.size<0 || f.size>32*1024*1024))
                    throw new IOException("Некорректная запись в индексе доработок.");
                custom.Add(f.path,f);
            }
            var paths=assets.Keys.Union(custom.Keys,StringComparer.OrdinalIgnoreCase).ToLookup(
                path=>assets.ContainsKey(path)?assets[path].mod:"host");
            var record=new Record{transaction=Guid.NewGuid().ToString("N"),files=new List<Change>()};
            int checkedFiles=0;
            foreach(var group in index.groups) {
                var wanted=paths[group.Key].ToDictionary(path=>path,path=>custom.ContainsKey(path)?custom[path].sha:assets[path].sha);
                if(GroupDigest(wanted)!=group.Value) throw new IOException("Состав группы расходится с индексом GitHub: "+group.Key);
                log("Проверяю SHA-256 · "+(group.Key=="host"?"Доработки хоста":pack.archives.Single(a=>a.name==group.Key).DisplayName));
                var local=new Dictionary<string,string>();
                foreach(var path in wanted.Keys) {
                    var dest=GameFile(path);
                    if(Directory.Exists(dest)) throw new IOException("Вместо файла обнаружена папка: "+path);
                    local.Add(path,File.Exists(dest)?Hash(dest):null);
                }
                checkedFiles+=wanted.Count;
                if(GroupDigest(local)==group.Value) continue;
                record.files.AddRange(wanted.Where(f=>f.Value!=local[f.Key]).Select(f=>
                    new Change{path=f.Key,before=local[f.Key],after=f.Value}));
            }
            if(record.files.Count==0) {
                log("Всё как у хоста. Проверено файлов: "+checkedFiles+". Скачано файлов сборки: 0."); return;
            }
            log("Проверено файлов: "+checkedFiles+". Требуют обновления: "+record.files.Count+".");
            string staged=Stage(record.transaction);
            Directory.CreateDirectory(staged);
            try {
                var catalogFiles=record.files.Where(c=>!custom.ContainsKey(c.path)).Select(c=>assets[c.path]).ToList();
                PrepareCatalogFiles(catalogFiles,staged);
                foreach(var c in record.files.Where(c=>c.after!=null && custom.ContainsKey(c.path))) {
                    var dest=Under(staged,c.path);
                    Directory.CreateDirectory(Path.GetDirectoryName(dest));
                    fetch(custom[c.path],dest);
                    if(!ValidArchive(dest,c.after)) throw new IOException("Повреждена загрузка: "+c.path);
                }
                var backup=Under(state,"before-sync-"+record.transaction);
                foreach(var c in record.files.Where(c=>c.before!=null)) {
                    var saved=Under(backup,c.path);
                    AtomicCopy(GameFile(c.path),saved);
                    if(!ValidArchive(saved,c.before)) throw new IOException("Файл изменился во время проверки: "+c.path);
                }
                if(Directory.Exists(backup)) log("Предыдущие версии сохранены в "+backup);
                SaveRecord(HostPending,record);
                ResumeHost();
                log("Готово. Обновлено файлов: "+record.files.Count+" из "+checkedFiles+".");
            } finally { if(!File.Exists(HostPending) && Directory.Exists(staged)) Directory.Delete(staged,true); }
        });
    }
}
