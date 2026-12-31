//! Post-build helper: embeds the application icon, manifest and version info into the exe.
//!
//! Usage: cargo run --release --example patch_resources -- <exe> <icon.png>

use editpe::types::{FixedFileInfo, VersionU16, VersionU32};
use editpe::{Image, VersionInfo, VersionStringTable};
use indexmap::IndexMap;

const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity version="1.11.4.0" processorArchitecture="*" name="TheButcher.Launcher" type="win32"/>
  <description>TheButcherLauncher</description>
  <dependency>
    <dependentAssembly>
      <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
    </dependentAssembly>
  </dependency>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application>
      <supportedOS Id="{e2011457-1546-43c5-a5fe-008deee3d3f0}"/>
      <supportedOS Id="{35138b9a-5d96-4fbd-8e2d-a2440225f93a}"/>
      <supportedOS Id="{4a2f28e3-53b9-4441-ba9c-d69d4a4a6e38}"/>
      <supportedOS Id="{1f676c76-80e1-4239-95bb-83d0f6d0da78}"/>
      <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
    </application>
  </compatibility>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2, PerMonitor</dpiAwareness>
      <longPathAware xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">true</longPathAware>
    </windowsSettings>
  </application>
</assembly>
"#;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let exe = args
        .next()
        .ok_or("usage: patch_resources <exe> <icon.png>")?;
    let icon = args
        .next()
        .ok_or("usage: patch_resources <exe> <icon.png>")?;

    let mut image = Image::parse_file(&exe)?;
    let mut resources = image.resource_directory().cloned().unwrap_or_default();

    // 1. Multi-resolution application icon from the 256px PNG master.
    resources.set_main_icon_file(&icon)?;

    // 2. Manifest (visual styles, long paths, PerMonitorV2 DPI awareness).
    resources.set_manifest(MANIFEST)?;

    // 3. Version info shown in Windows Explorer properties.
    let mut strings: IndexMap<String, String, foldhash::fast::RandomState> =
        IndexMap::with_hasher(Default::default());
    for (key, value) in [
        ("CompanyName", "TheButcherStudio"),
        ("FileDescription", "TheButcherLauncher"),
        ("FileVersion", "1.11.4.0"),
        ("InternalName", "TheButcherLauncher"),
        ("LegalCopyright", "Copyright (c) 2026 TheButcherStudio"),
        ("OriginalFilename", "TheButcherLauncher.exe"),
        ("ProductName", "TheButcherLauncher"),
        ("ProductVersion", "1.11.4.0"),
    ] {
        strings.insert(key.to_owned(), value.to_owned());
    }

    let mut info = FixedFileInfo::default();
    // dwFileVersionMS = 0x0001_000B (1.11), dwFileVersionLS = 0x0004_0000 (4.0) -> 1.11.4.0.
    info.file_version = VersionU32 {
        major: 0x0001_000B,
        minor: 0x0004_0000,
    };
    info.product_version = VersionU32 {
        major: 0x0001_000B,
        minor: 0x0004_0000,
    };

    let version = VersionInfo {
        info,
        strings: vec![VersionStringTable {
            key: "040904b0".to_owned(),
            strings,
        }],
        vars: vec![VersionU16 {
            major: 0x0409,
            minor: 0x04b0,
        }],
    };
    resources.set_version_info(&version)?;

    image.set_resource_directory(resources)?;
    image.write_file(&exe)?;
    println!("Resources patched: {exe}");
    Ok(())
}
