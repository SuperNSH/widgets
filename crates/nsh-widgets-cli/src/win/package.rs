use std::{
    path::{Path, PathBuf},
    process::Command,
};

use anyhow::{Context as _, bail};

use crate::Args;

use super::{
    hostfile::{DIR, EXE, FILE, HostFile},
    manifest,
};

const MANIFEST: &str = "AppxManifest.xml";

pub fn sdk_tool(name: &str) -> PathBuf {
    if let Some(dir) = std::env::var_os("NSH_WIDGETS_SDK_BIN") {
        return PathBuf::from(dir).join(name);
    }
    let arch = if cfg!(target_arch = "aarch64") { "arm64" } else { "x64" };
    let kits = std::env::var_os("ProgramFiles(x86)").map(|p| PathBuf::from(p).join("Windows Kits/10/bin"));
    let mut versions: Vec<(Vec<u32>, PathBuf)> = kits
        .and_then(|dir| std::fs::read_dir(dir).ok())
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| {
            let number = e
                .file_name()
                .to_string_lossy()
                .split('.')
                .filter_map(|p| p.parse().ok())
                .collect();
            (number, e.path().join(arch).join(name))
        })
        .filter(|(_, tool)| tool.is_file())
        .collect();
    versions.sort();
    versions.pop().map_or_else(|| PathBuf::from(name), |(_, tool)| tool)
}

fn run(tool: &str, args: &[&std::ffi::OsStr]) -> anyhow::Result<()> {
    let path = sdk_tool(tool);
    let out = Command::new(&path)
        .args(args)
        .output()
        .with_context(|| format!("run {} (install the Windows SDK)", path.display()))?;
    if !out.status.success() {
        bail!(
            "{tool} failed:\n{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    }
    Ok(())
}

pub fn machine(exe: &Path) -> anyhow::Result<&'static str> {
    let bytes = std::fs::read(exe).with_context(|| format!("read {}", exe.display()))?;
    let header = bytes
        .get(0x3c..0x40)
        .and_then(|b| b.try_into().ok())
        .map(|b| u32::from_le_bytes(b) as usize);
    match header.and_then(|at| bytes.get(at + 4..at + 6)) {
        Some([0x64, 0x86]) => Ok("x64"),
        Some([0x64, 0xaa]) => Ok("arm64"),
        _ => bail!("{} is not an x64 or arm64 Windows program", exe.display()),
    }
}

pub fn msix(args: &Args) -> anyhow::Result<()> {
    let input = args
        .msix
        .as_deref()
        .context("msix needs --msix FILE, from nsh package --target windows --format msix")?;
    let out = args.out.clone().unwrap_or_else(|| {
        let stem = input.file_stem().unwrap_or_default().to_string_lossy();
        input.with_file_name(format!("{stem}-widgets.msix"))
    });
    if !cfg!(windows) {
        bail!("msix packs with the Windows SDK's makeappx: run it on Windows");
    }
    let work = args.app.join(".nsh-widgets/work/msix");
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work)?;
    run(
        "makeappx.exe",
        &[
            "unpack".as_ref(),
            "/o".as_ref(),
            "/p".as_ref(),
            input.as_os_str(),
            "/d".as_ref(),
            work.as_os_str(),
        ],
    )?;
    let dir = work.join("nsh/assets").join(DIR);
    let exe = dir.join(EXE);
    if !exe.is_file() || !dir.join(FILE).is_file() {
        bail!("the package has no widget host: run nsh-widgets build --only windows, then nsh package again");
    }
    let path = work.join(MANIFEST);
    let text = std::fs::read_to_string(&path).with_context(|| format!("read {}", path.display()))?;
    let identity = manifest::attribute(&text, "Identity", "Name").context("the manifest has no identity name")?;
    let arch = manifest::attribute(&text, "Identity", "ProcessorArchitecture").unwrap_or("x64");
    let built = machine(&exe)?;
    if arch != built {
        bail!("the app is {arch} and nsh-widgets-host.exe is {built}: build it for {arch}");
    }
    let clsid = manifest::clsid(identity);
    let mut host = HostFile::read(&dir.join(FILE))?;
    host.clsid = Some(clsid.clone());
    host.write(&dir.join(FILE))?;
    std::fs::write(&path, manifest::add_widgets(&text, &host, &clsid)?)?;
    #[cfg(windows)]
    for widget in &host.widgets {
        let file = work.join(manifest::screenshot(&widget.kind));
        std::fs::create_dir_all(file.parent().context("screenshot directory")?)?;
        super::window::screenshot(widget, &file)?;
    }
    for generated in ["AppxBlockMap.xml", "AppxSignature.p7x", "[Content_Types].xml"] {
        let _ = std::fs::remove_file(work.join(generated));
    }
    run(
        "makeappx.exe",
        &[
            "pack".as_ref(),
            "/o".as_ref(),
            "/d".as_ref(),
            work.as_os_str(),
            "/p".as_ref(),
            out.as_os_str(),
        ],
    )?;
    if let Some(cert) = &args.sign {
        let password = std::env::var_os("NSH_WINDOWS_CERT_PASSWORD");
        let mut sign: Vec<&std::ffi::OsStr> = vec![
            "sign".as_ref(),
            "/fd".as_ref(),
            "SHA256".as_ref(),
            "/f".as_ref(),
            cert.as_os_str(),
        ];
        if let Some(password) = &password {
            sign.extend(["/p".as_ref(), password.as_os_str()]);
        }
        sign.push(out.as_os_str());
        run("signtool.exe", &sign)?;
    }
    println!("wrote {} (widget provider {clsid})", out.display());
    Ok(())
}
