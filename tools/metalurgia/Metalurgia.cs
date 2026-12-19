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

class Metalurgia : Form {
    const string VersionTag = "v0.1.0-beta.1";
    static readonly string Root = AppDomain.CurrentDomain.BaseDirectory;
    static readonly string Data = Path.Combine(Root,"Perfiles");
    static readonly string Settings = Path.Combine(Data,"preferencias.txt");
    static readonly string Horizon = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"Programs","Horizon Launcher","horizon-launcher.exe");
    static readonly Color Ink = Color.FromArgb(24,24,32), Rose = Color.FromArgb(255,172,196);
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
    void Error(string msg){MessageBox.Show(this,msg,"Metalurgia",MessageBoxButtons.OK,MessageBoxIcon.Information);}
    class Manifest { public string minecraft{get;set;} public int schema{get;set;} }
    static bool Valid(string folder) {
        try {
            if(String.IsNullOrWhiteSpace(folder))return false;
            var m=new JavaScriptSerializer().Deserialize<Manifest>(File.ReadAllText(Path.Combine(folder,"horizon-resources.json")));
            return m.minecraft=="26.3" && m.schema==7 && Directory.Exists(Path.Combine(folder,"assets")) && Directory.Exists(Path.Combine(folder,"data"));
        } catch { return false; }
    }
    static string Detect(string saved) {
        foreach(string d in new[]{saved, Path.Combine(Root,"Recursos"),Path.Combine(Root,"resources"), Path.GetFullPath(Path.Combine(Root,"..","PruebaLocal","Recursos"))})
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
        status.Text=resources==""?"Faltan los recursos de Minecraft Java 26.3":"Recursos 26.3 disponibles";
        status.ForeColor=resources==""?Rose:Color.LightGreen;
        play.Enabled=resources!="" && !busy;
    }
    void SaveSettings(){
        Directory.CreateDirectory(Data);
        File.WriteAllLines(Settings,new[]{nameBox.Text.Trim(),server.Text.Trim(),resources,repo.Text.Trim()});
    }
    Metalurgia(){
        Text="Horizon Metalurgia"; ClientSize=new Size(640,509); BackColor=Ink;
        StartPosition=FormStartPosition.CenterScreen; FormBorderStyle=FormBorderStyle.FixedSingle; MaximizeBox=false;
        var prefs=File.Exists(Settings)?File.ReadAllLines(Settings):new string[0];
        resources=prefs.ElementAtOrDefault(2)??"";
        Put(new Panel {BackColor=Rose},"",0,0,640,5,10,Rose);
        Put(new Label(),"HORIZON   /   METALURGIA",28,23,430,42,19,Rose);
        Caption(VersionTag,490,34,130);
        Caption("Jugador",30,83,210); Caption("Servidor privado · vacío para abrir el menú",266,83,350);
        nameBox=Field(prefs.ElementAtOrDefault(0)??"JugadorDos",30,111,212);
        server=Field(prefs.ElementAtOrDefault(1)??"",266,111,344);
        status=Caption("",30,166,580);
        ActionButton("Elegir carpeta",30,196,170,delegate{
            using(var dlg=new FolderBrowserDialog{Description="Carpeta que contiene horizon-resources.json"}){
                if(dlg.ShowDialog()!=DialogResult.OK)return;
                if(!Valid(dlg.SelectedPath)){Error("Elige la carpeta preparada por Horizon para Java 26.3 (esquema 7).");return;}
                resources=dlg.SelectedPath;SaveSettings();RefreshFiles();
            }
        });
        ActionButton("Preparar con Horizon",211,196,219,delegate{
            if(!File.Exists(Horizon)){
                Error("Instala Horizon desde su página oficial, inicia sesión y prepara la versión 26.3. Luego vuelve aquí y pulsa Detectar.");
                Process.Start("https://playhorizon.dev/");return;
            }
            var answer=MessageBox.Show(this,"¿Ya iniciaste sesión y tienes instalada una versión de Horizon compatible? Pulsa Sí para descargar desde Mojang con Horizon o No para abrir su lanzador.","Recursos oficiales",MessageBoxButtons.YesNoCancel);
            if(answer==DialogResult.Cancel)return;
            var proc=Process.Start(Horizon,answer==DialogResult.Yes?"prepare --download":"");
            if(proc!=null){proc.Exited+=delegate{if(!IsDisposed && IsHandleCreated)BeginInvoke((Action)RefreshFiles);};proc.EnableRaisingEvents=true;}
        });
        ActionButton("Detectar",441,196,169,delegate{RefreshFiles();});
        Caption("GitHub · repositorio público opcional (usuario/repositorio)",30,262,580);
        repo=Field(prefs.ElementAtOrDefault(3)??"",30,292,330);
        update=ActionButton("Buscar actualización",373,287,237,Check);
        notice=Put(new Label(),"Para probar en esta PC, inicia Servidor.cmd y usa 127.0.0.1:25565.",30,348,580,56,10,Color.LightGray);
        play=ActionButton("JUGAR",30,420,580,RunGame);
        play.Height=56;play.BackColor=Rose;play.ForeColor=Ink;play.Font=new Font("Segoe UI",13,FontStyle.Bold);
        AcceptButton=play;
        if(repo.Text.Length>0)Shown+=delegate{Check(null,EventArgs.Empty);};
        RefreshFiles();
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
                busy=true;play.Enabled=false;play.Text="JUGANDO";
                await Task.Run(()=>game.WaitForExit());
                if(game.ExitCode!=0)Error("El juego se cerró con el código "+game.ExitCode+". Revisa los registros de Perfiles.");
            }
        }catch(Exception ex){Error(ex.Message);}
        finally{busy=false;play.Text="JUGAR";RefreshFiles();}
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
                client.Headers["User-Agent"]="Horizon-Metalurgia";
                client.Encoding=System.Text.Encoding.UTF8;
                var json=await client.DownloadStringTaskAsync(new Uri("https://api.github.com/repos/"+project+"/releases"));
                var releases=new JavaScriptSerializer().Deserialize<Release[]>(json);
                foreach(var r in releases){
                    var asset=(r.assets??new Asset[0]).FirstOrDefault(a=>Regex.IsMatch(a.name??"", @"\AHorizon-Metalurgia-[a-zA-Z0-9.-]+-win-x64\.zip\z",RegexOptions.IgnoreCase));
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
                notice.Text="No hay versiones de Metalurgia para Windows disponibles.";
            }
        }catch(Exception ex){notice.Text="No se pudo actualizar. "+ex.Message;}
        finally{update.Enabled=true;if(temp!=null && File.Exists(temp))File.Delete(temp);}
    }
    [STAThread] static int Main(string[] args){
        try{
            Application.EnableVisualStyles();
            Application.SetCompatibleTextRenderingDefault(false);
            using(var window=new Metalurgia()){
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

