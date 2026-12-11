using System;
using System.IO;
using System.Net;
using System.Security.Cryptography;
using System.Text;
using System.Text.RegularExpressions;
using System.Web.Script.Serialization;

public sealed class PublishedPack {
    const string RawRepo = "https://raw.githubusercontent.com/punxi99/anomaly-mod-workshop/";
    const int MaxPackageBytes = 32 * 1024 * 1024;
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

    public void Install(Engine engine,Action<string> report) {
        var temp = Path.Combine(Path.GetTempPath(),"raylink-published-"+Guid.NewGuid().ToString("N")+".zip");
        try {
            report("Скачиваю сборку "+tag+" с GitHub…");
            using(var file = new FileStream(temp,FileMode.CreateNew,FileAccess.ReadWrite,FileShare.None)) {
                Download(RawRepo+tag+"/packages/b73/RayLink-b73-update.zip",file,bytes);
                file.Position=0;
                using(var hash=SHA256.Create()) {
                    if(file.Length!=bytes || BitConverter.ToString(hash.ComputeHash(file)).Replace("-","").ToLowerInvariant()!=sha256)
                        throw new IOException("Скачанный набор не прошёл проверку SHA-256.");
                }
            }
            engine.HostZip(temp,false);
        } finally { if(File.Exists(temp)) File.Delete(temp); }
    }
}
