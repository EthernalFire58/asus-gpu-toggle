//! The Start menu entry, which is where Armoury Crate looks for programs to link to a key.

use std::path::PathBuf;

use winsafe::{self as w, co, prelude::*};

fn link() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join(r"Microsoft\Windows\Start Menu\Programs\GPU Toggle.lnk"))
}

pub fn add() -> w::AnyResult<String> {
    let exe = std::env::current_exe()?;
    let link = link().ok_or("APPDATA is not set")?;
    let _com = w::CoInitializeEx(co::COINIT::APARTMENTTHREADED)?;
    let shell = w::CoCreateInstance::<w::IShellLink>(&co::CLSID::ShellLink, None::<&w::IUnknown>, co::CLSCTX::INPROC_SERVER)?;
    shell.SetPath(&exe.to_string_lossy())?;
    shell.SetDescription("Switch between Eco and Standard GPU mode")?;
    shell.QueryInterface::<w::IPersistFile>()?.Save(Some(&link.to_string_lossy()), true)?;
    Ok(format!("Added to the Start menu: GPU Toggle -> {}", exe.display()))
}

pub fn remove() -> w::AnyResult<String> {
    std::fs::remove_file(link().ok_or("APPDATA is not set")?)?;
    Ok("Removed from the Start menu: GPU Toggle".into())
}
