using System;
using System.IO;
using System.Net;
using System.Linq;
using System.Drawing;
using System.Diagnostics;
using System.Windows.Forms;
using System.Web.Script.Serialization;
using System.Text.RegularExpressions;
using System.Security.Cryptography;
using System.Threading.Tasks;

class HorizonBlack : Form {
    const string VersionTag = "v0.1.0-beta.7";
    static readonly string Root = AppDomain.CurrentDomain.BaseDirectory;
    static readonly string Data = Path.Combine(Root,"Perfiles");
    static readonly string Settings = Path.Combine(Data,"preferencias.txt");
    const string GameTag="black-26.3";
    static readonly string Motor=Path.Combine(Root,"Motor");
    static readonly string Horizon=Path.Combine(Motor,"horizon-launcher.exe");
    static readonly string VersionDir=Path.Combine(Motor,"versions",GameTag);
    static readonly string Prepared=Path.Combine(VersionDir,".local","horizon-client","26.3");
    static readonly Color Ink = Color.FromArgb(13,14,18), Accent = Color.FromArgb(175,206,255);
    TextBox nameBox, server, repo;
    Label status, notice;
    string resources = "";
    bool busy;
    Button play, update;

    T Put<T>(T c,string text,int x,int y,int w,int h,float size,Color color) where T:Control {
        c.Text=text; c.SetBounds(x,y,w,h); c.Font=new Font("Segoe UI",size);
        c.ForeColor=color; Controls.Add(c); return c;
    }
    Label Caption(string s,int x,int y,int w) {
        return Put(new Label(),s,x,y,w,27,10,Color.LightGray);
    }
    TextBox Field(string s,int x,int y,int w) {
        return Put(new TextBox {BackColor=Color.FromArgb(45,45,58),BorderStyle=BorderStyle.FixedSingle},s,x,y,w,32,13,Color.White);
    }
    Button ActionButton(string s,int x,int y,int w,EventHandler click) {
        var b=Put(new Button {FlatStyle=FlatStyle.Flat,BackColor=Color.FromArgb(55,50,65),Cursor=Cursors.Hand},s,x,y,w,39,10,Color.White);
        b.FlatAppearance.BorderSize=0;
        b.Click+=delegate(object sender,EventArgs e){try{click(sender,e);}catch(Exception ex){Error(ex.Message);}};
        return b;
    }
    void Error(string msg){MessageBox.Show(this,msg,"Horizon Black",MessageBoxButtons.OK,MessageBoxIcon.Information);}
    class Manifest { public string minecraft{get;set;} public int schema{get;set;} }
    static readonly string[] Required={"horizon-resources.json","asset-index.json","attributes.json","block-behaviours.json","creative-inventory.json"};
    static string MissingLocal(string path){
        string version=Path.Combine("versions","26.3","26.3");
        return String.Join(", ",new[]{version+".jar",version+".json","assets","libraries"}.Where(f=>
            f=="assets"||f=="libraries" ? !Directory.Exists(Path.Combine(path,f)) : !File.Exists(Path.Combine(path,f))));
    }
    static string[] Candidates(){
        return new[]{Path.Combine(Motor,"minecraft"),Environment.GetEnvironmentVariable("HORIZON_MINECRAFT_DIR"),
            Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData),".minecraft"),
            Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData),"horizon-launcher","minecraft")}
            .Where(p=>!String.IsNullOrWhiteSpace(p)&&Directory.Exists(p)).Distinct(StringComparer.OrdinalIgnoreCase).ToArray();
    }
    static string FindLocal(){
        return Candidates().FirstOrDefault(p=>MissingLocal(p)=="");
    }
    void Inspect(){
        if(installing||busy)return;
        RefreshFiles();
        if(resources!=""){
            phase.Text="Puedes jugar con los recursos locales sin iniciar sesión.";return;
        }
        if(FindLocal()!=null){
            phase.Text="Minecraft 26.3 detectado. Pulsa Preparar para importar la instalación.";return;
        }
        var partial=Candidates().FirstOrDefault(p=>Directory.Exists(Path.Combine(p,"versions","26.3")));
        phase.Text=partial==null?"Pulsa Preparar para descargar con Microsoft o importa una copia local.":"Instalación incompleta. Falta "+MissingLocal(partial);
    }
    static bool Valid(string folder) {
        try {
            if(String.IsNullOrWhiteSpace(folder)||Required.Any(f=>!File.Exists(Path.Combine(folder,f))||new FileInfo(Path.Combine(folder,f)).Length==0))return false;
            var m=new JavaScriptSerializer().Deserialize<Manifest>(File.ReadAllText(Path.Combine(folder,"horizon-resources.json")));
            return m.minecraft=="26.3" && m.schema==7 && Directory.Exists(Path.Combine(folder,"assets")) && Directory.Exists(Path.Combine(folder,"data"));
        } catch { return false; }
    }
    static string Detect(string saved) {
        foreach(string d in new[]{saved,Prepared, Path.Combine(Root,"Recursos"),Path.Combine(Root,"resources"), Path.GetFullPath(Path.Combine(Root,"..","PruebaLocal","Recursos"))})
            if(Valid(d))return d;
        var home=Environment.GetEnvironmentVariable("HORIZON_LAUNCHER_HOME")??Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData),"horizon-launcher");
        var dir=Path.Combine(home,"versions");
        if(Directory.Exists(dir)) {
            foreach(var v in Directory.GetDirectories(dir).OrderByDescending(Directory.GetLastWriteTimeUtc)){
                var d=Path.Combine(v,".local","horizon-client","26.3");
                if(Valid(d))return d;
            }
        }
        return "";
    }
    void RefreshFiles(){
        resources=Detect(resources);
        status.Text=resources.StartsWith(Path.Combine(Root,"Descargas")+Path.DirectorySeparatorChar,StringComparison.OrdinalIgnoreCase)?"Descarga limpia activa · Java 26.3":resources==""?"Faltan los recursos de Minecraft Java 26.3":"Recursos 26.3 disponibles";
        status.ForeColor=resources==""?Accent:Color.LightGreen;
        play.Enabled=resources!="" && !busy && !installing;
    }
    void SaveSettings(){
        Directory.CreateDirectory(Data);
        File.WriteAllLines(Settings,new[]{nameBox.Text.Trim(),server.Text.Trim(),resources,repo.Text.Trim()});
    }
    HorizonBlack(){
        Text="Horizon Black"; ClientSize=new Size(640,633); BackColor=Ink;
        StartPosition=FormStartPosition.CenterScreen; FormBorderStyle=FormBorderStyle.FixedSingle; MaximizeBox=false;
        var prefs=File.Exists(Settings)?File.ReadAllLines(Settings):new string[0];
        resources=prefs.ElementAtOrDefault(2)??"";
        Put(new Panel {BackColor=Accent},"",0,0,640,5,10,Accent);
        Put(new Label(),"HORIZON   /   BLACK",28,23,430,42,19,Accent);
        Caption(VersionTag,490,34,130);
        Caption("Jugador",30,83,210); Caption("Servidor privado · vacío para abrir el menú",266,83,350);
        nameBox=Field(prefs.ElementAtOrDefault(0)??"JugadorDos",30,111,212);
        server=Field(prefs.ElementAtOrDefault(1)??"",266,111,344);
        var menu=new ContextMenuStrip();
        var current=new ToolStripMenuItem("Minecraft Java 26.3 · Horizon Black"){Checked=true};
        menu.Items.Add(current);
        ActionButton("Minecraft Java 26.3     ▾",30,161,212,delegate(object sender,EventArgs e){
            menu.Show((Control)sender,0,39);
        });
        status=Caption("",266,169,346);
        phase=Caption("Importa tu copia local o descarga con tu cuenta de Microsoft.",30,268,580);phase.Height=36;
        bar=Put(new ProgressBar{Style=ProgressBarStyle.Marquee,Visible=false},"",30,304,580,6,10,Accent);
        ActionButton("Recursos",30,216,102,delegate{
            if(installing||busy)return;
            using(var dlg=new FolderBrowserDialog{Description="Carpeta que contiene horizon-resources.json"}){
                if(dlg.ShowDialog()!=DialogResult.OK)return;
                if(!Valid(dlg.SelectedPath)){Error("Elige la carpeta preparada por Horizon para Java 26.3 (esquema 7).");return;}
                resources=dlg.SelectedPath;SaveSettings();Inspect();
            }
        });
        importButton=ActionButton("Importar",139,216,104,DownloadGame);
        download=ActionButton("Preparar",250,216,106,DownloadGame);
        clean=ActionButton("Descarga limpia",363,216,151,DownloadGame);
        clean.ForeColor=Accent;
        if(PendingHome()!=null)clean.Text="Reanudar";
        ActionButton("Detectar",521,216,89,delegate{Inspect();});
        Caption("GitHub · repositorio público opcional (usuario/repositorio)",30,338,580);
        repo=Field(prefs.ElementAtOrDefault(3)??"",30,370,330);
        update=ActionButton("Buscar actualización",373,365,237,Check);
        notice=Put(new Label(),"Para probar en esta PC, inicia Servidor.cmd y usa 127.0.0.1:25565.",30,431,580,56,10,Color.LightGray);
        play=ActionButton("JUGAR",30,504,580,RunGame);
        play.Height=56;play.BackColor=Accent;play.ForeColor=Ink;play.Font=new Font("Segoe UI",13,FontStyle.Bold);
        Caption("Prueba del motor · solo metadatos públicos",30,588,337);
        ActionButton("Probar sin cuenta",375,579,235,async delegate{
            if(installing||busy)return;
            installing=true;bar.Visible=true;Enabled=false;
            try{
                phase.Text="Descargando y verificando el catálogo de Mojang…";
                int count=await BlackDownloads.TestPublicDownload(Path.Combine(Data,"Pruebas"));
                phase.Text="Descarga y reparación correctas. "+count+" archivos identificados. El juego no se instaló.";
            }catch(Exception ex){phase.Text="Prueba fallida. "+ex.Message;}
            finally{Enabled=true;installing=false;bar.Visible=false;}
        });
        FormClosing+=delegate(object sender,FormClosingEventArgs e){if(installing){e.Cancel=true;Error("Espera a que termine la preparación.");}};
        AcceptButton=play;
        if(repo.Text.Length>0)Shown+=delegate{Check(null,EventArgs.Empty);};
        Inspect();
    }
    class PlayerAccount { public string name{get;set;} public bool selected{get;set;} }
    class AccountInfo { public PlayerAccount[] accounts{get;set;}public bool owner{get;set;} public bool sign_in_configured{get;set;}}
    static readonly string Pending=Path.Combine(Data,"pendiente.txt");
    static string PendingHome(){
        if(!File.Exists(Pending))return null;
        var key=File.ReadAllText(Pending).Trim();
        if(!Regex.IsMatch(key,@"^[0-9]{8}-[0-9]{6}-[a-f0-9]{6}$"))return null;
        string path=Path.Combine(Root,"Descargas",key);
        return File.Exists(Path.Combine(path,"versions",GameTag,".installed"))?path:null;
    }
    System.Threading.CancellationTokenSource transfer;
    bool installing;
    Button download,importButton,clean;
    Label phase;
    ProgressBar bar;

    // Only the official child process talks to Microsoft and manages account storage.
    static string CleanHome(){
        string home=Path.Combine(Root,"Descargas",DateTime.Now.ToString("yyyyMMdd-HHmmss")+"-"+Guid.NewGuid().ToString("N").Substring(0,6));
        if(Directory.Exists(home))throw new IOException("La carpeta de prueba ya existe.");
        string version=Path.Combine(home,"versions",GameTag);
        Directory.CreateDirectory(version);
        // No player settings, account files, jars, caches or previously prepared resources.
        foreach(var name in new[]{".installed","LICENSE","research-lock.json","horizon-prepare.exe"})
            File.Copy(Path.Combine(VersionDir,name),Path.Combine(version,name));
        foreach(var part in new[]{"crates","mods","exporters","LICENSES"}){
            foreach(var src in Directory.EnumerateFiles(Path.Combine(VersionDir,part),"*",SearchOption.AllDirectories)){
                string dest=Path.Combine(version,src.Substring(VersionDir.Length+1));
                Directory.CreateDirectory(Path.GetDirectoryName(dest));
                File.Copy(src,dest);
            }
        }
        return home;
    }
    async Task<string> Official(string arguments,string isolated=null,bool verify=false){
        string home=isolated??Motor;
        string exe=verify?Path.Combine(home,"versions",GameTag,"horizon-prepare.exe"):Horizon;
        var info=new ProcessStartInfo(exe,arguments){
            UseShellExecute=false,CreateNoWindow=true,RedirectStandardOutput=true,
            RedirectStandardError=true,WorkingDirectory=home
        };
        info.EnvironmentVariables["HORIZON_LAUNCHER_HOME"]=home;
        info.EnvironmentVariables["HORIZON_HOME"]=Path.Combine(isolated??Data,"Horizon");
        info.EnvironmentVariables["HORIZON_LAUNCHER_NO_SELF_UPDATE"]="1";
        using(var child=new Process{StartInfo=info}){
            child.Start();
            var output=child.StandardOutput.ReadToEndAsync();
            string line, last="";
            while((line=await child.StandardError.ReadLineAsync())!=null){
                if(arguments=="account sign-in"){
                    var match=Regex.Match(line,@"enter the code ([A-Za-z0-9-]{4,20})");
                    if(match.Success){
                        string code=match.Groups[1].Value;
                        phase.Text="Microsoft · introduce "+code+" en microsoft.com/link. No compartas el código.";
                        try{Process.Start("https://www.microsoft.com/link");}catch{ /* The link is also visible in the window. */ }
                    }
                } else if(line.Length>0){
                    last=line;
                    if(arguments.StartsWith("prepare")){
                        if(line.IndexOf("Java",StringComparison.OrdinalIgnoreCase)>=0)phase.Text="Preparando Java para la importación…";
                        else if(line.IndexOf("download",StringComparison.OrdinalIgnoreCase)>=0)phase.Text="Descargando archivos desde Mojang…";
                        else phase.Text="Preparando los recursos del juego. Esto puede tardar varios minutos.";
                    }
                }
            }
            await Task.Run(()=>child.WaitForExit());
            string result=await output;
            if(child.ExitCode!=0)throw new Exception(arguments=="account sign-in"?
                "No se completó el acceso a Microsoft. Verifica la cuenta y vuelve a intentarlo.":
                "Horizon no pudo completar la operación. "+last.Substring(0,Math.Min(350,last.Length)));
            return result;
        }
    }
    async void DownloadGame(object sender,EventArgs args){
        if(transfer!=null && sender==clean){clean.Enabled=false;transfer.Cancel();return;}
        if(installing||busy)return;
        if(!File.Exists(Horizon)||!File.Exists(Path.Combine(VersionDir,"horizon-prepare.exe"))){
            Error("Falta el motor de descarga. Extrae el ZIP completo antes de iniciar.");return;
        }
        try{
            bool fresh=sender==clean;
            string pending=fresh?PendingHome():null;
            if(pending!=null){
                var resume=MessageBox.Show(this,"Hay una descarga pendiente. Pulsa Sí para continuar, No para iniciar otra o Cancelar para salir.","Horizon Black",MessageBoxButtons.YesNoCancel);
                if(resume==DialogResult.Cancel)return;
                if(resume==DialogResult.No)pending=null;
            }
            string local=null, isolated=null;
            if(fresh && pending==null && MessageBox.Show(this,"Se descargará Minecraft Java 26.3 desde Mojang en una carpeta nueva. Se conservará tu instalación actual. Necesitas una cuenta con Minecraft Java. ¿Continuar?","Descarga limpia",MessageBoxButtons.YesNo)!=DialogResult.Yes)return;
            if(sender==download && !File.Exists(Path.Combine(Motor,"black.pending"))){
                Inspect();
                if(resources!=""){
                    var answer=MessageBox.Show(this,"Los recursos ya están disponibles. Puedes jugar sin iniciar sesión. ¿Quieres volver a prepararlos?","Horizon Black",MessageBoxButtons.YesNo);
                    if(answer!=DialogResult.Yes)return;
                }
                local=FindLocal();
                if(local!=null){
                    var choice=MessageBox.Show(this,"Encontré una instalación local en "+local+". Pulsa Sí para importarla, No para descargar con Microsoft o Cancelar para salir.","Minecraft Java 26.3",MessageBoxButtons.YesNoCancel);
                    if(choice==DialogResult.Cancel)return;
                    if(choice==DialogResult.No)local=null;
                }
            }
            if(sender==importButton){
                using(var dialog=new FolderBrowserDialog{Description="Elige la carpeta .minecraft con la versión Java 26.3 instalada",ShowNewFolderButton=false}){
                    string mc=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData),".minecraft");
                    if(Directory.Exists(mc))dialog.SelectedPath=mc;
                    if(dialog.ShowDialog()!=DialogResult.OK)return;
                    local=dialog.SelectedPath;
                    string missing=MissingLocal(local);
                    if(missing!=""){Error("Falta "+missing+". Elige la carpeta completa de Minecraft Java 26.3.");return;}
                }
            }
            installing=true;clean.Enabled=download.Enabled=importButton.Enabled=false;play.Enabled=false;bar.Visible=true;
            SaveSettings();
            if(fresh){
                phase.Text="Preparando una carpeta vacía para la descarga…";
                isolated=pending??await Task.Run(()=>CleanHome());
                File.WriteAllText(Pending,Path.GetFileName(isolated));
            }
            if(local!=null){
                phase.Text="Importando Minecraft Java 26.3. Puede requerir Internet para completar archivos.";
                await Official("prepare --version "+GameTag+" --minecraft \""+local.TrimEnd(Path.DirectorySeparatorChar)+"\"");
            }else{
                phase.Text="Comprobando la cuenta con Horizon…";
                var account=new JavaScriptSerializer().Deserialize<AccountInfo>(await Official("account list --json",isolated));
                if(!account.owner){
                    if(!account.sign_in_configured)throw new Exception("El motor instalado no admite el inicio de sesión.");
                    if((!fresh || pending!=null) && MessageBox.Show(this,"Se abrirá Microsoft para vincular tu cuenta con Minecraft Java a Horizon. Usa solo el código de esta ventana. ¿Continuar?","Minecraft Java 26.3",MessageBoxButtons.YesNo)!=DialogResult.Yes){phase.Text="Descarga cancelada.";return;}
                    phase.Text="Solicitando el código a Microsoft…";
                    await Official("account sign-in",isolated);
                    account=new JavaScriptSerializer().Deserialize<AccountInfo>(await Official("account list --json",isolated));
                    if(!account.owner)throw new Exception("Selecciona una cuenta con Minecraft Java Edition.");
                }
                var selected=account.accounts.FirstOrDefault(a=>a.selected)??account.accounts.FirstOrDefault();
                if(selected==null || !Regex.IsMatch(selected.name??"","^[A-Za-z0-9_]{1,16}$"))throw new Exception("Selecciona tu cuenta de Minecraft en Horizon.");
                await Official("account refresh "+selected.name,isolated);
                account=new JavaScriptSerializer().Deserialize<AccountInfo>(await Official("account list --json",isolated));
                if(!account.owner)throw new Exception("No se pudo confirmar la propiedad de Minecraft Java.");
                if(!fresh)File.WriteAllText(Path.Combine(Motor,"black.pending"),GameTag);
                bar.Style=ProgressBarStyle.Continuous;bar.Value=0;
                clean.Text="Pausar";clean.Enabled=true;
                ServicePointManager.DefaultConnectionLimit=8;
                using(var http=new System.Net.Http.HttpClient(new System.Net.Http.HttpClientHandler{AllowAutoRedirect=false}))
                using(var cancel=new System.Threading.CancellationTokenSource()){
                    transfer=cancel;
                    try{
                        http.DefaultRequestHeaders.UserAgent.ParseAdd("Horizon-Black/0.1");
                        var engine=new BlackDownloads(isolated??Motor,http,cancel.Token,(percent,text)=>{
                            BeginInvoke((Action)(()=>{if(transfer==cancel){bar.Value=percent;phase.Text=text;}}));
                        });
                        await Task.Run(()=>engine.Install(account.owner));
                    }finally{transfer=null;clean.Enabled=false;bar.Style=ProgressBarStyle.Marquee;}
                }
                phase.Text="Archivos verificados. Preparando recursos para Horizon Black…";
                string source=Path.Combine(isolated??Motor,"minecraft");
                await Official("prepare --version "+GameTag+" --minecraft \""+source+"\"",isolated);
            }
            string target=Prepared;
            if(fresh){
                phase.Text="Verificando la instalación descargada…";
                string version=Path.Combine(isolated,"versions",GameTag);
                target=Path.Combine(version,".local","horizon-client","26.3");
                await Official("--check --root \""+version+"\" --output \""+target+"\"",isolated,true);
            }
            if(!Valid(target))throw new Exception("La preparación terminó sin recursos compatibles. Vuelve a intentarlo.");
            resources=target;
            SaveSettings();
            if(!fresh && local==null)File.Delete(Path.Combine(Motor,"black.pending"));
            if(fresh && File.Exists(Pending))File.Delete(Pending);
            phase.Text=fresh?"Descarga limpia verificada y seleccionada. Ya puedes jugar.":"Minecraft Java 26.3 está listo para jugar.";
        }catch(OperationCanceledException){phase.Text=PendingHome()!=null?"Descarga pausada. Pulsa Reanudar para continuar.":"Descarga pausada. Pulsa Preparar para continuar.";}
        catch(Exception ex){phase.Text="Se detuvo la preparación. Puedes volver a intentarlo.";Error(ex.Message);}
        finally{installing=false;clean.Text=PendingHome()!=null?"Reanudar":"Descarga limpia";bar.Visible=false;clean.Enabled=download.Enabled=importButton.Enabled=true;RefreshFiles();}
    }
    static Process StartGame(string folder,string player,string address,bool test){
        if(!Regex.IsMatch(player,@"\A[A-Za-z0-9_]{1,16}\z"))throw new Exception("Usa de 1 a 16 letras sin acentos, números o guiones bajos.");
        if(address!=""){
            var match=Regex.Match(address,@"\A[A-Za-z0-9][A-Za-z0-9.-]{0,252}(?::([0-9]{1,5}))?\z");
            if(!match.Success || (match.Groups[1].Success && (int.Parse(match.Groups[1].Value)<1 || int.Parse(match.Groups[1].Value)>65535)))throw new Exception("Escribe un dominio o IPv4 y un puerto válido.");
        }
        if(!Valid(folder))throw new Exception("Faltan recursos compatibles.");
        string dir=Path.Combine(Data,"juego-"+player);
        Directory.CreateDirectory(dir);
        var info=new ProcessStartInfo(Path.Combine(Root,"horizon-client.exe"),"--resources \""+folder+"\" --game-dir \""+dir+"\" --name "+player+(address==""?"":" --server "+address)+(test?" --offscreen "+(address==""?"--frames":"--world-frames")+" 3 --smoke-report smoke.json":"")){
            WorkingDirectory=dir,UseShellExecute=false,CreateNoWindow=true
        };
        foreach(string varName in new[]{"HORIZON_HOME","HORIZON_LAUNCHER_HOME","XDG_DATA_HOME","XDG_CONFIG_HOME","HORIZON_LAUNCHER_DESKTOP","HORIZON_LAUNCHER_TRASH","HORIZON_LAUNCHER_CLIPBOARD"})
            info.EnvironmentVariables[varName]=Path.Combine(dir,varName);
        info.EnvironmentVariables["HORIZON_LAUNCHER_NO_SELF_UPDATE"]="1";
        if(test)info.EnvironmentVariables["HORIZON_NO_AUDIO"]="1";
        return Process.Start(info);
    }
    async void RunGame(object sender,EventArgs e){
        try{
            SaveSettings();
            using(var game=StartGame(resources,nameBox.Text.Trim(),server.Text.Trim(),false)){
                busy=true;clean.Enabled=download.Enabled=importButton.Enabled=false;play.Enabled=false;play.Text="JUGANDO";
                await Task.Run(()=>game.WaitForExit());
                if(game.ExitCode!=0)Error("El juego se cerró con el código "+game.ExitCode+". Revisa los registros de Perfiles.");
            }
        }catch(Exception ex){Error(ex.Message);}
        finally{busy=false;clean.Enabled=download.Enabled=importButton.Enabled=true;play.Text="JUGAR";RefreshFiles();}
    }
    class Asset {public string name{get;set;} public string browser_download_url{get;set;} public string digest{get;set;}}
    class Release {public string tag_name{get;set;} public Asset[] assets{get;set;}}
    async void Check(object sender,EventArgs e){
        string project=repo.Text.Trim(), temp=null;
        if(!Regex.IsMatch(project,@"\A[a-zA-Z0-9-]+/[a-zA-Z0-9_][a-zA-Z0-9_.-]*\z")){
            Error("Indica el repositorio de confianza en formato usuario/repositorio.");return;
        }
        try{
            SaveSettings(); update.Enabled=false;notice.Text="Consultando GitHub…";
            using(var client=new WebClient()){
                client.Headers["User-Agent"]="Horizon-Black";
                client.Encoding=System.Text.Encoding.UTF8;
                var json=await client.DownloadStringTaskAsync(new Uri("https://api.github.com/repos/"+project+"/releases"));
                var releases=new JavaScriptSerializer().Deserialize<Release[]>(json);
                foreach(var r in releases){
                    var asset=(r.assets??new Asset[0]).FirstOrDefault(a=>Regex.IsMatch(a.name??"", @"\AHorizon-Black-[a-zA-Z0-9.-]+-win-x64\.zip\z",RegexOptions.IgnoreCase));
                    if(asset==null)continue;
                    if(r.tag_name==VersionTag){notice.Text="Tienes la última versión publicada.";return;}
                    if(!asset.browser_download_url.StartsWith("https://github.com/"+project+"/releases/download/",StringComparison.OrdinalIgnoreCase)||!Regex.IsMatch(asset.digest??"",@"^sha256:[a-fA-F0-9]{64}$"))throw new Exception("La descarga no tiene una dirección o suma SHA-256 válida.");
                    notice.Text="Versión publicada en "+project+" · "+r.tag_name;
                    if(sender==null){notice.Text+=". Pulsa Buscar actualización para descargarla.";return;}
                    if(MessageBox.Show(this,"¿Descargar "+asset.name+" desde "+project+"? Solo acepta si confías en el autor. El ZIP no se ejecutará automáticamente.","GitHub Releases",MessageBoxButtons.YesNo)!=DialogResult.Yes)return;
                    string path=Path.Combine(Root,asset.name);
                    temp=path+"."+Guid.NewGuid()+".part";
                    client.DownloadProgressChanged+=delegate(object o,DownloadProgressChangedEventArgs progress){notice.Text="Descargando "+progress.ProgressPercentage+" %";};
                    await client.DownloadFileTaskAsync(new Uri(asset.browser_download_url),temp);
                    using(var hash=SHA256.Create())
                    using(var input=File.OpenRead(temp)){
                        if(!String.Equals("sha256:"+BitConverter.ToString(hash.ComputeHash(input)).Replace("-",""),asset.digest,StringComparison.OrdinalIgnoreCase))throw new Exception("La descarga no coincide con la suma publicada.");
                    }
                    File.Move(temp,path);notice.Text="ZIP verificado. Extráelo en otra carpeta para probar la versión.";return;
                }
                notice.Text="No hay versiones de Horizon Black para Windows disponibles.";
            }
        }catch(Exception ex){notice.Text="No se pudo actualizar. "+ex.Message;}
        finally{update.Enabled=true;if(temp!=null && File.Exists(temp))File.Delete(temp);}
    }
    static int CheckPortable(){
        return File.Exists(Horizon) && File.Exists(Path.Combine(VersionDir,"horizon-prepare.exe")) &&
        File.Exists(Path.Combine(VersionDir,".installed")) && File.Exists(Path.Combine(VersionDir,"exporters","manifest.json")) ?
        0 : 2;
    }
    [STAThread] static int Main(string[] args){
        try{
            BlackDownloads.UseWindowsTls();
            Application.EnableVisualStyles();
            Application.SetCompatibleTextRenderingDefault(false);
            using(var window=new HorizonBlack()){
                if(args.Length==1 && args[0]=="--check-portable"){return CheckPortable();}
                if(args.Length==1 && (args[0]=="--smoke" || args[0]=="--test-local")){
                    window.Show();Application.DoEvents();
                    using(var bmp=new Bitmap(window.Width,window.Height)){window.DrawToBitmap(bmp,new Rectangle(0,0,bmp.Width,bmp.Height));bmp.Save(Path.Combine(Root,"test.png"));}
                    using(var p=StartGame(window.resources,"JugadorDos",args[0]=="--test-local"?"127.0.0.1:25567":"",true)){p.WaitForExit();return p.ExitCode;}
                }
                Application.Run(window);
            }
            return 0;
        }catch(Exception e){if(args.Length==0)MessageBox.Show(e.Message);else File.WriteAllText(Path.Combine(Root,"test-error.txt"),e.ToString());return 1;}
    }
}
