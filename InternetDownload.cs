using System;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.IO.Compression;
using System.Reflection;

// The resource contains only the network client and its runtime. Mods come from their publishers.
internal static class InternetDownload {
    public static void Fetch(Archive archive,string destination,Action<string> log) {
        var tempRoot=Path.GetFullPath(Path.GetTempPath());
        var runtime=Path.Combine(tempRoot,"raylink-http-"+Guid.NewGuid().ToString("N"));
        Directory.CreateDirectory(runtime);
        try {
            using(var stream=Assembly.GetExecutingAssembly().GetManifestResourceStream("network.zip"))
            using(var zip=new ZipArchive(stream,ZipArchiveMode.Read)) zip.ExtractToDirectory(runtime);
            var info=new ProcessStartInfo(Path.Combine(runtime,"python.exe")) {
                WorkingDirectory=runtime, UseShellExecute=false, CreateNoWindow=true, RedirectStandardOutput=true,
                Arguments="-I -B download.py "+archive.id+" \""+destination+"\" "+archive.Size.ToString(CultureInfo.InvariantCulture)
            };
            string failure="Ошибка сетевого клиента.";
            using(var child=Process.Start(info)) {
                string line;
                while((line=child.StandardOutput.ReadLine())!=null) {
                    long bytes;
                    if(line.StartsWith("BYTES ") && Int64.TryParse(line.Substring(6),out bytes)) {
                        log(String.Format("{0} · {1:0.#} из {2:0.#} МиБ",archive.DisplayName,bytes/1048576.0,archive.Size/1048576.0));
                    } else if(line.StartsWith("HTTP ")) failure="Сервер загрузки ответил "+line+".";
                    else if(line=="MIRROR") failure="Сервер не предоставил архив этой версии.";
                    else if(line=="SIZE") failure="Размер скачанного файла отличается от размера в каталоге.";
                    else if(line=="IO") failure="Не удалось записать временный файл.";
                    else if(line=="NETWORK") failure="Не удалось получить архив после трёх попыток. Проверьте соединение и повторите загрузку.";
                }
                child.WaitForExit();
                if(child.ExitCode!=0) throw new IOException(archive.DisplayName+". "+failure);
            }
        } finally {
            if(Path.GetDirectoryName(runtime).TrimEnd('\\').Equals(tempRoot.TrimEnd('\\'),StringComparison.OrdinalIgnoreCase))
                Directory.Delete(runtime,true);
        }
    }
}
