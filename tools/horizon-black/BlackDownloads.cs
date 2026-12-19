using System;
using System.IO;
using System.Linq;
using System.Net;
using System.Net.Http;
using System.Security.Cryptography;
using System.Collections.Generic;
using System.Threading;
using System.Threading.Tasks;
using System.Diagnostics;
using System.Web.Script.Serialization;
using System.Text.RegularExpressions;

// Public metadata is pinned to the release understood by the packaged preparer.
// SHA-1 here is the file integrity field supplied by Mojang.
internal sealed class BlackDownloads {
    internal static void UseWindowsTls(){ ServicePointManager.SecurityProtocol=SecurityProtocolType.Tls12; }
    const string ManifestHash="11f1aefe473eefba0af62e3286c33b692807b2eb";
    const string ManifestUrl="https://piston-meta.mojang.com/v1/packages/"+ManifestHash+"/26.3.json";
    class Entry {
        public string url{get;set;} public string path{get;set;} public string sha1{get;set;}
        public long size{get;set;} public string id{get;set;} public string hash{get;set;}
    }
    class OS { public string name{get;set;} }
    class Rule { public string action{get;set;} public OS os{get;set;} }
    class Library {public Rule[] rules{get;set;} public Dictionary<string,Entry> downloads{get;set;}}
    class Logging {public Entry file{get;set;}}
    class Version {
        public string id{get;set;} public Dictionary<string,Entry> downloads{get;set;}
        public Entry assetIndex{get;set;} public Library[] libraries{get;set;}
        public Dictionary<string,Logging> logging{get;set;}
    }
    class Assets { public Dictionary<string,Entry> objects{get;set;} }
    readonly string home;
    readonly HttpClient client;
    readonly CancellationToken stop;
    readonly Action<int,string> report;
    readonly Stopwatch clock=new Stopwatch();
    readonly object gate=new object();
    long total,received,done,lastTick,lastBytes;
    double rate;
    int count,completed;
    internal BlackDownloads(string home,HttpClient client,CancellationToken stop,Action<int,string> report){
        this.home=Path.GetFullPath(home);this.client=client;this.stop=stop;this.report=report;
    }
    static T Json<T>(string path){
        return new JavaScriptSerializer{MaxJsonLength=8000000}.Deserialize<T>(File.ReadAllText(path));
    }
    static void Validate(Entry e){
        var uri=new Uri(e.url);
        string[] hosts={"piston-meta.mojang.com","piston-data.mojang.com","libraries.minecraft.net","resources.download.minecraft.net"};
        if(uri.Scheme!="https"||!uri.IsDefaultPort||!hosts.Contains(uri.Host)||uri.UserInfo!=""||
           !Regex.IsMatch(e.sha1??"","^[a-f0-9]{40}$")||e.size<0||e.size>536870912)
            throw new InvalidDataException("Metadatos de descarga no válidos.");
    }
    string PathFor(string relative){
        if(String.IsNullOrEmpty(relative)||relative.Contains(":")||Path.IsPathRooted(relative)||
           relative.Split('/','\\').Any(x=>x==""||x=="."||x==".."))
            throw new InvalidDataException("Ruta no válida en el manifiesto.");
        string p=Path.GetFullPath(Path.Combine(home,relative));
        if(!p.StartsWith(home+Path.DirectorySeparatorChar,StringComparison.OrdinalIgnoreCase))
            throw new InvalidDataException("Ruta fuera de la instalación.");
        return p;
    }
    static bool Good(string file,Entry e){
        if(!File.Exists(file)||(e.size>0&&new FileInfo(file).Length!=e.size))return false;
        using(var sha=SHA1.Create())
        using(var input=File.OpenRead(file))
            return String.Equals(BitConverter.ToString(sha.ComputeHash(input)).Replace("-",""),e.sha1,StringComparison.OrdinalIgnoreCase);
    }
    void Tick(long bytes,bool finished){
        lock(gate){
            received+=bytes;
            if(finished)completed++;
            long now=clock.ElapsedMilliseconds;
            if(total==0 || (now-lastTick<300 && completed!=count))return;
            if(now-lastTick>=300){
                rate=(received-lastBytes)*1000.0/(now-lastTick)/1048576;
                lastBytes=received;lastTick=now;
            }
            int pct=(int)(100*done/total);
            report(pct,String.Format("{0}%  ·  {1}/{2} archivos verificados  ·  {3:F1} MiB/s",pct,completed,count,rate));
        }
    }
    async Task Fetch(string path,Entry e){
        Validate(e);
        stop.ThrowIfCancellationRequested();
        if(Good(path,e))return;
        Directory.CreateDirectory(Path.GetDirectoryName(path));
        string tmp=path+".part";
        for(int attempt=0;attempt<3;attempt++){
            stop.ThrowIfCancellationRequested();
            try {
                using(var timeout=CancellationTokenSource.CreateLinkedTokenSource(stop)){
                    timeout.CancelAfter(TimeSpan.FromMinutes(4));
                    using(var response=await client.GetAsync(e.url,HttpCompletionOption.ResponseHeadersRead,timeout.Token).ConfigureAwait(false)){
                        response.EnsureSuccessStatusCode();
                        using(var input=await response.Content.ReadAsStreamAsync().ConfigureAwait(false))
                        using(var output=new FileStream(tmp,FileMode.Create,FileAccess.Write,FileShare.None,65536,true)){
                            var buffer=new byte[65536];int n;
                            while((n=await input.ReadAsync(buffer,0,buffer.Length,timeout.Token).ConfigureAwait(false))>0){
                                if(output.Length+n>(e.size==0?2000000:e.size))throw new IOException("Tamaño incorrecto.");
                                await output.WriteAsync(buffer,0,n,timeout.Token).ConfigureAwait(false);
                                Tick(n,false);
                            }
                        }
                    }
                }
                if(!Good(tmp,e))throw new IOException("No coincide la verificación del archivo.");
                stop.ThrowIfCancellationRequested();
                if(File.Exists(path))File.Replace(tmp,path,null);else File.Move(tmp,path);
                return;
            }catch(Exception ex){
                stop.ThrowIfCancellationRequested();
                if(attempt==2)throw new IOException(Path.GetFileName(path)+" · "+ex.Message,ex);

            }finally{if(File.Exists(tmp))File.Delete(tmp);}
            await Task.Delay(500*(attempt+1),stop).ConfigureAwait(false);
        }
    }
    async Task<Dictionary<string,Entry>> Catalog(){

        report(0,"Verificando el manifiesto de Minecraft Java 26.3…");
        var manifest=PathFor("minecraft/versions/26.3/26.3.json");
        await Fetch(manifest,new Entry{url=ManifestUrl,sha1=ManifestHash});
        var v=Json<Version>(manifest);
        if(v.id!="26.3")throw new InvalidDataException("Versión incompatible.");
        var index=PathFor("minecraft/assets/indexes/"+v.assetIndex.id+".json");
        await Fetch(index,v.assetIndex);
        return Plan(v,index);
    }
    Dictionary<string,Entry> Plan(Version v,string index){
        var files=new Dictionary<string,Entry>(StringComparer.OrdinalIgnoreCase);
        files.Add(PathFor("minecraft/versions/26.3/26.3.jar"),v.downloads["client"]);
        files.Add(PathFor("server-jars/26.3.jar"),v.downloads["server"]);
        foreach(var lib in v.libraries){
            if(lib.rules!=null){
                var rule=lib.rules.LastOrDefault(r=>r.os==null||r.os.name==null||r.os.name=="windows");
                if(rule==null||rule.action!="allow")continue;
            }
            var a=lib.downloads["artifact"];
            files[PathFor("minecraft/libraries/"+a.path)]=a;
        }
        var logging=v.logging["client"].file;
        files.Add(PathFor("minecraft/assets/log_configs/"+logging.id),logging);
        foreach(var obj in Json<Assets>(index).objects.Values){
            string key=obj.hash.Substring(0,2)+"/"+obj.hash;
            files[PathFor("minecraft/assets/objects/"+key)]=new Entry{
                url="https://resources.download.minecraft.net/"+key,sha1=obj.hash,size=obj.size};
        }
        foreach(var e in files.Values)Validate(e);
        return files;
    }
    internal static async Task<int> TestPublicDownload(string root){
        var folder=Path.Combine(root,Guid.NewGuid().ToString("N"));
        using(var http=new HttpClient(new HttpClientHandler{AllowAutoRedirect=false})){
            var probe=new BlackDownloads(folder,http,CancellationToken.None,(pct,msg)=>{});
            var plan=await probe.Catalog().ConfigureAwait(false);
            // Damage only the disposable test copy and exercise the normal repair path.
            File.WriteAllText(probe.PathFor("minecraft/versions/26.3/26.3.json"),"test");
            var repaired=await probe.Catalog().ConfigureAwait(false);
            if(plan.Count!=repaired.Count || plan.Count==0)throw new IOException("Catálogo incompleto.");
            return plan.Count;
        }
    }
    internal async Task Install(bool owner){
        if(!owner)throw new UnauthorizedAccessException("Verifica la propiedad de Minecraft Java con Microsoft.");
        var files=await Catalog().ConfigureAwait(false);
        count=files.Count;total=files.Values.Sum(e=>e.size);clock.Start();
        var jobs=files.ToArray();int cursor=-1;
        int failed=0;
        var workers=Enumerable.Range(0,6).Select(async worker=>{
            int i;
            while(Interlocked.CompareExchange(ref failed,0,0)==0 && (i=Interlocked.Increment(ref cursor))<jobs.Length){
                var job=jobs[i];
                try{await Fetch(job.Key,job.Value).ConfigureAwait(false);}catch{Interlocked.Exchange(ref failed,1);throw;}
                lock(gate){done+=job.Value.size;}
                Tick(0,true);
            }
        }).ToArray();
        await Task.WhenAll(workers).ConfigureAwait(false);
        stop.ThrowIfCancellationRequested();
    }
}
