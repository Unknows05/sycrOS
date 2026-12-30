//! sycros command line. With no arguments it opens the full-screen app (tui.rs),
//! or the simple menu (menu.rs) with --simple or in a very small or basic terminal.

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod diag;
mod menu;
mod tui;

use clap::{Parser, Subcommand};
use std::io::{self, BufRead, Write};
use std::path::Path;
use sycros::library::{self, OsKind};
use sycros::rawdisk::human;
use sycros::{diagimg, engine, hosts, layout, macimg, sysinfo, ui, update, Result};

const EXAMPLES: &str = "\
examples:
  sycros disks                                  show USB disks
  sycros init /dev/sdb --mac-space 32G          prepare a USB stick (ERASES IT)
  sycros add /dev/sdb Win11.iso ubuntu.iso      copy ISOs (sorted into Windows/Linux/Tools)
  sycros add /dev/sdb macOS_Sonoma.dmg.img      write a macOS slot (Mac boot menu)
  sycros status /dev/sdb --files
  sycros remove /dev/sdb --slot 3               delete a macOS slot
  sycros eject /dev/sdb                         safely remove the stick
  sycros format /dev/sdc --label Storage        make a disk/SSD exFAT: Mac, Windows, Linux (ERASES IT)
  sycros upgrade /dev/sdb                       newest boot files on an old stick (files stay)
  sycros update                                 update sycrOS to the newest version
  sycros inspect Tahoe.iso                      what sycrOS sees inside a file
  sycros check                                  battery health, parts and disk health of this computer
  sycros diagnostic /dev/sdb                    put the Bootable Diagnostic on a stick (F6 menu)
  sycros init stick.img --size 16G --mac-space 8G   build an image to flash later

disk names:  Linux /dev/sdb   macOS /dev/disk4   Windows 2 (disk number)";

#[derive(Parser)]
#[command(name = "sycros", version = concat!(env!("CARGO_PKG_VERSION"), ""),
          about = "sycrOS - one USB for Windows, Linux and macOS installers.", after_help = EXAMPLES)]
struct Cli {
    /// With no command: use the simple menu instead of the full-screen app
    #[arg(long)]
    simple: bool,
    /// No command = the full-screen app
    #[command(subcommand)]
    cmd: Option<Cmd>,
}

#[derive(Subcommand)]
pub(crate) enum Cmd {
    /// List disks
    Disks,
    /// Download / check the boot files
    Engine {
        /// Download again
        #[arg(long)]
        refresh: bool,
        /// Use a boot files archive you downloaded yourself (offline, see README)
        #[arg(long)]
        tarball: Option<String>,
    },
    /// Prepare a disk or image (ERASES it)
    Init {
        disk: String,
        /// Space kept for macOS slots, e.g. 32G (default 0 = no macOS)
        #[arg(long, value_parser = parse_size, default_value = "0")]
        mac_space: u64,
        /// Create a new image file of this size, e.g. 16G
        #[arg(long, value_parser = parse_size)]
        size: Option<u64>,
        /// Name of the ISO partition (1-11 characters)
        #[arg(long, default_value = "sycrOS")]
        label: String,
        /// Do not ask for confirmation
        #[arg(long)]
        yes: bool,
        /// Allow an internal disk, or one that seems to hold a computer's system
        #[arg(long)]
        internal: bool,
    },
    /// Add ISO/WIM/IMG/VHD files or macOS DMG/ISO images
    Add {
        disk: String,
        #[arg(required = true)]
        files: Vec<String>,
        /// Force the OS folder (or mac = macOS slot)
        #[arg(long = "os", value_enum)]
        os_kind: Option<OsKind>,
        /// Name for the macOS slot (default: volume name)
        #[arg(long)]
        name: Option<String>,
        /// Folder for temporary files when unpacking .dmg
        #[arg(long)]
        workdir: Option<String>,
        /// Allow an internal disk, or one that seems to hold a computer's system
        #[arg(long)]
        internal: bool,
    },
    /// Remove a macOS slot or a file
    Remove {
        disk: String,
        /// macOS slot partition number (see status)
        #[arg(long)]
        slot: Option<usize>,
        /// File path on the disk, e.g. Linux/ubuntu.iso
        #[arg(long)]
        file: Option<String>,
        /// Allow an internal disk, or one that seems to hold a computer's system
        #[arg(long)]
        internal: bool,
    },
    /// Format a whole disk or SSD as exFAT, so Mac, Windows and Linux can all use it (ERASES it)
    Format {
        disk: String,
        /// Name of the disk (1-11 characters)
        #[arg(long, default_value = "Storage")]
        label: String,
        /// Create a new image file of this size instead, e.g. 4G
        #[arg(long, value_parser = parse_size)]
        size: Option<u64>,
        /// Do not ask for confirmation
        #[arg(long)]
        yes: bool,
        /// Allow an internal disk, or one that seems to hold a computer's system
        #[arg(long)]
        internal: bool,
    },
    /// Safely remove a stick: finish writing, then it can be unplugged
    Eject {
        disk: String,
        /// Allow an internal disk, or one that seems to hold a computer's system
        #[arg(long)]
        internal: bool,
    },
    /// Put the newest boot files on a stick you already made (your files stay)
    Upgrade {
        disk: String,
        /// Do not ask for confirmation
        #[arg(long)]
        yes: bool,
        /// Allow an internal disk, or one that seems to hold a computer's system
        #[arg(long)]
        internal: bool,
    },
    /// Show what is on a sycrOS disk
    Status {
        disk: String,
        /// Also list ISO files (mounts the disk)
        #[arg(long)]
        files: bool,
    },
    /// Update sycrOS to the newest version (connects to GitHub)
    Update,
    /// Show battery health, parts and disk health of this computer (writes nothing)
    Check,
    /// Put the Bootable Diagnostic on a sycrOS stick: check a PC by starting it from the stick
    Diagnostic {
        disk: String,
        /// Use this Linux sycros program inside (default: this one, or the released one)
        #[arg(long)]
        program: Option<String>,
        /// Allow an internal disk, or one that seems to hold a computer's system
        #[arg(long)]
        internal: bool,
    },
    /// The diagnostic screen inside a running system (for testing)
    #[command(hide = true)]
    Diag {
        /// Only build the boot files and say where they are (for automatic tests)
        #[arg(long)]
        build: bool,
    },
    /// Show how sycrOS would use a file (writes nothing)
    Inspect {
        #[arg(required = true)]
        files: Vec<String>,
        #[arg(long)]
        workdir: Option<String>,
    },
}

pub(crate) fn parse_size(text: &str) -> std::result::Result<u64, String> {
    let t = text.trim().to_uppercase();
    let t = t.trim_end_matches("IB").trim_end_matches('B');
    let (num, unit) = match t.char_indices().find(|(_, c)| c.is_ascii_alphabetic()) {
        Some((i, _)) => (&t[..i], &t[i..]),
        None => (t, "G"), // plain number = GB
    };
    let mult: u64 = match unit {
        "K" => 1 << 10,
        "M" => 1 << 20,
        "G" => 1 << 30,
        "T" => 1 << 40,
        _ => return Err(format!("bad size: {text} (use e.g. 32G or 500M)")),
    };
    let v: f64 = num.trim().parse().map_err(|_| format!("bad size: {text} (use e.g. 32G or 500M)"))?;
    Ok((v * mult as f64) as u64)
}

/// A disk name that every system accepts: 1 to 11 characters, none of the ones Windows forbids.
pub(crate) fn check_label(label: &str) -> Result<()> {
    let n = label.chars().count();
    if n == 0 || n > 11 || label.chars().any(|c| c.is_control() || "\\/:*?\"<>|'".contains(c)) {
        return Err("The name must be 1 to 11 characters, without  \\ / : * ? \" < > | '".into());
    }
    Ok(())
}

/// Safety checks first (wrong disk?), then admin rights.
fn need_admin(disk: &str, internal: bool) -> Result<()> {
    if layout::is_image_target(disk) {
        return Ok(());
    }
    layout::check_disk(disk, true, internal)?;
    if hosts::is_admin() {
        return Ok(());
    }
    let how = if hosts::IS_WIN { "run the terminal as Administrator" } else { "use sudo" };
    Err(format!("Writing to a disk needs admin rights - {how}.").into())
}

/// Ask the user to type "ERASE <disk>": harder to do by mistake than a plain YES.
fn confirm_erase(text: &str, id: &str, yes: bool) -> Result<()> {
    if yes {
        return Ok(());
    }
    let words = hosts::erase_words(id);
    println!("{text}");
    print!("Check this is the right one, then type {words} : ");
    io::stdout().flush()?;
    let mut line = String::new();
    io::stdin().lock().read_line(&mut line)?;
    if line.trim() != words {
        return Err("Cancelled. Nothing was changed.".into());
    }
    Ok(())
}

fn confirm(text: &str, yes: bool) -> Result<()> {
    if yes {
        return Ok(());
    }
    println!("{text}");
    print!("Type YES to continue: ");
    io::stdout().flush()?;
    let mut line = String::new();
    io::stdin().lock().read_line(&mut line)?;
    if line.trim() != "YES" {
        return Err("Cancelled.".into());
    }
    Ok(())
}

pub(crate) fn run_cmd(cmd: Cmd) -> Result<()> {
    match cmd {
        Cmd::Disks => {
            let kind_of = |d: &hosts::DiskInfo| if d.system { "SYSTEM" } else if d.removable { "usb/sd" } else { "internal" };
            if ui::attached() {
                // the full-screen panel is narrow: one short block per disk
                for d in hosts::list_disks()? {
                    ui::say(format!("{}  {}  {}", d.id, human(d.size), kind_of(&d)));
                    ui::say(format!("   {}", if d.model.is_empty() { "-" } else { &d.model }));
                    ui::say(format!("   {}", hosts::describe(&d.parts)));
                }
                ui::say("SYSTEM disks are always refused. Internal disks, and disks that seem to hold a system, are not offered.");
            } else {
                ui::say(format!("{:<16}{:>10}  {:<10} {:<28} ON IT NOW", "DISK", "SIZE", "TYPE", "MODEL"));
                for d in hosts::list_disks()? {
                    ui::say(format!("{:<16}{:>10}  {:<10} {:<28} {}", d.id, human(d.size), kind_of(&d), d.model, hosts::describe(&d.parts)));
                }
                ui::say("\nOnly use a usb/sd disk. USB SSDs look like sticks too, so check the model and what is on it.");
                ui::say("sycrOS refuses SYSTEM disks, and asks for --internal on internal disks and disks that seem to hold a system.");
            }
        }

        Cmd::Engine { refresh, tarball } => {
            let e = engine::get_engine(refresh, tarball.as_deref(), false)?;
            ui::say(format!("Boot files {}: {}", e.version(), e.folder.display()));
        }

        Cmd::Init { disk, mac_space, size, label, yes, internal } => {
            check_label(&label)?;
            need_admin(&disk, internal)?;
            let eng = engine::get_engine(false, None, false)?;
            if size.is_some() && Path::new(&disk).exists() {
                confirm(&format!("{disk} exists and will be replaced."), yes)?;
            }
            let mut d = layout::Disk::open(&disk, size, true, internal)?;
            // Too much macOS space for this disk: say so before anything is erased.
            let (iso, mac) = layout::split(d.raw.sectors(), mac_space)?;
            ui::say(format!("Sizes: ISO files {}, macOS {}", human(iso), human(mac)));
            if let Some(info) = &d.info {
                confirm_erase(
                    &format!(
                        "\nALL DATA on {} ({}, {}) will be ERASED.\nNow on it: {}",
                        d.name,
                        human(d.raw.size),
                        info.model,
                        hosts::describe(&info.parts)
                    ),
                    &info.id,
                    yes,
                )?;
            } else if size.is_none() {
                // an existing file: `init Win11.iso` must not silently destroy the ISO
                confirm_erase(&format!("\nThe file {disk} ({}) will be OVERWRITTEN.", human(d.raw.size)), "file", yes)?;
            }
            layout::init(&mut d, &eng, mac_space, &label, true)?;
            let root = layout::refresh_menus(&mut d)?;
            ui::say(format!("\nDone. {} is a sycrOS disk.", d.name));
            if let Some(r) = root {
                ui::say(format!("ISO files go in: {}  (folders Windows / Linux / Tools)", r.display()));
            }
            ui::say("Next: sycros add <disk> <file.iso|file.dmg> ...");
        }

        Cmd::Format { disk, label, size, yes, internal } => {
            check_label(&label)?;
            need_admin(&disk, internal)?;
            // The boot files' formatter is only needed on a Linux computer that has no mkfs.exfat.
            let eng = if hosts::exfat_tool_missing() { Some(engine::get_engine(false, None, false)?) } else { None };
            if size.is_some() && Path::new(&disk).exists() {
                confirm(&format!("{disk} exists and will be replaced."), yes)?;
            }
            let mut d = layout::Disk::open(&disk, size, true, internal)?;
            if let Some(info) = &d.info {
                confirm_erase(
                    &format!(
                        "\nALL DATA on {} ({}, {}) will be ERASED.\nNow on it: {}\nIt becomes ONE exFAT disk named {label}.",
                        d.name,
                        human(d.raw.size),
                        info.model,
                        hosts::describe(&info.parts)
                    ),
                    &info.id,
                    yes,
                )?;
            } else if size.is_none() {
                confirm_erase(&format!("\nThe file {disk} ({}) will be OVERWRITTEN.", human(d.raw.size)), "file", yes)?;
            }
            layout::format_exfat_disk(&mut d, eng.as_ref(), &label, true)?;
            ui::say(format!("\nDone. {} is now one exFAT disk named {label}.", d.name));
            ui::say("Mac, Windows and Linux can all open it, and files can be bigger than 4 GB.");
            if !d.is_image {
                ui::say(format!("Before unplugging it, use: sycros eject {disk}"));
            }
        }

        Cmd::Diagnostic { disk, program, internal } => {
            need_admin(&disk, internal)?;
            let mut d = layout::Disk::open(&disk, None, true, internal)?;
            layout::check_layout(&d.read_gpt()?)?; // before any download: it must be a sycrOS stick
            let (kernel, initrd) = diagimg::build(program.as_deref())?;
            let root = d.data_folder().ok_or("Could not mount the ISO partition.")?;
            diagimg::install(&root, &kernel, &initrd)?;
            ui::say("\nDone. The Bootable Diagnostic is on the stick.");
            ui::say("To use it: start a PC from the stick, press F6 in the sycrOS menu, choose");
            ui::say("'sycrOS Bootable Diagnostic'. If it does not start, turn Secure Boot off.");
            ui::say("(With no ISO files the menu says 'Press enter to reboot': press F6 instead.)");
            if !d.is_image {
                ui::say(format!("Before unplugging the stick, use: sycros eject {disk}"));
            }
        }

        Cmd::Diag { build: true } => {
            let (kernel, initrd) = diagimg::build(None)?;
            ui::say(format!("{}\n{}", kernel.display(), initrd.display()));
        }

        Cmd::Diag { build: false } => {
            diag::screen(false)?;
        }

        Cmd::Add { disk, files, os_kind, name, workdir, internal } => {
            need_admin(&disk, internal)?;
            for f in &files {
                if !Path::new(f).is_file() {
                    return Err(format!("{f}: file not found").into());
                }
            }
            let mut d = layout::Disk::open(&disk, None, true, internal)?;
            layout::check_layout(&d.read_gpt()?)?;
            let mut isos = vec![];
            let mut changed_mac = false;
            for f in &files {
                let kind = os_kind.unwrap_or_else(|| if macimg::looks_like_mac(f) { OsKind::Mac } else { library::classify(f) });
                if kind == OsKind::Mac {
                    layout::add_mac(&mut d, f, name.as_deref(), workdir.as_deref(), true)?;
                    changed_mac = true;
                } else {
                    isos.push((f.clone(), kind));
                }
            }
            if !isos.is_empty() || changed_mac {
                let root = layout::refresh_menus(&mut d)?;
                if !isos.is_empty() {
                    let root = root.ok_or(
                        "Could not mount the ISO partition. Plug the disk in and run 'add' again, \
                         or copy the files into the Windows/Linux/Tools folders yourself.",
                    )?;
                    for (f, kind) in isos {
                        let dest = library::copy_file(&f, &root, kind)?;
                        let size = std::fs::metadata(&dest)?.len();
                        ui::say(format!(
                            "  {} -> {}/  ({})",
                            Path::new(&f).file_name().unwrap_or_default().to_string_lossy(),
                            kind.folder(),
                            human(size)
                        ));
                    }
                }
            }
            if d.is_image {
                ui::say("Done.");
            } else {
                ui::say(format!("Done. Before unplugging the stick, use: sycros eject {disk}"));
            }
        }

        Cmd::Remove { disk, slot, file, internal } => {
            need_admin(&disk, internal)?;
            if slot.is_none() && file.is_none() {
                return Err("say what to remove: --slot N or --file Folder/name.iso".into());
            }
            let mut d = layout::Disk::open(&disk, None, true, internal)?;
            if let Some(n) = slot {
                layout::remove_mac(&mut d, n, true)?;
                layout::refresh_menus(&mut d)?;
            }
            if let Some(f) = file {
                if !library::is_inside_disk(&f) {
                    return Err("give a path inside the disk, like Linux/ubuntu.iso (not a full path, and no ..)".into());
                }
                let root = d.data_folder().ok_or("Could not mount the ISO partition.")?;
                let p = root.join(&f);
                if !p.is_file() {
                    return Err(format!("{f} not found on the disk (see: sycros status --files)").into());
                }
                std::fs::remove_file(&p)?;
                ui::say(format!("Removed {f}"));
            }
        }

        Cmd::Eject { disk, internal } => {
            if layout::is_image_target(&disk) {
                return Err("This is an image file, not a stick: nothing to remove.".into());
            }
            need_admin(&disk, internal)?;
            let info = hosts::find_disk(&disk)?;
            ui::say(format!("Finishing writes to {} ...", info.id));
            hosts::eject_disk(&info)?;
            ui::say("Done. It is now safe to unplug the stick.");
        }

        Cmd::Upgrade { disk, yes, internal } => {
            need_admin(&disk, internal)?;
            let eng = engine::get_engine(false, None, false)?;
            let mut d = layout::Disk::open(&disk, None, true, internal)?;
            layout::check_layout(&d.read_gpt()?)?;
            confirm(
                &format!(
                    "{} will get the boot files of this version ({}). Your ISO files and macOS sections are not touched.\nDo not unplug the stick until it says Done.",
                    d.name,
                    eng.version()
                ),
                yes,
            )?;
            layout::upgrade(&mut d, &eng, true)?;
            ui::say(if d.is_image { "Done.".to_string() } else { format!("Done. Before unplugging the stick, use: sycros eject {disk}") });
        }

        Cmd::Update => update::update()?,

        Cmd::Check => {
            ui::say("Looking at this computer ...");
            ui::say(sysinfo::render(&sysinfo::collect()).join("\n"));
        }

        Cmd::Status { disk, files } => {
            let mut d = layout::Disk::open(&disk, None, false, true)?;
            layout::status(&mut d)?;
            if files {
                if let Some(root) = d.data_folder() {
                    ui::say("\nfiles:");
                    for (folder, name, size) in library::list_files(&root) {
                        ui::say(format!("  {folder:<8} {name}  ({})", human(size)));
                    }
                }
            }
        }

        Cmd::Inspect { files, workdir } => {
            for f in files {
                ui::say(format!("{f}:"));
                if macimg::looks_like_mac(&f) {
                    let v = macimg::find_volume(&f, workdir.as_deref())?;
                    ui::say(format!(
                        "  macOS image -> macOS slot. {} volume '{}', {}, type: {}",
                        v.fs.label(),
                        v.label,
                        human(v.length),
                        v.kind().label()
                    ));
                    let more = if v.kind() == macimg::Kind::Recovery { "" } else { " + Apple silicon (if it is a full installer)" };
                    ui::say(format!("  boots on: Intel Macs{more}"));
                } else {
                    let k = library::classify(&f);
                    let lbl = library::iso_label(&f);
                    let extra = if lbl.is_empty() { String::new() } else { format!("  (label: {lbl})") };
                    ui::say(format!("  {:?} image -> {}/ folder{extra}", k, k.folder()));
                }
            }
        }
    }
    Ok(())
}

fn main() {
    // Started by the Linux kernel as /init: this is the Bootable Diagnostic.
    #[cfg(target_os = "linux")]
    if std::process::id() == 1 && std::env::args().next().is_some_and(|a| a == "/init") {
        diag::init();
    }
    let cli = Cli::parse();
    update::cleanup();
    let result = match cli.cmd {
        Some(cmd) => run_cmd(cmd),
        None if !cli.simple && tui::usable() => tui::run(),
        None => menu::run(),
    };
    if let Err(e) = result {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}
