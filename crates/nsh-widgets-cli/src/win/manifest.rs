use anyhow::{Context as _, bail};

use super::hostfile::{DIR, EXE, HostFile, HostWidget};

const NAMESPACES: &str = r#"xmlns:uap3="http://schemas.microsoft.com/appx/manifest/uap/windows10/3" xmlns:com="http://schemas.microsoft.com/appx/manifest/com/windows10" "#;
const RUNTIME: &str = r#"<PackageDependency Name="Microsoft.WindowsAppRuntime.2" MinVersion="2.0.0.0" Publisher="CN=Microsoft Corporation, O=Microsoft Corporation, L=Redmond, S=Washington, C=US"/>"#;
const WIDGETS: &str = "com.microsoft.windows.widgets";

pub fn host_path() -> String {
    format!("nsh/assets/{DIR}/{EXE}").replace('/', "\\")
}

pub fn screenshot(kind: &str) -> String {
    format!("Assets\\nsh-widgets\\{kind}.png")
}

pub fn attribute<'a>(manifest: &'a str, element: &str, name: &str) -> Option<&'a str> {
    let start = manifest.find(&format!("<{element} "))?;
    let tag = &manifest[start..start + manifest[start..].find('>')?];
    let value = &tag[tag.find(&format!(" {name}=\""))? + name.len() + 3..];
    value.split('"').next()
}

pub fn clsid(identity: &str) -> String {
    let mut hash: u128 = 0x6c62272e07bb014262b821756295c58d;
    for byte in format!("nsh-widgets:{identity}").bytes() {
        hash ^= u128::from(byte);
        hash = hash.wrapping_mul(0x0000000001000000000000000000013b);
    }
    hash = (hash & !(0xf << 76) & !(0x3 << 62)) | (0x8 << 76) | (0x2 << 62);
    let hex = format!("{hash:032X}");
    format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    )
}

fn xml(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn definition(widget: &HostWidget) -> String {
    let name = xml(&widget.name);
    let about = if widget.description.is_empty() {
        name.clone()
    } else {
        xml(&widget.description)
    };
    let sizes: String = widget
        .sizes()
        .iter()
        .map(|s| format!(r#"<Capability><Size Name="{s}"/></Capability>"#))
        .collect();
    let shot = screenshot(&xml(&widget.kind));
    format!(
        r#"<Definition Id="{kind}" DisplayName="{name}" Description="{about}" AllowMultiple="true" IsCustomizable="{custom}"><Capabilities>{sizes}</Capabilities><ThemeResources><Icons><Icon Path="Assets\Square44x44Logo.png"/></Icons><Screenshots><Screenshot Path="{shot}" DisplayAltText="{name}"/></Screenshots><DarkMode/><LightMode/></ThemeResources></Definition>"#,
        kind = xml(&widget.kind),
        custom = !widget.options.is_empty(),
    )
}

fn extensions(host: &HostFile, clsid: &str) -> String {
    let name = xml(if host.name.is_empty() { "Widgets" } else { &host.name });
    let exe = host_path();
    let definitions: String = host
        .widgets
        .iter()
        .filter(|w| !w.sizes().is_empty())
        .map(definition)
        .collect();
    format!(
        r#"<com:Extension Category="windows.comServer"><com:ComServer><com:ExeServer Executable="{exe}" Arguments="provider -RegisterProcessAsComServer" DisplayName="{name} widgets"><com:Class Id="{clsid}" DisplayName="{name} widgets"/></com:ExeServer></com:ComServer></com:Extension>
<uap3:Extension Category="windows.appExtension"><uap3:AppExtension Name="{WIDGETS}" DisplayName="{name}" Id="NshWidgets" PublicFolder="Assets"><uap3:Properties><WidgetProvider><ProviderIcons><Icon Path="Assets\StoreLogo.png"/></ProviderIcons><Activation><CreateInstance ClassId="{clsid}"/></Activation><Definitions>{definitions}</Definitions></WidgetProvider></uap3:Properties></uap3:AppExtension></uap3:Extension>
"#
    )
}

pub fn add_widgets(manifest: &str, host: &HostFile, clsid: &str) -> anyhow::Result<String> {
    if manifest.contains(WIDGETS) {
        bail!("the package has widgets already");
    }
    if host.widgets.iter().all(|w| w.sizes().is_empty()) {
        bail!("no widget kind has a small, medium or large family");
    }
    let mut out = manifest.to_owned();
    let root = out.find("<Package ").context("the manifest has no <Package>")? + "<Package ".len();
    out.insert_str(root, NAMESPACES);
    out = out.replacen("IgnorableNamespaces=\"", "IgnorableNamespaces=\"uap3 com ", 1);
    let dependencies = out
        .find("</Dependencies>")
        .context("the manifest has no <Dependencies>")?;
    out.insert_str(dependencies, RUNTIME);
    let end = out
        .find("</Application>")
        .context("the manifest has no <Application>")?;
    let added = extensions(host, clsid);
    match out[..end].rfind("</Extensions>") {
        Some(at) => out.insert_str(at, &added),
        None => out.insert_str(end, &format!("<Extensions>\n{added}</Extensions>\n")),
    }
    Ok(out)
}
