use crate::system::{ensure_parent_dir, Paths, ProbeResult, ServiceState, SystemProfile};
use anyhow::{Context, Result};
use clap::{Args, Parser, Subcommand};
use std::{
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
};

#[derive(Debug, Parser)]
#[command(
    author,
    version,
    about = "Rust helper for the STORM 450r NVIDIA suspend/resume workaround"
)]
pub struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    Status(PathArgs),
    Apply(ApplyArgs),
    Install(InstallArgs),
    PrintFiles(PathArgs),
}

#[derive(Debug, Clone, Args)]
struct PathArgs {
    #[arg(long, default_value = "/")]
    root: PathBuf,
}

#[derive(Debug, Clone, Args)]
struct ApplyArgs {
    #[command(flatten)]
    paths: PathArgs,
    #[arg(long)]
    dry_run: bool,
}

#[derive(Debug, Clone, Args)]
struct InstallArgs {
    #[command(flatten)]
    paths: PathArgs,
}

pub fn run(cli: Cli) -> Result<()> {
    match cli.command {
        Command::Status(args) => status(args.paths()),
        Command::Apply(args) => apply(args.paths.paths(), args.dry_run),
        Command::Install(args) => install(args.paths.paths()),
        Command::PrintFiles(args) => print_files(args.paths()),
    }
}

impl PathArgs {
    fn paths(&self) -> Paths {
        Paths::new(self.root.clone())
    }
}

fn status(paths: Paths) -> Result<()> {
    let profile = SystemProfile::from_paths(&paths)?;
    let report = ProbeResult::collect(&profile, &paths)?;
    println!("{}", render_status(&report));
    Ok(())
}

fn apply(paths: Paths, dry_run: bool) -> Result<()> {
    let profile = SystemProfile::from_paths(&paths)?;
    profile.ensure_supported()?;

    let modprobe_contents = profile.recommended_modprobe_config();

    if dry_run {
        println!(
            "Would write {}:\n{}",
            paths.modprobe_file().display(),
            modprobe_contents
        );
        return Ok(());
    }

    write_text(&paths.modprobe_file(), &modprobe_contents)?;

    println!(
        "Applied workaround files under {}.\nNext steps:\n  1. sudo systemctl enable nvidia-suspend.service nvidia-resume.service nvidia-hibernate.service\n  2. Rebuild initramfs if your distro requires it\n  3. Reboot before validating suspend/resume",
        paths.root.display()
    );

    Ok(())
}

fn install(paths: Paths) -> Result<()> {
    apply(paths.clone(), false)?;
    Ok(())
}

fn print_files(paths: Paths) -> Result<()> {
    let profile = SystemProfile::from_paths(&paths)?;
    profile.ensure_supported()?;

    println!("== {} ==", paths.modprobe_file().display());
    println!("{}", profile.recommended_modprobe_config());

    Ok(())
}

fn write_text(path: &Path, contents: &str) -> Result<()> {
    ensure_parent_dir(path)?;
    fs::write(path, contents).with_context(|| format!("failed to write {}", path.display()))
}

fn render_status(report: &ProbeResult) -> String {
    let mut out = String::new();

    let _ = writeln!(
        out,
        "Model: {} {}",
        report.profile.vendor, report.profile.product_name
    );
    let _ = writeln!(out, "Version: {}", report.profile.product_version);
    let _ = writeln!(out, "Sleep mode: {}", report.profile.mem_sleep);
    let _ = writeln!(out, "GPU: {}", report.profile.gpu_summary());
    let _ = writeln!(
        out,
        "Supported profile: {}",
        yes_no(report.profile.is_supported())
    );
    let _ = writeln!(
        out,
        "Recommended NVIDIA option: {}",
        report.profile.recommended_choice().label()
    );
    let _ = writeln!(
        out,
        "Modprobe file up to date: {}",
        yes_no(report.modprobe_matches)
    );
    let _ = writeln!(
        out,
        "nvidia-suspend.service present: {}",
        yes_no(matches!(report.nvidia_suspend, ServiceState::Present))
    );
    let _ = writeln!(
        out,
        "nvidia-resume.service present: {}",
        yes_no(matches!(report.nvidia_resume, ServiceState::Present))
    );
    let _ = writeln!(
        out,
        "nvidia-hibernate.service present: {}",
        yes_no(matches!(report.nvidia_hibernate, ServiceState::Present))
    );
    let _ = writeln!(
        out,
        "logind IdleAction: {}",
        configured_value(report.logind.idle_action.as_deref())
    );
    let _ = writeln!(
        out,
        "logind IdleActionSec: {}",
        configured_value(report.logind.idle_action_sec.as_deref())
    );
    let _ = writeln!(
        out,
        "logind HandleLidSwitch: {}",
        configured_value(report.logind.handle_lid_switch.as_deref())
    );
    let _ = writeln!(
        out,
        "logind HandleLidSwitchExternalPower: {}",
        configured_value(report.logind.handle_lid_switch_external_power.as_deref())
    );

    if idle_and_lid_paths_differ(report) {
        let _ = writeln!(
            out,
            "\nDiagnostic hint: lid-close and idle-triggered suspend may follow different policy paths."
        );
        let _ = writeln!(
            out,
            "If lid suspend resumes cleanly but idle suspend does not, compare KDE PowerDevil idle actions with the logind values above."
        );
    }

    if !report.profile.is_supported() {
        let _ = writeln!(
            out,
            "\nThis tool is intentionally conservative and only auto-applies on Avell STORM 450r profiles."
        );
    }

    out
}

fn yes_no(value: bool) -> &'static str {
    if value {
        "yes"
    } else {
        "no"
    }
}

fn configured_value(value: Option<&str>) -> &str {
    value.unwrap_or("default/unset")
}

fn idle_and_lid_paths_differ(report: &ProbeResult) -> bool {
    report.logind.idle_action.is_some() || report.logind.handle_lid_switch.is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::{GpuInfo, ModprobeChoice};

    #[test]
    fn s0ix_profile_uses_s0ix_option() {
        let profile = SystemProfile {
            vendor: "Avell".into(),
            product_name: "450r".into(),
            product_version: "Standard".into(),
            mem_sleep: "[s2idle]".into(),
            gpus: vec![GpuInfo::new(
                "01:00.0".into(),
                "NVIDIA".into(),
                "RTX 4050".into(),
            )],
        };

        assert!(matches!(profile.recommended_choice(), ModprobeChoice::S0ix));
    }

    #[test]
    fn status_renders_supported_profile() {
        let report = ProbeResult {
            profile: SystemProfile {
                vendor: "Avell".into(),
                product_name: "450r".into(),
                product_version: "Standard".into(),
                mem_sleep: "[s2idle]".into(),
                gpus: vec![GpuInfo::new(
                    "01:00.0".into(),
                    "NVIDIA".into(),
                    "RTX 4050".into(),
                )],
            },
            modprobe_matches: true,
            nvidia_suspend: ServiceState::Present,
            nvidia_resume: ServiceState::Present,
            nvidia_hibernate: ServiceState::Present,
            logind: Default::default(),
        };

        let rendered = render_status(&report);
        assert!(rendered.contains("Supported profile: yes"));
    }
}
