//! The Bootable Diagnostic's boot files.
//!
//! A tiny Linux made of two files: the Debian kernel (downloaded once from Debian, checked by
//! SHA-256, not changed) and a start-up archive that sycrOS builds itself. The archive holds this
//! program as `/init` plus the few drivers needed to read disks, USB and the battery. No shell,
//! no other programs.

use crate::{engine, library, rawdisk, ui, update, Result};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub const KERNEL_VERSION: &str = "6.12.117+deb13-amd64";
const KERNEL_DEB: &str = "linux-image-6.12.117+deb13-amd64_6.12.117-1_amd64.deb";
/// The mirror first; the snapshot archive keeps the file for ever.
const KERNEL_URLS: [&str; 2] = [
    "http://deb.debian.org/debian/pool/main/l/linux-signed-amd64/linux-image-6.12.117+deb13-amd64_6.12.117-1_amd64.deb",
    "http://snapshot.debian.org/archive/debian/20261230T000000Z/pool/main/l/linux-signed-amd64/linux-image-6.12.117+deb13-amd64_6.12.117-1_amd64.deb",
];
const KERNEL_SHA256: &str = "ca712d36790184f6ac125ce2b20ea4e2202ae6bb7817b7de268f1f0115ccda73";

/// Drivers to load at start. What they need themselves is added automatically.
const DRIVERS: &[&str] = &[
    "ahci", "ata_piix", "ata_generic", "sd_mod", "nvme", "vmd", "xhci_pci", "ehci_pci", "ohci_pci", "uhci_hcd", "usbhid", "hid_generic",
    "usb_storage", "uas", "battery", "ac", "coretemp", "k10temp", "thermal", "mmc_block", "sdhci_pci", "i2c_hid_acpi", "intel_lpss_pci",
    "virtio_pci", "virtio_blk",
];

/// (driver name, file contents), in the order they are loaded.
type Drivers = Vec<(String, Vec<u8>)>;

/// Where the files go on the stick's ISO partition.
pub const STICK_FOLDER: &str = "sycrOS/diag";

// ---------------------------------------------------------------------------
// the start-up archive (cpio "newc", the format the Linux kernel unpacks)
// ---------------------------------------------------------------------------
pub enum Entry {
    Dir(String),
    File(String, Vec<u8>, u32),
    /// A character device: name, major, minor.
    Device(String, u32, u32),
}

pub fn cpio(entries: &[Entry]) -> Vec<u8> {
    fn pad(out: &mut Vec<u8>) {
        while out.len() % 4 != 0 {
            out.push(0);
        }
    }
    fn put(out: &mut Vec<u8>, ino: u32, name: &str, mode: u32, data: &[u8], dev: (u32, u32)) {
        let fields = [ino, mode, 0, 0, 1, 0, data.len() as u32, 0, 0, dev.0, dev.1, name.len() as u32 + 1, 0];
        out.extend_from_slice(b"070701");
        for f in fields {
            out.extend_from_slice(format!("{f:08X}").as_bytes());
        }
        out.extend_from_slice(name.as_bytes());
        out.push(0);
        pad(out);
        out.extend_from_slice(data);
        pad(out);
    }
    let mut out = vec![];
    for (i, e) in entries.iter().enumerate() {
        let ino = i as u32 + 1;
        match e {
            Entry::Dir(n) => put(&mut out, ino, n, 0o040755, &[], (0, 0)),
            Entry::File(n, data, mode) => put(&mut out, ino, n, 0o100000 | mode, data, (0, 0)),
            Entry::Device(n, major, minor) => put(&mut out, ino, n, 0o020600, &[], (*major, *minor)),
        }
    }
    put(&mut out, 0, "TRAILER!!!", 0, &[], (0, 0));
    out
}

fn start_archive(program: Vec<u8>, drivers: Vec<(String, Vec<u8>)>) -> Result<Vec<u8>> {
    let mut entries: Vec<Entry> = ["dev", "proc", "sys", "tmp", "modules"].iter().map(|d| Entry::Dir(d.to_string())).collect();
    // without a console device the kernel starts /init with no screen at all
    entries.push(Entry::Device("dev/console".into(), 5, 1));
    entries.push(Entry::File("init".into(), program, 0o755));
    for (i, (name, data)) in drivers.into_iter().enumerate() {
        // numbered: /init loads them in name order, and each one comes after what it needs
        entries.push(Entry::File(format!("modules/{i:03}-{name}.ko"), data, 0o644));
    }
    let mut gz = flate2::write::GzEncoder::new(vec![], flate2::Compression::default());
    gz.write_all(&cpio(&entries))?;
    Ok(gz.finish()?)
}

// ---------------------------------------------------------------------------
// the kernel package (.deb = an "ar" archive holding data.tar.xz)
// ---------------------------------------------------------------------------
fn ar_member<'a>(ar: &'a [u8], want: &str) -> Option<&'a [u8]> {
    let mut at = ar.strip_prefix(b"!<arch>\n").map(|_| 8)?;
    while at + 60 <= ar.len() {
        let head = &ar[at..at + 60];
        let name = String::from_utf8_lossy(&head[..16]).trim().trim_end_matches('/').to_string();
        let size: usize = String::from_utf8_lossy(&head[48..58]).trim().parse().ok()?;
        let body = ar.get(at + 60..(at + 60).checked_add(size)?)?;
        if name == want {
            return Some(body);
        }
        at += 60 + size + size % 2;
    }
    None
}

fn unxz(data: &[u8]) -> Result<Vec<u8>> {
    let mut out = vec![];
    lzma_rs::xz_decompress(&mut std::io::Cursor::new(data), &mut out).map_err(|e| format!("could not unpack: {e:?}"))?;
    Ok(out)
}

/// "nvme-core" and "nvme_core" are the same driver.
fn normal(name: &str) -> String {
    name.trim().replace('-', "_")
}

/// What a driver file says it needs (the `depends=` and `softdep=` notes inside it).
pub fn needs(module: &[u8]) -> Vec<String> {
    let mut out = vec![];
    for note in module.split(|b| *b == 0) {
        let Ok(text) = std::str::from_utf8(note) else { continue };
        if let Some(list) = text.strip_prefix("depends=") {
            out.extend(list.split(',').filter(|s| !s.is_empty()).map(normal));
        } else if let Some(list) = text.strip_prefix("softdep=") {
            out.extend(list.split_whitespace().filter(|s| !s.ends_with(':')).map(normal));
        }
    }
    out
}

/// The wanted drivers and everything they need, each one after what it needs.
pub fn load_order(wanted: &[&str], get: &mut dyn FnMut(&str) -> Result<Option<Vec<u8>>>) -> Result<Vec<(String, Vec<u8>)>> {
    fn visit(
        name: &str,
        get: &mut dyn FnMut(&str) -> Result<Option<Vec<u8>>>,
        seen: &mut HashSet<String>,
        out: &mut Vec<(String, Vec<u8>)>,
    ) -> Result<()> {
        if !seen.insert(name.to_string()) {
            return Ok(());
        }
        // not found = built into the kernel (or not there for this kernel)
        let Some(data) = get(name)? else { return Ok(()) };
        for need in needs(&data) {
            visit(&need, get, seen, out)?;
        }
        out.push((name.to_string(), data));
        Ok(())
    }
    let (mut seen, mut out) = (HashSet::new(), vec![]);
    for w in wanted {
        visit(&normal(w), get, &mut seen, &mut out)?;
    }
    Ok(out)
}

/// (kernel, drivers in load order) out of the Debian package.
fn unpack_kernel(deb: &[u8]) -> Result<(Vec<u8>, Drivers)> {
    let data = ar_member(deb, "data.tar.xz").ok_or("the kernel package is not what was expected")?;
    let tar_bytes = unxz(data)?;
    let mut kernel = None;
    let mut modules: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    for entry in tar::Archive::new(&tar_bytes[..]).entries()? {
        let mut entry = entry?;
        if !entry.header().entry_type().is_file() {
            continue;
        }
        let path = entry.path()?.to_string_lossy().into_owned();
        let file = path.rsplit('/').next().unwrap_or("").to_string();
        let wanted_module = file.strip_suffix(".ko.xz").map(normal);
        let is_kernel = file.starts_with("vmlinuz-") && path.contains("boot/");
        if wanted_module.is_none() && !is_kernel {
            continue;
        }
        let mut bytes = vec![];
        entry.read_to_end(&mut bytes)?;
        match wanted_module {
            Some(name) => {
                modules.insert(name, bytes);
            }
            None => kernel = Some(bytes),
        }
    }
    let drivers = load_order(DRIVERS, &mut |name| modules.get(name).map(|z| unxz(z)).transpose())?;
    Ok((kernel.ok_or("no kernel in the package")?, drivers))
}

fn download_kernel() -> Result<PathBuf> {
    let file = engine::cache_root().join(KERNEL_DEB);
    if file.is_file() && engine::sha256_file(&file)? == KERNEL_SHA256 {
        return Ok(file);
    }
    fs::create_dir_all(engine::cache_root())?;
    ui::say(format!("Downloading the Linux kernel from Debian ({KERNEL_VERSION}, about 105 MB, once) ..."));
    let tmp = file.with_extension("part");
    let quiet = ui::attached();
    let ok = KERNEL_URLS.iter().any(|url| {
        Command::new(if cfg!(windows) { "curl.exe" } else { "curl" })
            .args([if quiet { "-fsSL" } else { "-fL" }, "--retry", "2", "-o"])
            .arg(&tmp)
            .arg(url)
            .stdin(Stdio::null())
            .stdout(if quiet { Stdio::null() } else { Stdio::inherit() })
            .stderr(if quiet { Stdio::null() } else { Stdio::inherit() })
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    });
    if !ok {
        let _ = fs::remove_file(&tmp);
        return Err("Could not download the kernel. Check your internet connection and try again.".into());
    }
    if engine::sha256_file(&tmp)? != KERNEL_SHA256 {
        let _ = fs::remove_file(&tmp);
        return Err("The downloaded kernel does not match its checksum. Nothing was changed.".into());
    }
    fs::rename(&tmp, &file)?;
    Ok(file)
}

// ---------------------------------------------------------------------------
// the program that goes inside
// ---------------------------------------------------------------------------
/// A 64-bit Intel/AMD Linux program that needs no other files (no program loader).
pub fn is_static_linux_program(b: &[u8]) -> bool {
    let le = |o: usize, n: usize| -> Option<u64> { b.get(o..o + n).map(|s| s.iter().rev().fold(0u64, |v, x| v << 8 | *x as u64)) };
    if b.get(..5) != Some(b"\x7fELF\x02") || le(18, 2) != Some(62) {
        return false;
    }
    let (Some(table), Some(size), Some(count)) = (le(32, 8), le(54, 2), le(56, 2)) else { return false };
    // program header type 3 = "needs a program loader"
    (0..count).all(|i| le((table + i * size) as usize, 4).is_some_and(|t| t != 3))
}

/// The `sycros` to put on the stick: the given file, this program if it is the right kind,
/// or the matching one from the release (checked by its fingerprint).
fn program(given: Option<&str>) -> Result<Vec<u8>> {
    if let Some(p) = given {
        let bytes = fs::read(p).map_err(|e| format!("{p}: {e}"))?;
        if !is_static_linux_program(&bytes) {
            return Err(format!("{p} is not a self-contained 64-bit Linux program.").into());
        }
        return Ok(bytes);
    }
    let own = std::env::current_exe().ok().and_then(|p| fs::read(p).ok()).unwrap_or_default();
    if is_static_linux_program(&own) {
        return Ok(own);
    }
    let version = env!("CARGO_PKG_VERSION");
    ui::say(format!("Getting the Linux version of sycrOS {version} ..."));
    let dir = engine::cache_root().join(format!("program-{version}"));
    fs::create_dir_all(&dir)?;
    let file = update::fetch_checked(&format!("{}/download/v{version}", update::RELEASES), "sycros-linux-amd64", &dir)?;
    Ok(fs::read(file)?)
}

// ---------------------------------------------------------------------------
// putting it on a stick
// ---------------------------------------------------------------------------
/// Build the two boot files in a folder of the cache. Returns (kernel, start-up archive).
pub fn build(given_program: Option<&str>) -> Result<(PathBuf, PathBuf)> {
    let program = program(given_program)?;
    let deb = download_kernel()?;
    ui::say("Building the diagnostic's boot files (takes a moment) ...");
    let (kernel, drivers) = unpack_kernel(&fs::read(deb)?)?;
    let dir = engine::cache_root().join("diag");
    fs::create_dir_all(&dir)?;
    let (k, i) = (dir.join("vmlinuz"), dir.join("initrd.gz"));
    fs::write(&k, kernel)?;
    fs::write(&i, start_archive(program, drivers)?)?;
    Ok((k, i))
}

/// Copy the boot files to the stick's ISO partition, check them, and add the boot menu entry.
pub fn install(root: &Path, kernel: &Path, initrd: &Path) -> Result<()> {
    library::ensure_layout(root)?;
    let folder = root.join(STICK_FOLDER);
    fs::create_dir_all(&folder)?;
    // keep the boot program from listing these as files to start on their own
    fs::write(folder.join(".ventoyignore"), b"")?;
    for (src, name) in [(kernel, "vmlinuz"), (initrd, "initrd.gz")] {
        let dest = folder.join(name);
        fs::copy(src, &dest).map_err(|e| format!("could not copy to the stick (is it full?): {e}"))?;
        fs::File::open(&dest)?.sync_all().ok();
        rawdisk::verify_files(src, &dest, "checking copy")?;
    }
    library::write_diag_menu(root)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_archive_has_the_console_the_program_and_drivers_in_order() {
        let gz = start_archive(b"PROGRAM".to_vec(), vec![("core".into(), b"a".to_vec()), ("disk".into(), b"bb".to_vec())]).unwrap();
        let mut raw = vec![];
        flate2::read::GzDecoder::new(&gz[..]).read_to_end(&mut raw).unwrap();
        assert_eq!(&raw[..6], b"070701");
        assert_eq!(raw.len() % 4, 0);
        let text = String::from_utf8_lossy(&raw);
        let at = |n: &str| text.find(n).unwrap_or_else(|| panic!("{n} missing"));
        assert!(at("dev/console") < at("init\0"));
        assert!(at("modules/000-core.ko") < at("modules/001-disk.ko"));
        assert!(at("TRAILER!!!") > at("modules/001-disk.ko"));
        // the console is a character device with numbers 5,1: mode, then devmajor/devminor
        let head = &text[at("dev/console") - 110..at("dev/console")];
        assert_eq!(&head[14..22], "00002180");
        assert_eq!(&head[78..94], "0000000500000001");
    }

    #[test]
    fn drivers_load_after_what_they_need() {
        let module = |notes: &str| [b"\x7fELF..\0".as_slice(), notes.replace(';', "\0").as_bytes(), b"\0"].concat();
        let mut get = |name: &str| -> Result<Option<Vec<u8>>> {
            Ok(match name {
                "nvme" => Some(module("depends=nvme-core")),
                "nvme_core" => Some(module("depends=;softdep=pre: crc_mod post: built_in")),
                "crc_mod" => Some(module("depends=")),
                _ => None,
            })
        };
        let names: Vec<String> = load_order(&["nvme", "nvme-core", "not_there"], &mut get).unwrap().into_iter().map(|m| m.0).collect();
        assert_eq!(names, ["crc_mod", "nvme_core", "nvme"]);
    }

    #[test]
    fn reads_the_ar_package_format() {
        let member = |name: &str, body: &[u8]| {
            let mut m = format!("{name:<16}{:<12}{:<6}{:<6}{:<8}{:<10}`\n", 0, 0, 0, 100644, body.len()).into_bytes();
            m.extend_from_slice(body);
            if body.len() % 2 == 1 {
                m.push(b'\n');
            }
            m
        };
        let ar = [b"!<arch>\n".to_vec(), member("debian-binary", b"2.0"), member("data.tar.xz", b"DATA")].concat();
        assert_eq!(ar_member(&ar, "data.tar.xz"), Some(&b"DATA"[..]));
        assert_eq!(ar_member(&ar, "missing"), None);
        assert_eq!(ar_member(b"not an archive", "data.tar.xz"), None);
    }

    #[test]
    fn only_a_self_contained_linux_program_may_go_inside() {
        let elf = |machine: u16, header_type: u32| {
            let mut b = vec![0u8; 128];
            b[..5].copy_from_slice(b"\x7fELF\x02");
            b[18..20].copy_from_slice(&machine.to_le_bytes());
            b[32..40].copy_from_slice(&64u64.to_le_bytes());
            b[54..56].copy_from_slice(&56u16.to_le_bytes());
            b[56..58].copy_from_slice(&1u16.to_le_bytes());
            b[64..68].copy_from_slice(&header_type.to_le_bytes());
            b
        };
        assert!(is_static_linux_program(&elf(62, 1)));
        assert!(!is_static_linux_program(&elf(62, 3)), "needs a program loader");
        assert!(!is_static_linux_program(&elf(183, 1)), "ARM program");
        assert!(!is_static_linux_program(b"MZ windows"));
    }
}
