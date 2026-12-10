use std::{
    error::Error,
    path::PathBuf,
    fs,
    process::{
        Command
    }
};
use rustyline::{
    error::ReadlineError,
    DefaultEditor
};
pub fn parse_size(input:&str)->Result<u64,String>{
    let text=input.trim().to_ascii_uppercase();
    let split=text.find(|c:char|!c.is_ascii_digit()).unwrap_or(text.len());
    let (number,unit)=text.split_at(split);
    let number:u64=number.parse().map_err(|_|"Start with a whole number, like 1G.".to_string())?;
    let multiplier:u64=match unit.trim(){
        ""|"B"=>1,
        "K"|"KB"=>1024,
        "M"|"MB"=>1024*1024,
        "G"|"GB"=>1024*1024*1024,
        other=>return Err(format!("Unknown unit '{other}', please use B,KB,MB, or GB."))
    };
    let bytes=number.checked_mul(multiplier).ok_or_else(||"That number is too large.".to_string())?;
    Ok(bytes)
}
pub fn exists(full:&str)->bool{
    podman().and_then(|mut c|Ok(c.args(["container","exists",full]).status()?.success())).unwrap_or(false)
}
pub fn zsep_dir()->Result<PathBuf,Box<dyn Error>>{
    Ok(dirs::home_dir().ok_or("Could not find your home folder")?.join(".zsep"))
}
pub fn recipe_path(name:&str)->Result<PathBuf,Box<dyn Error>>{
    Ok(zsep_dir()?.join("configs").join(name).join("recipe"))
}
pub fn config_path(name:&str)->Result<PathBuf,Box<dyn Error>>{
    Ok(zsep_dir()?.join("configs").join(name))
}
pub fn valid_name(name:&str)->bool{
    name.chars().next().map_or(false,|c|c.is_ascii_alphanumeric())&&name.chars().all(|c|c.is_ascii_alphanumeric()||matches!(c,'_'|'.'|'-'))
}
pub fn expand_tilde(p:&str)->PathBuf{
    let p=p.trim();
    if p=="~"{
        return dirs::home_dir().unwrap_or_else(||PathBuf::from(p))
    }
    if let Some(rest)=p.strip_prefix("~/"){
        if let Some(home)=dirs::home_dir(){
            return home.join(rest);
        }
    }
    PathBuf::from(p)
}
pub fn console(name:&str,start:&str)->Result<(),Box<dyn Error>>{
    println!("Welcome to ZSEP console! type '/help' for help.");
    let mut rl=DefaultEditor::new()?;
    let mut cwd=start.to_string();
    loop{
        let line=match rl.readline(&format!("zsep {cwd} > ")){
            Ok(l)=>l,
            Err(ReadlineError::Interrupted)=>continue,
            Err(ReadlineError::Eof)=>break,
            Err(e)=>return Err(e.into())
        };
        let line=line.trim();
        if line.is_empty(){
            continue;
        }
        let _=rl.add_history_entry(line);
        let Some(parts)=shlex::split(line)else{
            eprintln!("Unbalanced quote");
            continue;
        };
        let words:Vec<&str>=parts.iter().map(String::as_str).collect();
        match words.as_slice(){
            ["/cd",..] if words.len()<=2=>{
                let target:&str=if let [_,t]=words.as_slice(){t}else{"/"};
                let quoted=shlex::try_quote(target)?;
                let out=podman()?.args(["exec","-w",&cwd,name,"sh","-c",&format!("cd {quoted} && pwd")]).output()?;
                if out.status.success(){
                    cwd=String::from_utf8_lossy(&out.stdout).trim().to_string();
                }else{
                    eprintln!("{}",String::from_utf8_lossy(&out.stderr).trim());
                }
            }
            ["/clear"]=>{
                print!("\x1B[2J\x1B[3J\x1B[H");
                std::io::Write::flush(&mut std::io::stdout())?;
            },
            ["/diff"]=>{
                podman()?.args(["diff",name]).status()?;
            },
            ["/exit"]=>break,
            ["/help"]=>println!(
                "/cd <path> - Change directory.\n\
                /clear - Clears the terminal.\n\
                /diff - Lists changed files.\n\
                /exit - Exits the console.\n\
                /help - Prints commands and what they do.\n\
                /logs - Shows sandbox logs.\n\
                /stats - Shows sandbox statistics."
            ),
            ["/logs"]=>{
                    podman()?.args(["logs",name]).status()?;
            },
            ["/stats"]=>{
                podman()?.args(["stats","--no-stream",name]).status()?;
            },
            _=>{
                podman()?.args(["exec","-it","-w",&cwd,name,"sh","-c",line]).status()?;
            }
        }
    }
    podman()?.args(["stop","-t","0",&name]).status()?;
    Ok(())
}
pub fn podman()->Result<Command,Box<dyn Error>>{
    let root=zsep_dir()?.join("storage");
    fs::create_dir_all(&root)?;
    let mut cmd=Command::new("podman");
    cmd.arg("--root").arg(root);
    Ok(cmd)
}