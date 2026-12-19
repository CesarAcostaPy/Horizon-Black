using System;
using System.IO;
using System.Diagnostics;
using System.Reflection;
using System.Security.Cryptography;
using System.Linq;
using System.Windows.Forms;
using System.Web.Script.Serialization;

class BlackServer {
    static readonly string Root=AppDomain.CurrentDomain.BaseDirectory;
    static Stream Embedded(string name){return Assembly.GetExecutingAssembly().GetManifestResourceStream(name);}
    static void Seed(string name,string contents){
        if(File.Exists(name))return;
        using(var f=new FileStream(name,FileMode.CreateNew,FileAccess.Write))
        using(var writer=new StreamWriter(f)){
            if(contents==null)using(var r=new StreamReader(Embedded(name)))contents=r.ReadToEnd();
            writer.Write(contents);
        }
    }
    static string Hash(string path){
        using(var sha=SHA256.Create())
        using(var file=File.OpenRead(path))
            return BitConverter.ToString(sha.ComputeHash(file)).Replace("-","");
    }
    static string Engine(){
        string expected;
        using(var input=new StreamReader(Embedded("engine.sha256")))expected=input.ReadToEnd().Trim();
        var dir=Directory.CreateDirectory(Path.Combine(Root,"MotorServidor")).FullName;
        var target=Path.Combine(dir,"engine-"+expected.Substring(0,12)+".exe");
        if(File.Exists(target)&&Hash(target)==expected)return target;
        string tmp=target+"."+Guid.NewGuid().ToString("N")+".tmp";
        try{
            using(var src=Embedded("engine"))
            using(var dst=new FileStream(tmp,FileMode.CreateNew,FileAccess.Write))src.CopyTo(dst);
            if(Hash(tmp)!=expected)throw new IOException("Motor dañado. Descarga de nuevo el ZIP.");
            if(File.Exists(target))File.Replace(tmp,target,null);else File.Move(tmp,target);
            return target;
        }finally{if(File.Exists(tmp))File.Delete(tmp);}
    }
    class Manifest { public string minecraft{get;set;} public int schema{get;set;} }
    static string Find(string root){
        if(String.IsNullOrWhiteSpace(root))return null;
        foreach(var rel in new[]{"","data","data/Recursos","Recursos","Motor/versions/black-26.3/.local/horizon-client/26.3"}){
            var folder=Path.GetFullPath(Path.Combine(root,rel));
            string file=Path.Combine(folder,"horizon-resources.json");
            if(!File.Exists(file))continue;
            var m=new JavaScriptSerializer().Deserialize<Manifest>(File.ReadAllText(file));
            if(m.minecraft=="26.3"&&m.schema==7&&Directory.Exists(Path.Combine(folder,"assets"))&&
               Directory.Exists(Path.Combine(folder,"data"))&&File.Exists(Path.Combine(folder,"facts.json")))return folder;
        }
        return null;
    }
    static string Resources(){
        var saved=File.Exists("recursos.txt")?File.ReadAllText("recursos.txt").Trim().Trim('"'):"";
        var found=Find(saved)??Find(Root)??Find(Path.Combine(Root,".."));
        if(found!=null)return found;
        Console.WriteLine("Selecciona la carpeta de Horizon Black ya preparada o escribe su ruta en recursos.txt.");
        if(!Console.IsInputRedirected){
            using(var dialog=new FolderBrowserDialog{Description="Elige la carpeta de Horizon Black con recursos preparados de Java 26.3",ShowNewFolderButton=false}){
                if(dialog.ShowDialog()==DialogResult.OK){
                    found=Find(dialog.SelectedPath);
                    if(found!=null){File.WriteAllText("recursos.txt",found);return found;}
                }
            }
        }
        throw new IOException("Faltan recursos preparados de Minecraft Java 26.3. Consulta SERVIDOR.md.");
    }
    static int Fail(string text){
        Console.Error.WriteLine(text);
        if(!Console.IsInputRedirected){Console.WriteLine("Pulsa Intro para cerrar.");Console.ReadLine();}
        return 1;
    }
    [STAThread] static int Main(){
        try{
            Directory.SetCurrentDirectory(Root);
            Console.WriteLine("HORIZON BLACK  /  Servidor dedicado  /  Beta 11");
            Seed("server.properties",null);Seed("multiplayer.toml",null);
            Seed("eula.txt","# https://aka.ms/MinecraftEULA"+Environment.NewLine+"eula=false"+Environment.NewLine);
            if(!File.ReadLines("eula.txt").Any(line=>line.Trim()=="eula=true"))
                return Fail("Lee https://aka.ms/MinecraftEULA y, si aceptas, cambia eula=false a eula=true en eula.txt.");
            var res=Resources();
            Console.WriteLine("Recursos: "+res);
            var info=new ProcessStartInfo(Engine(),"--resources \""+res+"\" --game-dir \""+Root.TrimEnd(Path.DirectorySeparatorChar)+"\" --dedicated --nogui --voice-chat true"){
                UseShellExecute=false,WorkingDirectory=Root
            };
            foreach(var key in new[]{"HORIZON_HOME","HORIZON_LAUNCHER_HOME","XDG_CONFIG_HOME","XDG_DATA_HOME"})
                info.EnvironmentVariables[key]=Path.Combine(Root,"MotorServidor",key);
            info.EnvironmentVariables["HORIZON_NO_AUDIO"]="1";
            info.EnvironmentVariables["HORIZON_LAUNCHER_NO_SELF_UPDATE"]="1";
            foreach(var line in File.ReadLines("server.properties"))
                if(line.StartsWith("server-ip=")||line.StartsWith("server-port=")||line.StartsWith("online-mode="))Console.WriteLine(line);
            Console.WriteLine("Escribe stop para guardar y cerrar.");
            using(var child=Process.Start(info)){
                child.WaitForExit();
                return child.ExitCode==0?0:Fail("Error del servidor. Consulta logs/latest.log.");
            }
        }catch(Exception e){return Fail(e.Message);}
    }
}
