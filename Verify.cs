using System;
using System.IO;
using System.Linq;
using System.Collections.Generic;
using System.Net;
class Probe {
 static int Main(string[] args) {
    ServicePointManager.SecurityProtocol|=SecurityProtocolType.Tls12;
    string root=args[0], cache=args[1];
    var names=new[]{"sort","skills","taskboard"};
    var index=new Engine(root,cache,Console.WriteLine);
    var code=FriendCode.Encode(index.CatalogId,index.Catalog,names.Reverse());
    var decoded=FriendCode.Decode("  "+code.ToLowerInvariant()+"\n",index.CatalogId,index.Catalog);
    if(!decoded.SequenceEqual(names))throw new Exception("roundtrip");
    foreach(var bad in new[]{"",code.Replace(index.CatalogId,"BAD"),code+".SORT",code+".OTHER"}) {
        try{FriendCode.Decode(bad,index.CatalogId,index.Catalog);throw new Exception("invalid code accepted");}catch(IOException){}
    }

    var receiver=new Engine(root,cache,Console.WriteLine,false,decoded);
    int completed=0;receiver.DownloadSelected((n,total)=>{completed=n;if(total!=3)throw new Exception("progress");});
    if(completed!=3 || Directory.GetFiles(cache).Length!=3 || Directory.Exists(Path.Combine(root,"gamedata")))throw new Exception("download isolation");
    receiver.Run("install");
    var installed=index.InstalledMods();
    if(!installed.SequenceEqual(names)||FriendCode.Encode(index.CatalogId,index.Catalog,installed)!=code)throw new Exception("installed code");
    receiver.Run("check"); receiver.Run("restore");
    if(index.InstalledMods().Length!=0) throw new Exception("restore");
    Console.WriteLine("Verified code, cold download, installed versions, restoration.");
    return 0;
 }
}

