//! The answer file Windows Setup reads from the install medium's root (docs/CONTRACT.md T60),
//! made from a typed request alone: the same request gives the same bytes, and nothing a person
//! typed reaches it but a parsed language and key. Its commands are fixed text.

use crate::win_request::{Edition, Lang, ProductKey};
use std::fmt::Write as _;

/// The user every Windows image signs in as, and its password (T60).
pub const USER: &str = "twin";
/// Where the medium's `$OEM$/$1` puts the agent (T59, T64).
pub const AGENT_EXE: &str = r"C:\Program Files\localix-twin\twin.exe";
/// The folder Defender leaves to the work done in the twin.
pub const WORK_DIR: &str = r"C:\Users\twin\work";
/// The disk Windows is installed onto, as Setup numbers it: the virtio disk comes before the
/// removable USB medium (T59).
pub const TARGET_DISK: u32 = 0;

/// What one answer file is made from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answers {
    lang: Lang,
    key: ProductKey,
}

impl Answers {
    /// A request: the language, and the key asked for or the edition's generic one.
    #[must_use]
    pub fn new(lang: Lang, edition: Edition, key: Option<ProductKey>) -> Self {
        Self {
            lang,
            key: key.unwrap_or_else(|| edition.generic_key()),
        }
    }
}

/// Setup's checks turned off, before it looks at the machine (windowsPE).
const BYPASSES: &[&str] = &[
    r"reg add HKLM\SYSTEM\Setup\LabConfig /v BypassTPMCheck /t REG_DWORD /d 1 /f",
    r"reg add HKLM\SYSTEM\Setup\LabConfig /v BypassSecureBootCheck /t REG_DWORD /d 1 /f",
    r"reg add HKLM\SYSTEM\Setup\LabConfig /v BypassRAMCheck /t REG_DWORD /d 1 /f",
    r"reg add HKLM\SYSTEM\Setup\LabConfig /v BypassCPUCheck /t REG_DWORD /d 1 /f",
    r"reg add HKLM\SYSTEM\Setup\MoSetup /v AllowUpgradesWithUnsupportedTPMOrCPU /t REG_DWORD /d 1 /f",
];

/// The machine's settings, as SYSTEM before OOBE (specialize).
const SPECIALIZE: &[&str] = &[
    r"reg add HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\OOBE /v BypassNRO /t REG_DWORD /d 1 /f",
    r"reg add HKLM\SYSTEM\CurrentControlSet\Control\BitLocker /v PreventDeviceEncryption /t REG_DWORD /d 1 /f",
    r"reg add HKLM\SYSTEM\CurrentControlSet\Control\CrashControl /v AutoReboot /t REG_DWORD /d 0 /f",
    r#"reg add "HKLM\SOFTWARE\Microsoft\Windows\Windows Error Reporting" /v Disabled /t REG_DWORD /d 1 /f"#,
    r#"reg add "HKLM\SOFTWARE\Policies\Microsoft\Windows NT\SystemRestore" /v DisableSR /t REG_DWORD /d 1 /f"#,
    r"powercfg /hibernate off",
];

/// What the first sign-in does, in order, each with what it is for.
const FIRST_LOGON: &[(&str, &str)] = &[
    (
        r#"powershell -NoProfile -Command "Set-ExecutionPolicy -ExecutionPolicy RemoteSigned -Scope LocalMachine -Force""#,
        "PowerShell runs local scripts such as npm's shims",
    ),
    (
        r#"reg add "HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\AppModelUnlock" /v AllowDevelopmentWithoutDevLicense /t REG_DWORD /d 1 /f"#,
        "Developer Mode: symbolic links without elevation",
    ),
    (
        r"pnputil /add-driver C:\Windows\Drivers\viogpudo\*.inf /subdirs /install",
        "the virtio display driver: any resolution",
    ),
    (
        r#"reg add "HKCU\Control Panel\Desktop" /v LogPixels /t REG_DWORD /d 192 /f"#,
        "200 % scale from the next sign-in",
    ),
    (
        r#"reg add "HKCU\Control Panel\Desktop" /v Win8DpiScaling /t REG_DWORD /d 1 /f"#,
        "the scale is the user's own",
    ),
    ("powercfg /change standby-timeout-ac 0", "never asleep"),
    (
        "powercfg /change monitor-timeout-ac 0",
        "the screen never off",
    ),
    (r"cmd /c mkdir C:\Users\twin\work", "the work folder"),
    (
        r#"powershell -NoProfile -Command "Add-MpPreference -ExclusionPath 'C:\Program Files\localix-twin','C:\Users\twin\work'""#,
        "Defender leaves the agent and the work folder alone",
    ),
    (
        r#"schtasks /Create /F /TN localix-twin /SC ONLOGON /RU twin /RL HIGHEST /IT /TR "\"C:\Program Files\localix-twin\twin.exe\" guest serve --listen tcp://0.0.0.0:7000 --token-file \"C:\Program Files\localix-twin\agent.token\" --announce tcp://10.0.2.100:7001""#,
        "the agent starts at every sign-in, elevated",
    ),
    (
        r#"netsh advfirewall firewall add rule name=localix-twin dir=in action=allow protocol=TCP localport=7000 program="C:\Program Files\localix-twin\twin.exe""#,
        "the host reaches the agent",
    ),
    (
        r#"reg delete "HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon" /v AutoLogonCount /f"#,
        "signing in by itself for good",
    ),
    (
        "schtasks /Run /TN localix-twin",
        "the agent starts now and announces itself",
    ),
];

/// Text safe inside an element or an attribute.
fn esc(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// An answer file under construction.
struct Xml(String);

impl Xml {
    fn open(&mut self, depth: usize, tag: &str) {
        let _ = writeln!(self.0, "{:depth$}<{tag}>", "", depth = depth * 2);
    }

    fn close(&mut self, depth: usize, name: &str) {
        let _ = writeln!(self.0, "{:depth$}</{name}>", "", depth = depth * 2);
    }

    fn leaf(&mut self, depth: usize, name: &str, text: &str) {
        let _ = writeln!(
            self.0,
            "{:depth$}<{name}>{}</{name}>",
            "",
            esc(text),
            depth = depth * 2
        );
    }

    fn component(&mut self, name: &str) {
        self.open(
            2,
            &format!(
                "component name=\"{name}\" processorArchitecture=\"arm64\" \
                 publicKeyToken=\"31bf3856ad364e35\" language=\"neutral\" versionScope=\"nonSxS\" \
                 xmlns:wcm=\"http://schemas.microsoft.com/WMIConfig/2002/State\" \
                 xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\""
            ),
        );
    }

    fn locales(&mut self, name: &str, lang: &Lang) {
        let tag = lang.windows_tag();
        self.component(name);
        self.leaf(3, "InputLocale", "0409:00000409");
        self.leaf(3, "SystemLocale", &tag);
        self.leaf(3, "UILanguage", &tag);
        self.leaf(3, "UserLocale", &tag);
        self.close(2, "component");
    }

    fn run_synchronous(&mut self, depth: usize, commands: &[&str]) {
        self.open(depth, "RunSynchronous");
        for (i, c) in (1..).zip(commands) {
            self.open(depth + 1, "RunSynchronousCommand wcm:action=\"add\"");
            self.leaf(depth + 2, "Order", &i.to_string());
            self.leaf(depth + 2, "Path", c);
            self.close(depth + 1, "RunSynchronousCommand");
        }
        self.close(depth, "RunSynchronous");
    }
}

/// The answer file for `a`.
#[must_use]
pub fn answer_file(a: &Answers) -> String {
    let mut x = Xml(String::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n"));
    x.open(0, "unattend xmlns=\"urn:schemas-microsoft-com:unattend\"");
    windows_pe(&mut x, a);
    specialize(&mut x, a);
    oobe(&mut x, a);
    x.close(0, "unattend");
    x.0
}

fn windows_pe(x: &mut Xml, a: &Answers) {
    x.open(1, "settings pass=\"windowsPE\"");
    let tag = a.lang.windows_tag();
    x.component("Microsoft-Windows-International-Core-WinPE");
    x.open(3, "SetupUILanguage");
    x.leaf(4, "UILanguage", &tag);
    x.close(3, "SetupUILanguage");
    x.leaf(3, "InputLocale", "0409:00000409");
    x.leaf(3, "SystemLocale", &tag);
    x.leaf(3, "UILanguage", &tag);
    x.leaf(3, "UserLocale", &tag);
    x.close(2, "component");
    x.component("Microsoft-Windows-Setup");
    disk(x);
    x.open(3, "ImageInstall");
    x.open(4, "OSImage");
    x.open(5, "InstallFrom");
    x.open(6, "MetaData wcm:action=\"add\"");
    x.leaf(7, "Key", "/IMAGE/INDEX");
    x.leaf(7, "Value", "1");
    x.close(6, "MetaData");
    x.close(5, "InstallFrom");
    x.open(5, "InstallTo");
    x.leaf(6, "DiskID", &TARGET_DISK.to_string());
    x.leaf(6, "PartitionID", "3");
    x.close(5, "InstallTo");
    x.leaf(5, "InstallToAvailablePartition", "false");
    x.close(4, "OSImage");
    x.close(3, "ImageInstall");
    x.open(3, "UserData");
    x.leaf(4, "AcceptEula", "true");
    x.leaf(4, "FullName", USER);
    x.open(4, "ProductKey");
    x.leaf(5, "Key", a.key.as_str());
    x.leaf(5, "WillShowUI", "Never");
    x.close(4, "ProductKey");
    x.close(3, "UserData");
    x.open(3, "DynamicUpdate");
    x.leaf(4, "Enable", "false");
    x.leaf(4, "WillShowUI", "Never");
    x.close(3, "DynamicUpdate");
    x.run_synchronous(3, BYPASSES);
    x.close(2, "component");
    x.close(1, "settings");
}

/// The target disk wiped: EFI 128 MB, MSR 128 MB, Windows on the rest.
fn disk(x: &mut Xml) {
    x.open(3, "DiskConfiguration");
    x.open(4, "Disk wcm:action=\"add\"");
    x.leaf(5, "DiskID", &TARGET_DISK.to_string());
    x.leaf(5, "WillWipeDisk", "true");
    x.open(5, "CreatePartitions");
    for (order, kind, size) in [
        ("1", "EFI", Some("128")),
        ("2", "MSR", Some("128")),
        ("3", "Primary", None),
    ] {
        x.open(6, "CreatePartition wcm:action=\"add\"");
        x.leaf(7, "Order", order);
        x.leaf(7, "Type", kind);
        match size {
            Some(s) => x.leaf(7, "Size", s),
            None => x.leaf(7, "Extend", "true"),
        }
        x.close(6, "CreatePartition");
    }
    x.close(5, "CreatePartitions");
    x.open(5, "ModifyPartitions");
    for (order, format, label, letter) in [
        ("1", "FAT32", "System", None),
        ("3", "NTFS", "Windows", Some("C")),
    ] {
        x.open(6, "ModifyPartition wcm:action=\"add\"");
        x.leaf(7, "Order", order);
        x.leaf(7, "PartitionID", order);
        x.leaf(7, "Format", format);
        x.leaf(7, "Label", label);
        if let Some(l) = letter {
            x.leaf(7, "Letter", l);
        }
        x.close(6, "ModifyPartition");
    }
    x.close(5, "ModifyPartitions");
    x.close(4, "Disk");
    x.close(3, "DiskConfiguration");
}

fn specialize(x: &mut Xml, a: &Answers) {
    x.open(1, "settings pass=\"specialize\"");
    x.locales("Microsoft-Windows-International-Core", &a.lang);
    x.component("Microsoft-Windows-Shell-Setup");
    x.leaf(3, "ComputerName", "TWIN");
    x.close(2, "component");
    x.component("Microsoft-Windows-Deployment");
    x.run_synchronous(3, SPECIALIZE);
    x.close(2, "component");
    x.close(1, "settings");
}

fn oobe(x: &mut Xml, a: &Answers) {
    x.open(1, "settings pass=\"oobeSystem\"");
    x.locales("Microsoft-Windows-International-Core", &a.lang);
    x.component("Microsoft-Windows-Shell-Setup");
    x.open(3, "AutoLogon");
    password(x, 4);
    x.leaf(4, "Enabled", "true");
    x.leaf(4, "LogonCount", "9999999");
    x.leaf(4, "Username", USER);
    x.close(3, "AutoLogon");
    x.open(3, "OOBE");
    for (name, value) in [
        ("HideEULAPage", "true"),
        ("HideOEMRegistrationScreen", "true"),
        ("HideOnlineAccountScreens", "true"),
        ("HideWirelessSetupInOOBE", "true"),
        ("NetworkLocation", "Home"),
        ("ProtectYourPC", "3"),
        ("SkipMachineOOBE", "true"),
        ("SkipUserOOBE", "true"),
    ] {
        x.leaf(4, name, value);
    }
    x.close(3, "OOBE");
    x.open(3, "UserAccounts");
    x.open(4, "LocalAccounts");
    x.open(5, "LocalAccount wcm:action=\"add\"");
    password(x, 6);
    x.leaf(6, "DisplayName", USER);
    x.leaf(6, "Group", "Administrators");
    x.leaf(6, "Name", USER);
    x.close(5, "LocalAccount");
    x.close(4, "LocalAccounts");
    x.close(3, "UserAccounts");
    x.open(3, "FirstLogonCommands");
    for (order, (command, what)) in (1..).zip(FIRST_LOGON) {
        x.open(4, "SynchronousCommand wcm:action=\"add\"");
        x.leaf(5, "Order", &order.to_string());
        x.leaf(5, "CommandLine", command);
        x.leaf(5, "Description", what);
        x.close(4, "SynchronousCommand");
    }
    x.close(3, "FirstLogonCommands");
    x.close(2, "component");
    x.close(1, "settings");
}

/// The user's password, in the clear: the contract names it (T60).
fn password(x: &mut Xml, depth: usize) {
    x.open(depth, "Password");
    x.leaf(depth + 1, "Value", USER);
    x.leaf(depth + 1, "PlainText", "true");
    x.close(depth, "Password");
}

#[cfg(test)]
#[path = "unattend_tests.rs"]
mod tests;
