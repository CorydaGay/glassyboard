use std::path::PathBuf;

pub const APO_CLSID_STR: &str = "{7E4A1C90-8B3F-4D2E-9F1A-3C5E7A9B1D42}";
const INSTALL_DLL_PATH: &str = r"C:\Program Files\GlassBoard\glassboard_apo.dll";

pub fn locate_built_apo_dll() -> Option<PathBuf> {
    let next = std::env::current_exe().ok()?.parent()?.join("glassboard_apo.dll");
    if next.is_file() { return Some(next); }
    let installed = PathBuf::from(INSTALL_DLL_PATH);
    if installed.is_file() { Some(installed) } else { None }
}

#[cfg(target_os = "windows")]
pub fn install_apo_on_microphone(target_mic_name: Option<&str>) -> Result<String, String> {
    let src_dll = locate_built_apo_dll().ok_or_else(|| {
        "Cannot find glassboard_apo.dll next to glassboard.exe. Keep both files in the same folder.".to_string()
    })?;
    let target_filter = target_mic_name.unwrap_or("").replace('\'', "''");
    let src_str = src_dll.to_string_lossy().replace('\'', "''");

    let ps_script = format!(
        r#"
$ErrorActionPreference = 'Stop'
$clsid = '{clsid}'
$srcDll = '{src}'
$dstDir = 'C:\Program Files\GlassBoard'
$dstDll = Join-Path $dstDir 'glassboard_apo.dll'
$shmDir = 'C:\ProgramData\GlassBoard'
$micMatch = '{mic}'

New-Item -ItemType Directory -Force -Path $dstDir | Out-Null
New-Item -ItemType Directory -Force -Path $shmDir | Out-Null
icacls $shmDir /grant '*S-1-5-32-545:(OI)(CI)M' /grant '*S-1-5-19:(OI)(CI)M' /Q | Out-Null

$audioKey = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Audio'
New-Item -Path $audioKey -Force | Out-Null
$existingBackup = (Get-ItemProperty -Path $audioKey -Name 'GlassBoardBackupProtectedAudioDG' -ErrorAction SilentlyContinue).GlassBoardBackupProtectedAudioDG
if ($null -eq $existingBackup) {{
    $curVal = (Get-ItemProperty -Path $audioKey -Name 'DisableProtectedAudioDG' -ErrorAction SilentlyContinue).DisableProtectedAudioDG
    if ($null -eq $curVal) {{ Set-ItemProperty -Path $audioKey -Name 'GlassBoardBackupProtectedAudioDG' -Value '__ABSENT__' }}
    else {{ Set-ItemProperty -Path $audioKey -Name 'GlassBoardBackupProtectedAudioDG' -Value "$curVal" }}
}}
New-ItemProperty -Path $audioKey -Name 'DisableProtectedAudioDG' -Value 1 -PropertyType DWord -Force | Out-Null

$comKey = "HKLM:\SOFTWARE\Classes\CLSID\$clsid"
New-Item -Path "$comKey\InprocServer32" -Force | Out-Null
Set-ItemProperty -Path $comKey -Name '(Default)' -Value 'GlassBoard Microphone Injector APO'
Set-ItemProperty -Path "$comKey\InprocServer32" -Name '(Default)' -Value $dstDll
Set-ItemProperty -Path "$comKey\InprocServer32" -Name 'ThreadingModel' -Value 'Both'

$apoReg = "HKLM:\SOFTWARE\Classes\AudioEngine\AudioProcessingObjects\$clsid"
New-Item -Path $apoReg -Force | Out-Null
Set-ItemProperty -Path $apoReg -Name 'FriendlyName' -Value 'GlassBoard Microphone Injector APO'
Set-ItemProperty -Path $apoReg -Name 'Copyright' -Value 'GlassBoard Local Audio'
New-ItemProperty -Path $apoReg -Name 'MajorVersion' -Value 1 -PropertyType DWord -Force | Out-Null
New-ItemProperty -Path $apoReg -Name 'MinorVersion' -Value 0 -PropertyType DWord -Force | Out-Null
New-ItemProperty -Path $apoReg -Name 'Flags' -Value 13 -PropertyType DWord -Force | Out-Null
New-ItemProperty -Path $apoReg -Name 'MinInputConnections' -Value 1 -PropertyType DWord -Force | Out-Null
New-ItemProperty -Path $apoReg -Name 'MaxInputConnections' -Value 1 -PropertyType DWord -Force | Out-Null
New-ItemProperty -Path $apoReg -Name 'MinOutputConnections' -Value 1 -PropertyType DWord -Force | Out-Null
New-ItemProperty -Path $apoReg -Name 'MaxOutputConnections' -Value 1 -PropertyType DWord -Force | Out-Null
New-ItemProperty -Path $apoReg -Name 'MaxInstances' -Value 16 -PropertyType DWord -Force | Out-Null
New-ItemProperty -Path $apoReg -Name 'NumAPOInterfaces' -Value 1 -PropertyType DWord -Force | Out-Null
Set-ItemProperty -Path $apoReg -Name 'APOInterface0' -Value '{{FD7F2B29-24D0-4b5c-B177-592C39F9CA10}}'

try {{
    Stop-Service -Name 'Audiosrv' -Force -ErrorAction SilentlyContinue
    Start-Sleep -Milliseconds 400
    Copy-Item -Path $srcDll -Destination $dstDll -Force

    $capRoot = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\Capture'
    $attached = 0
    Get-ChildItem $capRoot | ForEach-Object {{
        $state = (Get-ItemProperty -Path $_.PSPath -Name 'DeviceState' -ErrorAction SilentlyContinue).DeviceState
        if ($state -ne 1) {{ return }}
        $props = Get-ItemProperty -Path (Join-Path $_.PSPath 'Properties') -ErrorAction SilentlyContinue
        $friendly = $props.'{{a45c254e-df1c-4efd-8020-67d146a850e0}},2'
        $desc = $props.'{{b3f8fa53-0004-438e-9003-51a46e139bfc}},6'
        $fullName = "$friendly ($desc)"
        if ($micMatch -eq '' -or $fullName -like "*$micMatch*" -or $friendly -like "*$micMatch*") {{
            $fx = Join-Path $_.PSPath 'FxProperties'
            New-Item -Path $fx -Force | Out-Null
            Remove-ItemProperty -Path $fx -Name '{{1da5d803-d492-4edd-8c23-e0c0ffee7f0e}},5' -ErrorAction SilentlyContinue
            $curSfx = (Get-ItemProperty -Path $fx -Name '{{d04e05a6-594b-4fb6-a80d-01af5eed7d1d}},5' -ErrorAction SilentlyContinue).'{{d04e05a6-594b-4fb6-a80d-01af5eed7d1d}},5'
            if ($curSfx -and $curSfx -ne $clsid) {{ Set-ItemProperty -Path $fx -Name 'GlassBoardBackupSfx' -Value $curSfx }}
            Set-ItemProperty -Path $fx -Name '{{d04e05a6-594b-4fb6-a80d-01af5eed7d1d}},5' -Value $clsid
            $attached++
        }}
    }}
    if ($attached -eq 0) {{ throw 'No active capture microphone matched. Leave Target Microphone on All Active Microphones.' }}
}} finally {{
    Start-Service -Name 'Audiosrv' -ErrorAction SilentlyContinue
}}
"#,
        clsid = APO_CLSID_STR, src = src_str, mic = target_filter
    );

    run_elevated_powershell(&ps_script)?;
    Ok("Local APO installed and Windows Audio restarted. Open Discord or a game using your normal mic to activate!".into())
}

#[cfg(target_os = "windows")]
pub fn uninstall_apo_from_all_microphones() -> Result<String, String> {
    let ps_script = format!(
        r#"
$ErrorActionPreference = 'Stop'
$clsid = '{clsid}'
try {{
    Stop-Service -Name 'Audiosrv' -Force -ErrorAction SilentlyContinue
    Start-Sleep -Milliseconds 400
    $capRoot = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\Capture'
    Get-ChildItem $capRoot | ForEach-Object {{
        $fx = Join-Path $_.PSPath 'FxProperties'
        if (Test-Path $fx) {{
            $cur = (Get-ItemProperty -Path $fx -Name '{{d04e05a6-594b-4fb6-a80d-01af5eed7d1d}},5' -ErrorAction SilentlyContinue).'{{d04e05a6-594b-4fb6-a80d-01af5eed7d1d}},5'
            if ($cur -eq $clsid) {{
                $backup = (Get-ItemProperty -Path $fx -Name 'GlassBoardBackupSfx' -ErrorAction SilentlyContinue).GlassBoardBackupSfx
                if ($backup) {{
                    Set-ItemProperty -Path $fx -Name '{{d04e05a6-594b-4fb6-a80d-01af5eed7d1d}},5' -Value $backup
                    Remove-ItemProperty -Path $fx -Name 'GlassBoardBackupSfx' -ErrorAction SilentlyContinue
                }} else {{
                    Remove-ItemProperty -Path $fx -Name '{{d04e05a6-594b-4fb6-a80d-01af5eed7d1d}},5' -ErrorAction SilentlyContinue
                }}
            }}
        }}
    }}
    $audioKey = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Audio'
    $backupProt = (Get-ItemProperty -Path $audioKey -Name 'GlassBoardBackupProtectedAudioDG' -ErrorAction SilentlyContinue).GlassBoardBackupProtectedAudioDG
    if ($null -ne $backupProt) {{
        if ($backupProt -eq '__ABSENT__') {{ Remove-ItemProperty -Path $audioKey -Name 'DisableProtectedAudioDG' -ErrorAction SilentlyContinue }}
        else {{ New-ItemProperty -Path $audioKey -Name 'DisableProtectedAudioDG' -Value ([int]$backupProt) -PropertyType DWord -Force | Out-Null }}
        Remove-ItemProperty -Path $audioKey -Name 'GlassBoardBackupProtectedAudioDG' -ErrorAction SilentlyContinue
    }}
    Remove-Item -Path "HKLM:\SOFTWARE\Classes\CLSID\$clsid" -Recurse -Force -ErrorAction SilentlyContinue
    Remove-Item -Path "HKLM:\SOFTWARE\Classes\AudioEngine\AudioProcessingObjects\$clsid" -Recurse -Force -ErrorAction SilentlyContinue
    Remove-Item -Path 'C:\Program Files\GlassBoard' -Recurse -Force -ErrorAction SilentlyContinue
    Remove-Item -Path 'C:\ProgramData\GlassBoard' -Recurse -Force -ErrorAction SilentlyContinue
}} finally {{
    Start-Service -Name 'Audiosrv' -ErrorAction SilentlyContinue
}}
"#,
        clsid = APO_CLSID_STR
    );

    run_elevated_powershell(&ps_script)?;
    Ok("GlassBoard APO completely removed, audiodg protection restored, and original microphone settings recovered.".into())
}

#[cfg(target_os = "windows")]
fn run_elevated_powershell(script: &str) -> Result<(), String> {
    use std::process::Command;
    let tmp_ps1 = std::env::temp_dir().join("glassboard_apo_setup.ps1");
    let err_log = std::env::temp_dir().join("glassboard_apo_err.txt");
    let _ = std::fs::remove_file(&err_log);

    let wrapped = format!(
        "try {{\n{script}\nexit 0\n}} catch {{\n$_.Exception.Message | Out-File -FilePath '{}' -Encoding utf8\nexit 1\n}}",
        err_log.display()
    );
    std::fs::write(&tmp_ps1, wrapped).map_err(|e| format!("Failed to write setup script: {e}"))?;

    let launcher = format!(
        "$p = Start-Process powershell -Verb RunAs -Wait -PassThru -ArgumentList '-NoProfile -ExecutionPolicy Bypass -File \"{}\"'; exit $p.ExitCode",
        tmp_ps1.display()
    );
    let status = Command::new("powershell")
        .args(["-NoProfile", "-Command", &launcher])
        .status()
        .map_err(|e| format!("Failed to launch UAC prompt: {e}"))?;

    let err_detail = std::fs::read_to_string(&err_log).ok();
    let _ = std::fs::remove_file(&tmp_ps1);
    let _ = std::fs::remove_file(&err_log);

    if !status.success() {
        if let Some(msg) = err_detail.filter(|s| !s.trim().is_empty()) {
            return Err(msg.trim().to_string());
        }
        return Err("Administrator approval was cancelled or script failed.".into());
    }
    Ok(())
}

#[cfg(not(target_os = "windows"))]
pub fn install_apo_on_microphone(_: Option<&str>) -> Result<String, String> { Err("Windows 10/11 only.".into()) }
#[cfg(not(target_os = "windows"))]
pub fn uninstall_apo_from_all_microphones() -> Result<String, String> { Err("Windows 10/11 only.".into()) }
