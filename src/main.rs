use dialoguer::{
    theme::ColorfulTheme,
    Confirm,Input,Select
};
use clap::{
    Parser,
    Subcommand
};
use std::{
    error::Error,
    process::{
        Stdio
    },
    fs,
    path::PathBuf,
    io::{
        self,
        Read
    },
};
mod helpers;
use crate::helpers::*;
const COLUMNS:[(&str,usize,bool,fn(&Row)->&str);8]=[
    ("name",16,false,|r|&r.name),
    ("state",8,false,|r|&r.state),
    ("cpu",7,false,|r|&r.cpu),
    ("mem",22,false,|r|&r.mem),
    ("memp",7,false,|r|&r.memp),
    ("pids",16,false,|r|&r.pids),
    ("status",16,false,|r|&r.status),
    ("image",16,false,|r|&r.image),
];
struct Row{
    name:String,
    state:String,
    cpu:String,
    mem:String,
    memp:String,
    pids:String,
    status:String,
    image:String
}
#[derive(Parser)]
#[command(name="zsep",version,about="Zac's Sandbox Enviroment Program")]
struct Cli{
    #[command(subcommand)]
    command:Cmd
}
#[derive(Subcommand)]
enum Cmd{
    Make{
        name:String
    },
    Start{name:String},
    Remove{
        name:String,
        #[arg(short,long)]
        yes:bool
    },
    Export{
        name:String,
        #[arg(short,long)]
        output:Option<PathBuf>
    },
    Import{
        file:PathBuf,
        name:String
    },
    List{
        #[arg(short,long,value_delimiter=',')]
        output:Option<Vec<String>>
    }
}

fn main()->Result<(),Box<dyn Error>>{
    match Cli::parse().command{
        Cmd::Make{name}=>make(name),
        Cmd::Start{name}=>start(&name),
        Cmd::Remove{name,yes}=>remove(&name,yes),
        Cmd::Export{name,output}=>export(&name,output),
        Cmd::Import{file,name}=>import(file,&name),
        Cmd::List{output}=>list(output)
    }
}

fn make(name:String)->Result<(),Box<dyn Error>>{
    let theme=ColorfulTheme::default();
    let alias=name.trim().to_string();
    if !valid_name(&alias){
        return Err("Use letters, numbers, _, ., -, and start with a letter or number.".into());
    }
    let saved=config_path(&alias)?.exists();
    if exists(&format!("zsep-{alias}"))||saved{
        return Err("That name is already taken.".into());
    }
    let mode=Confirm::with_theme(&theme).with_prompt("Enable mounting?").default(false).interact()?;
    let mount:Option<String>=if mode{
        let m=Input::with_theme(&theme).with_prompt("Mount path").default(std::env::current_dir()?.display().to_string()).validate_with(|s:&String|if expand_tilde(s).is_dir(){Ok(())}else{Err("Not a folder".to_string())}).interact_text()?;
        Some(format!("{}:/work:O",fs::canonicalize(expand_tilde(&m))?.display()))
    }else{
        None
    };
    let memlimit=Input::with_theme(&theme).with_prompt("Memory limit").default("1GB".to_string()).validate_with(|s:&String|parse_size(s).map(|_|())).interact_text()?;
    let membytes=parse_size(&memlimit)?;
    let swapmemlimit=Input::with_theme(&theme).with_prompt("Swap memory limit").default(memlimit.clone()).validate_with(|s:&String|match parse_size(s){Ok(n) if n>=membytes=>Ok(()),Ok(_)=>Err("Must be atleast the memory limit".to_string()),Err(e)=>Err(e)}).interact_text()?;
    let swapmembytes=parse_size(&swapmemlimit)?;
    let pidslimit=Input::with_theme(&theme).with_prompt("Process limits").default("-1".to_string()).interact_text()?;
    let corelimit=std::thread::available_parallelism()?.get();
    let cores=Input::with_theme(&theme).with_prompt("CPU cores").default(corelimit.to_string()).validate_with(|s:&String|match s.trim().parse::<usize>(){Ok(n) if (1..=corelimit).contains(&n)=>Ok(()),_=>Err(format!("Enter a whole number from 1 to {corelimit}"))}).interact_text()?;
    let network=Confirm::with_theme(&theme).with_prompt("Allow network access?").default(true).interact()?;
    let distros=["Alpine","AlmaLinux","Amazon Linux","Arch Linux","BusyBox","Debian","Fedora","Oracle Linux","Photon OS","Rocky Linux","Ubuntu","Others..."];
    let distro=Select::with_theme(&theme).with_prompt("Linux Distribution").items(&distros).default(0).interact()?;
    let img=match distros[distro]{
        "Alpine"=>"docker.io/library/alpine:latest".to_string(),
        "AlmaLinux"=>"docker.io/library/almalinux:latest".to_string(),
        "Amazon Linux"=>"docker.io/library/amazonlinux:latest".to_string(),
        "Arch Linux"=>"docker.io/library/archlinux:latest".to_string(),
        "BusyBox"=>"docker.io/library/busybox:latest".to_string(),
        "Debian"=>"docker.io/library/debian:stable".to_string(),
        "Fedora"=>"docker.io/library/fedora:latest".to_string(),
        "Oracle Linux"=>"docker.io/library/oraclelinux:latest".to_string(),
        "Photon OS"=>"docker.io/library/photon:latest".to_string(),
        "Rocky Linux"=>"docker.io/library/rockylinux:latest".to_string(),
        "Ubuntu"=>"docker.io/library/ubuntu:latest".to_string(),
        "Others..."=>{
            let custom:String=Input::with_theme(&theme).with_prompt("Image link (input links you trust)").validate_with(|s:&String|{
                let s=s.trim();
                if s.is_empty()||s.contains(char::is_whitespace)||s.starts_with('-'){
                    return Err("Enter an image link like docker.io/library/busybox:latest".to_string());
                }
                if podman().and_then(|mut c|Ok(c.args(["manifest","inspect",s]).output()?.status.success())).unwrap_or(false){
                    Ok(())
                }
                else{
                    Err("Image is unavailable.".to_string())   
                }
            }).interact_text()?;
            custom.trim().to_string()
        },
        _=>unreachable!("Menu items must have a value for img match arm... stupid developer")
    };
    let alias=alias.trim().to_string();
    let name=format!("zsep-{alias}");
    let fmtmb=format!("{membytes}b");
    let fmtsmb=format!("{swapmembytes}b");
    let mut args:Vec<&str>=vec![
        "run","-d","--init","--name",&name,
        "--hostname",&alias,
        "--memory",&fmtmb,
        "--memory-swap",&fmtsmb,
        "--pids-limit",pidslimit.trim(),
        "--cpus",cores.trim(),
    ];
    if let Some(m)=&mount{
        args.extend(["-v",m.as_str(),"-w","/work"]);
    }
    if !network{
        args.extend(["--network","none"]);
    }
    args.extend([img.as_str(),"sleep","infinity"]);
    let ok=podman()?.args(&args).status()?.success();
    if !ok{
        return Err("Could not start the sandbox".into());
    }
    let path=recipe_path(&alias)?;
    fs::create_dir_all(path.parent().ok_or("Bad path.")?)?;
    fs::write(&path,args.join("\n"))?;
    println!("Made sandbox!");
    Ok(())
}
fn start(name:&str)->Result<(),Box<dyn Error>>{
    if !valid_name(name){
        return Err("Invalid sandbox name.".into());
    }
    let full=format!("zsep-{name}");
    if exists(&full){
        if !podman()?.args(["start",&full]).status()?.success(){
            return Err("Could not start the sandbox".into());
        }
    }
    else if recipe_path(name)?.exists(){
        println!("Container is gone, rebuilding a fresh sandbox from the saved config...");
        let text=fs::read_to_string(recipe_path(name)?)?;
        if !podman()?.args(text.lines()).status()?.success(){
            return Err("Could not start the sandbox".into());
        }
    }
    else{
        return Err(format!("No sandbox named '{name}'. Make one with 'zsep make'").into());
    }
    let text=fs::read_to_string(recipe_path(name)?).unwrap_or_default();
    let lines:Vec<&str>=text.lines().collect();
    let start=lines.iter().position(|l|*l=="-w").and_then(|i|lines.get(i+1)).map(|s|s.to_string()).unwrap_or_else(||"/".to_string());
    console(&full,&start)
}
fn remove(alias:&str,yes:bool)->Result<(),Box<dyn Error>>{
    if !valid_name(alias){
        return Err("Invalid sandbox name.".into());
    }
    let full=format!("zsep-{alias}");
    let dir=config_path(&alias)?;
    if !exists(&full)&&!dir.exists(){
        return Err(format!("No sandbox named '{alias}'").into());
    }
    if !yes&&!Confirm::with_theme(&ColorfulTheme::default()).with_prompt(format!("Delete sandbox '{alias}' and its saved configuration?")).default(false).interact()?{
        println!("Cancelled.");
        return Ok(());
    }
    if exists(&full){
        podman()?.args(["rm","-f",&full]).status()?;
    }
    if dir.exists(){
        fs::remove_dir_all(&dir)?;
    }
    println!("Removed '{alias}'.");
    Ok(())
}
fn export(alias:&str,output:Option<PathBuf>)->Result<(),Box<dyn Error>>{
    if !valid_name(alias){
        return Err("Invalid sandbox name.".into());
    }
    let full=format!("zsep-{alias}");
    let dir=config_path(&alias)?;
    if !exists(&full)&&!dir.exists(){
        return Err(format!("No sandbox named '{alias}'").into());
    }
    let recipe=fs::read_to_string(recipe_path(alias)?).map_err(|_|"This sandbox has no saved recipe, so it can't be exported.")?;
    let out_path=output.unwrap_or_else(||PathBuf::from(format!("{alias}.tar.zst")));
    if out_path.exists(){
        return Err(format!("'{}' already exists.",out_path.display()).into())
    }
    let tag=format!("zsep-export-{alias}:latest");
    let tmp=PathBuf::from(format!("{}.tmp",out_path.display()));
    if !podman()?.args(["commit","--quiet",&full,&tag]).status()?.success(){
        return Err("Podman commit failed.".into());
    }
    let result=(||->Result<(),Box<dyn Error>>{
        let tmp_str=tmp.to_string_lossy().to_string();
        if !podman()?.args(["save","--output",&tmp_str,&tag]).status()?.success(){
            return Err("Podman save failed.".into());
        }
        let file=fs::File::create(&out_path)?;
        let mut enc=zstd::stream::write::Encoder::new(file,19)?;
        enc.multithread(std::thread::available_parallelism()?.get() as u32)?;
        let mut ar=tar::Builder::new(enc);
        let mut header=tar::Header::new_gnu();
        header.set_size(recipe.len() as u64);
        header.set_mode(0o644);
        header.set_mtime(0);
        ar.append_data(&mut header,"recipe",recipe.as_bytes())?;
        ar.append_path_with_name(&tmp,"image.tar")?;
        ar.into_inner()?.finish()?;
        Ok(())
    })();
    let _=fs::remove_file(&tmp);
    let _=podman()?.args(["rmi","-f",&tag]).status();
    if let Err(e)=result{
        let _=fs::remove_file(&out_path);
        return Err(format!("Export failed: {e}").into());
    }
    println!("Saved successfully!");
    Ok(())
}
fn import(file:PathBuf,alias:&str)->Result<(),Box<dyn Error>>{
    if !valid_name(alias){
        return Err("Invalid sandbox name.".into());
    }
    if !file.is_file(){
        return Err(format!("'{}' is not a file.",file.display()).into());
    }
    if exists(&format!("zsep-{alias}"))|config_path(&alias)?.exists(){
        return Err("That name is already taken.".into());
    }
    let name=format!("zsep-{alias}");
    let dec=zstd::stream::Decoder::new(fs::File::open(&file)?)?;
    let mut ar=tar::Archive::new(dec);
    let mut args:Vec<String>=Vec::new();
    for entry in ar.entries()?{
        let mut entry=entry?;
        let path=entry.path()?.to_string_lossy().to_string();
        match path.as_str(){
            "recipe"=>{
                let mut text=String::new();
                entry.read_to_string(&mut text)?;
                args=text.lines().map(String::from).collect();
                if let Some(i)=args.iter().position(|a|a=="-v"){
                    let mount=Input::with_theme(&ColorfulTheme::default()).with_prompt("Mount path").default(std::env::current_dir()?.display().to_string()).validate_with(|s:&String|if expand_tilde(s).is_dir(){Ok(())}else{Err("Not a folder".to_string())}).interact_text()?;
                    let mount=fs::canonicalize(expand_tilde(&mount))?;
                    let flag=args[i+1].rsplit(':').next().unwrap_or("O").to_string();
                    args[i+1]=format!("{}:/work:{flag}",mount.display());
                }
            }
            "image.tar"=>{
                let n=args.len();
                if n<3{
                    return Err("Archive has a missing or unreadable recipe".into());
                }
                let mut load=podman()?.args(["load","-q"]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
                {
                    let mut stdin=load.stdin.take().ok_or("No STDIN for Podman load")?;
                    io::copy(&mut entry,&mut stdin)?;
                }
                let out=load.wait_with_output()?;
                if !out.status.success(){
                    return Err("Podman load failed".into());
                }
                let stdout=String::from_utf8_lossy(&out.stdout);
                let image=stdout.lines().find_map(|l|l.split_once(": ").map(|(_,rest)|rest.trim().to_string())).unwrap_or_default();
                if image.is_empty(){
                    return Err("Podman load did not report an image name.".into());
                }
                args[n-3]=image;
                if let Some(i)=args.iter().position(|a|a=="--name"){
                    args[i+1]=name.clone();
                }
            }
            _=>{}
        }
    }
    if args.is_empty(){
        return Err("Archive has no image in it.".into());
    }
    if !podman()?.args(&args).status()?.success(){
        return Err("Could not start the sandbox".into());
    }
    let path=recipe_path(alias)?;
    fs::create_dir_all(path.parent().ok_or("Bad path.")?)?;
    fs::write(&path,args.join("\n"))?;
    println!("Imported succesfully.");
    Ok(())
}
fn list(output:Option<Vec<String>>)->Result<(),Box<dyn Error>>{
    let wanted:Vec<String>=output.unwrap_or_else(||["name","state","cpu","mem","memp","pids","status","image"].iter().map(|s|s.to_string()).collect());
    let mut cols=Vec::new();
    for w in &wanted{
        match COLUMNS.iter().find(|c|c.0==w.to_lowercase()){
            Some(c)=>cols.push(c),
            None=>{
                let valid:Vec<&str>=COLUMNS.iter().map(|c|c.0).collect();
                return Err(format!("Unknown column '{w}'. Choose from {}",valid.join(", ")).into());
            }
        }
    }
    let dir=zsep_dir()?.join("configs");
    let mut names:Vec<String>=Vec::new();
    if dir.exists(){
        for e in fs::read_dir(&dir)?.filter_map(|e|e.ok()){
            if e.path().is_dir(){
                if let Ok(n)=e.file_name().into_string(){
                    if valid_name(&n){
                        names.push(n);
                    }
                }
            }
        }
    }
    names.sort();
    if names.is_empty(){
        println!("No sandbox yet. Make one with 'zsep make'");
        return Ok(());
    }
    let stats=podman()?.args(["stats","--no-stream","--format","{{.Name}}|{{.CPUPerc}}|{{.MemUsage}}|{{.MemPerc}}|{{.PIDs}}"]).output()?;
    let stats=String::from_utf8_lossy(&stats.stdout).to_string();
    let ps=podman()?.args(["ps","-a","--filter","name=zsep-","--format","{{.Names}}|{{.Status}}|{{.Image}}"]).output()?;
    let ps=String::from_utf8_lossy(&ps.stdout).to_string();
    let dash=||"-".to_string();
    let mut rows=Vec::new();
    for n in names{
        let full=format!("zsep-{n}");
        let p:Option<Vec<&str>>=ps.lines().find(|l|l.split('|').next()==Some(full.as_str())).map(|l|l.split('|').collect());
        let status=p.as_ref().and_then(|p|p.get(1)).map(|s|s.to_string()).unwrap_or_else(||"No container.".to_string());
        let image=p.as_ref().and_then(|p|p.get(2)).map(|s|s.replace("docker.io/library/","")).unwrap_or_else(dash);
        let running=status.starts_with("Up");
        let s:Option<Vec<&str>>=if running{
            stats.lines().find(|l|l.split('|').next()==Some(full.as_str())).map(|l|l.split('|').collect())
        }else{
            None
        };
        let get=|i:usize|s.as_ref().and_then(|s|s.get(i)).map(|x|x.to_string()).unwrap_or_else(dash);
        rows.push(Row{
            state:if running{"running"}else if p.is_some(){"stopped"}else{"config"}.to_string(),
            cpu:get(1),mem:get(2),memp:get(3),pids:get(4),
            name:n,status,image
        });
    }
    let headers:Vec<String>=cols.iter().map(|c|c.0.to_uppercase()).collect();
    let widths:Vec<usize>=cols.iter().zip(&headers).map(|(c,h)|{
        let longest=rows.iter().map(|r|(c.3)(r).chars().count()).max().unwrap_or(0);
        longest.max(h.chars().count())
    }).collect();
    let fmt=|cells:Vec<&str>|->String{
        let parts:Vec<String>=cells.iter().zip(cols.iter()).zip(&widths).map(|((v,c),w)|{
            if c.2{
                format!("{:>w$}",v,w=*w)
            }else{
                format!("{:<w$}",v,w=*w)
            }
        }).collect();
        parts.join("  ").trim_end().to_string()
    };
    println!("{}",fmt(headers.iter().map(|h|h.as_str()).collect()));
    for r in &rows{
        println!("{}",fmt(cols.iter().map(|c|(c.3)(r)).collect()));
    }
    Ok(())
}