using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Threading;

internal sealed class SelectionStore {
    readonly string path;
    public SelectionStore(string directory) { path=Path.Combine(directory,"selection.txt"); }

    // Merge individual clicks under the lock so a second open copy cannot undo them.
    public string[] Update(Func<string[]> defaults, Func<HashSet<string>,bool> edit) {
        using(var mutex=new Mutex(false,@"Local\RayLinkModSetup.Selection.v1")) {
            try { if(!mutex.WaitOne(TimeSpan.FromSeconds(3))) throw new IOException("Настройки заняты другим окном."); }
            catch(AbandonedMutexException) { }
            try {
                bool exists=File.Exists(path);
                var ids=new HashSet<string>(exists?File.ReadAllLines(path):defaults(),StringComparer.Ordinal);
                if(edit(ids) || !exists) {
                    Directory.CreateDirectory(Path.GetDirectoryName(path));
                    var tmp=path+"."+Guid.NewGuid().ToString("N")+".tmp";
                    try {
                        File.WriteAllLines(tmp,ids.OrderBy(id=>id,StringComparer.Ordinal));
                        if(exists) File.Replace(tmp,path,null); else File.Move(tmp,path);
                    } finally { if(File.Exists(tmp)) File.Delete(tmp); }
                }
                return ids.ToArray();
            } finally {mutex.ReleaseMutex();}
        }
    }
}
