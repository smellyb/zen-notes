fn main() {
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=app-icon.ico");
        let mut res = winresource::WindowsResource::new();
        res.set_icon("app-icon.ico");
        res.set("ProductName", "桌面便签 (ZenNotes)");
        res.set("FileDescription", "轻量 Windows 原生桌面便签");
        res.set_manifest(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity version="2.0.0.0" processorArchitecture="*" name="ZenNotes.Desktop" type="win32"/>
  <description>桌面便签 (ZenNotes)</description>
  <dependency>
    <dependentAssembly>
      <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
    </dependentAssembly>
  </dependency>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application>
      <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
    </application>
  </compatibility>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/PM</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2, PerMonitor</dpiAwareness>
    </windowsSettings>
  </application>
</assembly>"#,
        );
        if let Err(err) = res.compile() {
            eprintln!("Failed to compile Windows resources: {err}");
            std::process::exit(1);
        }
    }
}
