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
    const string VersionTag = "v0.1.0-beta.12";
    static readonly string Root = AppDomain.CurrentDomain.BaseDirectory;
    static readonly string Data = Path.Combine(Root,"Perfiles");
    static readonly string Settings = Path.Combine(Data,"preferencias.txt");
    const string GameTag="black-26.3";
    static readonly string Motor=Path.Combine(Root,"Motor");
    static readonly string Client=Path.Combine(Motor,"horizon-client.exe");
    static readonly string Horizon=Path.Combine(Motor,"horizon-launcher.exe");
    static readonly string VersionDir=Path.Combine(Motor,"versions",GameTag);
    static readonly string Prepared=Path.Combine(VersionDir,".local","horizon-client","26.3");
    static readonly Color Ink = Color.FromArgb(22,24,29), Accent = Color.FromArgb(186,254,118);
    TextBox nameBox, repo;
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
        return Put(new TextBox {BackColor=Color.FromArgb(38,41,49),BorderStyle=BorderStyle.FixedSingle},s,x,y,w,32,13,Color.White);
    }
    Button ActionButton(string s,int x,int y,int w,EventHandler click) {
        var b=Put(new Button {FlatStyle=FlatStyle.Flat,BackColor=Color.FromArgb(48,52,60),Cursor=Cursors.Hand},s,x,y,w,39,10,Color.White);
        b.FlatAppearance.BorderSize=0;
        b.Click+=delegate(object sender,EventArgs e){try{click(sender,e);}catch(Exception ex){Error(ex.Message);}};
        return b;
    }
    void Error(string msg){MessageBox.Show(this,msg,"Horizon Black",MessageBoxButtons.OK,MessageBoxIcon.Information);}
    class Manifest { public string minecraft{get;set;} public int schema{get;set;} }
    static readonly string[] Required={"horizon-resources.json","asset-index.json","attributes.json","block-behaviours.json","creative-inventory.json"};
    static readonly string Local=Path.Combine(Root,"data");
    static bool HasLocal(){
        return File.Exists(Path.Combine(Local,"versions","26.3","26.3.jar"))
            && Directory.Exists(Path.Combine(Local,"assets")) && Directory.Exists(Path.Combine(Local,"libraries"));
    }
    static bool Valid(string folder) {
        try {
            if(String.IsNullOrWhiteSpace(folder)||Required.Any(f=>!File.Exists(Path.Combine(folder,f))||new FileInfo(Path.Combine(folder,f)).Length==0))return false;
            var m=new JavaScriptSerializer().Deserialize<Manifest>(File.ReadAllText(Path.Combine(folder,"horizon-resources.json")));
            return m.minecraft=="26.3" && m.schema==7 && Directory.Exists(Path.Combine(folder,"assets")) && Directory.Exists(Path.Combine(folder,"data"));
        } catch { return false; }
    }
    static string MissingFile(string folder){
        using(var input=typeof(HorizonBlack).Assembly.GetManifestResourceStream("Required26.gz"))
        using(var gzip=new System.IO.Compression.GZipStream(input,System.IO.Compression.CompressionMode.Decompress))
        using(var reader=new StreamReader(gzip)){
            var groups=reader.ReadToEnd().Split('\n').GroupBy(f=>Path.GetDirectoryName(f));
            foreach(var group in groups){
                var dir=new DirectoryInfo(Path.Combine(folder,group.Key));
                if(!dir.Exists)return group.Key;
                var present=new System.Collections.Generic.HashSet<string>(
                    dir.EnumerateFiles().Where(f=>f.Length>0||f.Name==".mcassetsroot").Select(f=>f.Name),
                    StringComparer.OrdinalIgnoreCase);
                foreach(var path in group)if(!present.Contains(Path.GetFileName(path)))return path;
            }
        }
        return null;
    }
    static string VerifyFiles(out string selected){
        selected="";
        if(CheckPortable()!=0 || !File.Exists(Path.Combine(VersionDir,"research-lock.json")))
            return "Faltan componentes en Motor. Extrae el ZIP completo.";
        if(File.Exists(Path.Combine(Motor,"black.pending")))return "Descarga pendiente. Pulsa Reanudar.";
        string problem=HasLocal()?"Pulsa Preparar para convertir los archivos locales.":"Añade los archivos a data o descarga con Microsoft.";
        foreach(var folder in new[]{Local,Path.Combine(Local,"Recursos"),Prepared}){
            if(!File.Exists(Path.Combine(folder,"horizon-resources.json")))continue;
            try{
                var missing=MissingFile(folder);
                if(missing!=null){problem="Falta o está vacío el archivo "+missing;continue;}
                if(!Valid(folder)){problem="Los recursos no corresponden a Minecraft Java 26.3.";continue;}
                var info=new ProcessStartInfo(Path.Combine(VersionDir,"horizon-prepare.exe"),
                    "--check --root \""+VersionDir+"\" --output \""+folder+"\""){
                    WorkingDirectory=VersionDir,UseShellExecute=false,CreateNoWindow=true
                };
                using(var check=Process.Start(info)){
                    if(!check.WaitForExit(30000)){check.Kill();problem="La verificación tardó demasiado.";continue;}
                    if(check.ExitCode!=0){problem="Horizon detectó recursos incompletos o incompatibles. Vuelve a prepararlos.";continue;}
                }
                selected=folder;
                return "";
            }catch(Exception ex){problem="No se pudo verificar la instalación. "+ex.Message;}
        }
        return problem;
    }
    async void RefreshAfterAction(){await RefreshFiles();}
    bool checking;
    async Task<bool> RefreshFiles(){
        if(installing||busy||checking)return false;
        checking=true;
        play.Enabled=download.Enabled=false;
        status.Text="Verificando archivos…";status.ForeColor=Accent;
        phase.Text="";bar.Visible=true;
        string selected="",problem;
        try{problem=await Task.Run(()=>VerifyFiles(out selected));}
        catch(Exception ex){problem=ex.Message;selected="";}
        checking=false;
        if(IsDisposed||Disposing)return false;
        resources=selected;
        bool ready=resources!="";
        bar.Visible=false;
        status.Text=ready?"Recursos verificados":"Instalación incompleta";
        status.ForeColor=ready?Color.LightGreen:Color.Salmon;
        phase.Text=problem;
        download.Text=File.Exists(Path.Combine(Motor,"black.pending"))?"Reanudar":HasLocal()?"Preparar":"Descargar";
        download.Enabled=true;
        play.Enabled=ready;
        return ready;
    }
    void SaveSettings(){
        Directory.CreateDirectory(Data);
        File.WriteAllLines(Settings,new[]{nameBox.Text.Trim(),"" ,resources,repo.Text.Trim()});
    }
    HorizonBlack(){
        Text="Horizon Black"; ClientSize=new Size(960,600); BackColor=Ink;
        StartPosition=FormStartPosition.CenterScreen; FormBorderStyle=FormBorderStyle.FixedSingle; MaximizeBox=false;
        var prefs=File.Exists(Settings)?File.ReadAllLines(Settings):new string[0];
        resources="";
        Icon=Icon.ExtractAssociatedIcon(Application.ExecutablePath);
        DoubleBuffered=true;
        Put(new PictureBox{Image=Icon.ToBitmap(),SizeMode=PictureBoxSizeMode.Zoom},"",24,14,36,36,10,Accent);
        var brand=Caption("HORIZON BLACK",73,21,205);
        brand.Font=new Font("Segoe UI",12,FontStyle.Bold);
        brand.ForeColor=Color.White;
        Caption(VersionTag,271,24,165);
        var art=Put(new PictureBox(),"",0,64,960,378,10,Ink);
        using(var stream=typeof(HorizonBlack).Assembly.GetManifestResourceStream("Valle.png"))
        using(var img=Image.FromStream(stream))art.Image=new Bitmap(img);
        var panel=Put(new Panel{BackColor=Color.FromArgb(31,34,41),Visible=false},"",0,64,960,378,10,Accent);
        var heading=Put(new Label(),"Actualizaciones",54,48,500,48,22,Color.White);
        var hint=Caption("Repositorio público de GitHub (usuario/repositorio)",56,117,690);
        repo=Field(prefs.ElementAtOrDefault(3)??"",56,153,540);
        update=ActionButton("Buscar actualización",614,148,282,Check);
        notice=Put(new Label(),"",56,212,800,80,10,Color.LightGray);
        foreach(var c in new Control[]{heading,hint,repo,update,notice})panel.Controls.Add(c);
        panel.BringToFront();
        var home=ActionButton("Inicio",608,13,103,delegate{panel.Visible=false;AcceptButton=play;});
        var settings=ActionButton("Actualizaciones",720,13,215,delegate{panel.Visible=true;AcceptButton=update;});
        panel.VisibleChanged+=delegate{home.ForeColor=panel.Visible?Color.White:Accent;settings.ForeColor=panel.Visible?Accent:Color.White;};
        home.ForeColor=Accent;
        Caption("JUGADOR",30,467,230);
        nameBox=Field(prefs.ElementAtOrDefault(0)??"JugadorDos",30,496,234);
        nameBox.MaxLength=16;
        Caption("MINECRAFT JAVA   /   26.3",628,467,303);
        status=Caption("",628,502,315);
        phase=Caption("",30,552,730);phase.Height=42;
        bar=Put(new ProgressBar{Style=ProgressBarStyle.Marquee,Visible=false},"",0,442,960,7,10,Accent);
        download=ActionButton("Preparar",772,544,158,DownloadGame);
        download.ForeColor=Accent;
        play=ActionButton("JUGAR",302,463,292,RunGame);
        play.Height=71;play.BackColor=Color.FromArgb(83,178,55);play.ForeColor=Color.White;
        play.Font=new Font("Segoe UI",20,FontStyle.Bold);
        play.FlatAppearance.MouseOverBackColor=Color.FromArgb(98,198,64);
        play.EnabledChanged+=delegate{play.BackColor=play.Enabled?Color.FromArgb(83,178,55):Color.FromArgb(65,69,76);};
        play.Paint+=delegate(object sender,PaintEventArgs e){
            if(!play.Enabled)return;
            using(var top=new SolidBrush(Color.FromArgb(143,224,91)))
            using(var bottom=new SolidBrush(Color.FromArgb(36,102,36))){
                e.Graphics.FillRectangle(top,0,0,play.Width,4);
                e.Graphics.FillRectangle(bottom,0,play.Height-6,play.Width,6);
            }
        };
        FormClosing+=delegate(object sender,FormClosingEventArgs e){if(installing){e.Cancel=true;Error("Espera a que termine la preparación.");}};
        AcceptButton=play;
        if(repo.Text.Length>0)Shown+=delegate{Check(null,EventArgs.Empty);};
        play.Enabled=download.Enabled=false;
        Shown+=async delegate{await RefreshFiles();};
    }
    class PlayerAccount { public string name{get;set;} public bool selected{get;set;} }
    class AccountInfo { public PlayerAccount[] accounts{get;set;}public bool owner{get;set;} public bool sign_in_configured{get;set;}}
    System.Threading.CancellationTokenSource transfer;
    bool installing;
    Button download;
    Label phase;
    ProgressBar bar;

    // Only the official child process talks to Microsoft and manages account storage.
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
        if(transfer!=null && sender==download){download.Enabled=false;transfer.Cancel();return;}
        if(installing||busy||checking)return;
        if(!File.Exists(Horizon)||!File.Exists(Path.Combine(VersionDir,"horizon-prepare.exe"))){
            Error("Falta el motor de descarga. Extrae el ZIP completo antes de iniciar.");return;
        }
        try{
            installing=true;download.Enabled=false;play.Enabled=false;bar.Visible=true;
            SaveSettings();
            bool local=HasLocal()&&!File.Exists(Path.Combine(Motor,"black.pending"));
            string isolated=null;
            if(!local){
                phase.Text="Comprobando la cuenta con Horizon…";
                var account=new JavaScriptSerializer().Deserialize<AccountInfo>(await Official("account list --json",isolated));
                if(!account.owner){
                    if(!account.sign_in_configured)throw new Exception("El motor instalado no admite el inicio de sesión.");
                    if(MessageBox.Show(this,"Se abrirá Microsoft para vincular tu cuenta con Minecraft Java a Horizon. Usa solo el código de esta ventana. ¿Continuar?","Minecraft Java 26.3",MessageBoxButtons.YesNo)!=DialogResult.Yes){phase.Text="Descarga cancelada.";return;}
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
                File.WriteAllText(Path.Combine(Motor,"black.pending"),GameTag);
                bar.Style=ProgressBarStyle.Continuous;bar.Value=0;
                download.Text="Pausar";download.Enabled=true;
                ServicePointManager.DefaultConnectionLimit=8;
                using(var http=new System.Net.Http.HttpClient(new System.Net.Http.HttpClientHandler{AllowAutoRedirect=false}))
                using(var cancel=new System.Threading.CancellationTokenSource()){
                    transfer=cancel;
                    try{
                        http.DefaultRequestHeaders.UserAgent.ParseAdd("Horizon-Black/0.1");
                        var engine=new BlackDownloads(Root,http,cancel.Token,(percent,text)=>{
                            BeginInvoke((Action)(()=>{if(transfer==cancel){bar.Value=percent;phase.Text=text;}}));
                        });
                        await Task.Run(()=>engine.Install(account.owner));
                    }finally{transfer=null;download.Enabled=false;bar.Style=ProgressBarStyle.Marquee;}
                }
            }
            phase.Text="Preparando recursos para Horizon Black…";
            await Official("prepare --version "+GameTag+" --minecraft \""+Local+"\"");
            string target=Prepared;
            if(!Valid(target))throw new Exception("La preparación terminó sin recursos compatibles. Vuelve a intentarlo.");
            resources=target;
            SaveSettings();
            if(!local)File.Delete(Path.Combine(Motor,"black.pending"));
        }catch(OperationCanceledException){ }
        catch(Exception ex){Error(ex.Message);}
        finally{installing=false;bar.Visible=false;download.Enabled=true;RefreshAfterAction();}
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
        if(!File.Exists(Client))throw new FileNotFoundException("Falta el cliente en Motor. Extrae el ZIP completo de Horizon Black.");
        var info=new ProcessStartInfo(Client,"--resources \""+folder+"\" --game-dir \""+dir+"\" --name "+player+(address==""?"":" --server "+address)+(test?" --offscreen "+(address==""?"--frames":"--world-frames")+" 3 --smoke-report smoke.json":"")){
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
            if(!play.Enabled||!await RefreshFiles())return;
            SaveSettings();
            using(var game=StartGame(resources,nameBox.Text.Trim(),"",false)){
                busy=true;download.Enabled=false;play.Enabled=false;play.Text="JUGANDO";
                await Task.Run(()=>game.WaitForExit());
                if(game.ExitCode!=0)Error("El juego se cerró con el código "+game.ExitCode+". Revisa los registros de Perfiles.");
            }
        }catch(Exception ex){Error(ex.Message);}
        finally{busy=false;download.Enabled=true;play.Text="JUGAR";RefreshAfterAction();}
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
                    if(sender==null){update.ForeColor=Accent;notice.Text+=". Pulsa Buscar actualización para descargarla.";return;}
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
        return File.Exists(Client) && File.Exists(Horizon) && File.Exists(Path.Combine(VersionDir,"horizon-prepare.exe")) &&
        File.Exists(Path.Combine(VersionDir,".installed")) && File.Exists(Path.Combine(VersionDir,"exporters","manifest.json")) ?
        0 : 2;
    }
    [STAThread] static int Main(string[] args){
        try{
            BlackDownloads.UseWindowsTls();
            Application.EnableVisualStyles();
            Application.SetCompatibleTextRenderingDefault(false);
            using(var window=new HorizonBlack()){
                if(args.Length==1 && args[0]=="--verify-files"){
                    string path;
                    var error=VerifyFiles(out path);
                    File.WriteAllText(Path.Combine(Root,"verify.txt"),error==""?"OK":error);
                    return error==""?0:2;
                }
                if(args.Length==1 && args[0]=="--check-portable"){return CheckPortable();}
                if(args.Length==1 && (args[0]=="--smoke" || args[0]=="--test-local")){
                    window.Show();Application.DoEvents();
                    while(window.checking){Application.DoEvents();System.Threading.Thread.Sleep(15);}
                    if(!window.play.Enabled)return 2;
                    using(var bmp=new Bitmap(window.Width,window.Height)){window.DrawToBitmap(bmp,new Rectangle(0,0,bmp.Width,bmp.Height));bmp.Save(Path.Combine(Root,"test.png"));}
                    using(var p=StartGame(window.resources,"JugadorDos",args[0]=="--test-local"?"127.0.0.1:25567":"",true)){p.WaitForExit();return p.ExitCode;}
                }
                Application.Run(window);
            }
            return 0;
        }catch(Exception e){if(args.Length==0)MessageBox.Show(e.Message);else File.WriteAllText(Path.Combine(Root,"test-error.txt"),e.ToString());return 1;}
    }
}
