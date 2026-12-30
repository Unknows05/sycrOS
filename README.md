# sycrOS

One USB stick for **Windows, Linux and macOS** installers.

- Copy Windows / Linux ISO files onto the stick, then pick one from a boot menu.
- Add macOS **.dmg** or **.iso** images (installer or Recovery). Each one gets its own
  section on the stick and shows up in the Mac's own boot menu (hold **Option**).
- The same stick works on PCs, Intel Macs and Apple silicon Macs. Each device shows the
  systems it can start.
- Runs on **Linux, macOS and Windows**. One small program (written in Rust), nothing else to install.

---

## What boots where

| Device | How to open the boot menu | What you see |
|---|---|---|
| PC (BIOS or UEFI) | F12 / F11 / Esc at power-on | sycrOS menu: **Windows**, **Linux**, **Tools** folders |
| Intel Mac | hold **Option (⌥)** at power-on | **EFI Boot** (= sycrOS menu) + every macOS section |
| Intel Mac, inside the sycrOS menu | press **F6** | macOS sections (HFS+ ones) can also be started from here |
| Apple silicon Mac (M1–M4…) | hold the **power button** | macOS **full installer** sections only |

Notes:
- **Recovery** images (small, from mkmaciso "Recovery ISO") start on **Intel Macs only**.
  Apple silicon needs a **full installer** image.
- Windows/Linux ISOs are for Intel/AMD PCs. They do **not** start on Apple silicon Macs.
- Macs with a **T2 chip** (2018–2020): first open *Startup Security Utility* (in Recovery) and
  turn on **Allow booting from external media**. To use the Windows/Linux menu, also set
  Secure Boot to **No Security**.
- PCs cannot start macOS from the stick (Apple only allows that on Macs).

## How the stick is laid out

```
┌──────────┬──────────────────────────────┬────────┬──────────────┬──────────────┬───────┐
│ boot code│ 1  ISO files (exFAT)         │ 2 EFI  │ 3 macOS      │ 4 macOS      │ free  │
│ (BIOS)   │ Windows/ Linux/ Tools/       │ 32 MB  │ Sonoma inst. │ Recovery     │ macOS │
│          │ ventoy/ventoy.json           │ (boot) │ HFS+ / APFS  │ HFS+ / APFS  │ space │
└──────────┴──────────────────────────────┴────────┴──────────────┴──────────────┴───────┘
```

- Partition 2 holds the boot files, which start your ISO files. They are downloaded on first use
  and checked by SHA-256 (see Credits).
  This includes BIOS, UEFI and Secure Boot support.
- The **macOS space** is reserved when you prepare the stick (`--mac-space`). Each macOS image
  you add becomes its own partition there. A full installer needs about 14–18 GB,
  Recovery about 1–3 GB.
- Partition 2 is named `sycrOS-boot`. Do not change or format it, and do not put files on it.
- A few names belong to the boot program and must stay, or it refuses to start: the drive label
  **VTOYEFI** you may see on Linux and Mac, the `ventoy` folder in the ISO part, and the Ventoy
  version text on the boot screen.
- macOS sees the ISO partition as a normal exFAT drive, so you can copy ISOs from a Mac too.
  The `._` files macOS leaves behind are hidden from the boot menu.

## Install

### Easiest: one line

**Linux or Mac** (open a terminal):
```bash
curl -fsSL https://raw.githubusercontent.com/Unknows05/sycrOS/main/install.sh | sh
sudo sycros
```

**Windows 10/11** (open PowerShell):
```powershell
irm https://raw.githubusercontent.com/Unknows05/sycrOS/main/install.ps1 | iex
```
Then start **sycrOS** from the Start menu (it asks for admin rights).

### Or download a file yourself

All files: **https://github.com/Unknows05/sycrOS/releases/latest**

| System | Download | How to start |
|---|---|---|
| Ubuntu / Debian / Mint (Intel/AMD) | [sycros-linux-amd64.deb](https://github.com/Unknows05/sycrOS/releases/latest/download/sycros-linux-amd64.deb) | see below |
| Ubuntu / Debian (ARM computers) | [sycros-linux-arm64.deb](https://github.com/Unknows05/sycrOS/releases/latest/download/sycros-linux-arm64.deb) | same, with `arm64` in the file name |
| Any other 64-bit Linux (Intel/AMD) | [sycros-linux-amd64.tar.gz](https://github.com/Unknows05/sycrOS/releases/latest/download/sycros-linux-amd64.tar.gz) | unpack, then `sudo ./sycros/sycros` |
| Any other 64-bit Linux (ARM) | [sycros-linux-arm64.tar.gz](https://github.com/Unknows05/sycrOS/releases/latest/download/sycros-linux-arm64.tar.gz) | same |
| Windows 10/11 | [sycros-windows-x64.zip](https://github.com/Unknows05/sycrOS/releases/latest/download/sycros-windows-x64.zip) | unzip, double-click **Start-sycrOS.cmd** (asks for admin) |
| Mac with Apple chip (M1–M4) | [sycros-macos-apple-silicon.zip](https://github.com/Unknows05/sycrOS/releases/latest/download/sycros-macos-apple-silicon.zip) | unzip, double-click **Start-sycrOS.command** |
| Mac with Intel chip | [sycros-macos-intel.zip](https://github.com/Unknows05/sycrOS/releases/latest/download/sycros-macos-intel.zip) | same |

Ubuntu / Debian / Mint from the terminal:
```bash
cd /tmp
wget https://github.com/Unknows05/sycrOS/releases/latest/download/sycros-linux-amd64.deb
sudo apt install ./sycros-linux-amd64.deb
sudo sycros
```

The Linux program is self-contained (works on old and new distributions). The Windows
program needs nothing extra installed.

**Windows step by step:**
1. Open **PowerShell** and run the install line above.
2. Open **sycrOS** from the Start menu and click **Yes** on the admin prompt.
3. **Prepare a USB stick (erases it)** → choose the stick → press Enter for 34G → type what it asks, such as `ERASE 2`.
4. **Add files to a stick** → choose the stick → drag your files into the window → Enter.
5. **Safely remove a stick**, then unplug it.

Windows cannot read Mac sections, so they do not appear in File Explorer, and it may offer to
format them. **Always click Cancel**: formatting destroys that section. Only the `sycrOS` part
appears as a normal drive. Building image files is not available on Windows.

**Mac, first time only:** the program is not signed by Apple, so macOS says it is from an
"unidentified developer". Right-click **Start-sycrOS.command** → **Open** → **Open**.
After that, a normal double-click works. (If macOS still refuses: System Settings →
Privacy & Security → scroll down → **Open Anyway**.) The one-line installer avoids this.

**Update:** when the app opens, it asks GitHub once whether a newer version exists, in the
background. If there is one, the app says so and adds **Update sycrOS** to the menu. Choose it to
download the new version, check its fingerprint and replace the program. Or run `sycros update`.
sycrOS never updates by itself, and your sticks are not touched.

- This check sends a normal web request to github.com and nothing else. If it fails, you see nothing.
- To turn it off, set `SYCROS_NO_UPDATE_CHECK=1`.
- Updating works from v0.3.0 on. For older versions, run the install line again.

### Or build it yourself

Needs [Rust](https://rustup.rs):
```bash
git clone https://github.com/Unknows05/sycrOS && cd sycrOS
cargo build --release                 # program: target/release/sycros
packaging/linux/build-deb.sh          # Debian/Ubuntu package: dist/sycros-linux-amd64.deb
```

The first run downloads the boot files (~20 MB, with `curl`) and checks them.
Offline? Download [`ventoy-1.1.18-linux.tar.gz`](https://github.com/ventoy/Ventoy/releases/tag/v1.1.18) and run
`sycros engine --tarball <file>`.

## Uninstall

Removing sycrOS from your computer does **not** change your USB sticks. They keep working and keep their files.

### Ubuntu, Debian, Mint

1. Open a terminal.
2. Type this and press Enter. Type your password when asked (nothing shows while you type it).
   ```bash
   sudo apt remove sycros
   ```
3. Remove the downloaded files:
   ```bash
   rm -rf ~/.cache/sycros
   sudo rm -rf /root/.cache/sycros
   ```

### Other Linux

```bash
sudo rm /usr/local/bin/sycros
rm -rf ~/.cache/sycros
sudo rm -rf /root/.cache/sycros
```
If you unpacked the `.tar.gz` yourself and never installed it, delete the `sycros` folder you unpacked.

### Windows

1. Close sycrOS.
2. Open **PowerShell** (press the Windows key, type `powershell`, press Enter).
3. Copy all of this, paste it into the window and press Enter:
   ```powershell
   $dir = "$env:LOCALAPPDATA\sycrOS"
   Remove-Item "$([Environment]::GetFolderPath('Programs'))\sycrOS.lnk" -ErrorAction SilentlyContinue
   $path = [Environment]::GetEnvironmentVariable('Path', 'User')
   [Environment]::SetEnvironmentVariable('Path', (($path -split ';' | Where-Object { $_ -and $_ -ne $dir }) -join ';'), 'User')
   Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue
   ```
This removes the program, its downloaded files and the Start menu entry. If you only downloaded the
`.zip`, delete the folder you unzipped.

### Mac

1. Open **Terminal**.
2. Type these, pressing Enter after each line:
   ```bash
   sudo rm /usr/local/bin/sycros
   rm -rf ~/Library/Caches/sycros
   sudo rm -rf /var/root/Library/Caches/sycros
   ```
If you only downloaded the `.zip`, drag the unzipped `sycrOS` folder to the Trash.

### Take sycrOS off a USB stick

Do this **before** uninstalling if you want the stick back as a normal drive. It **erases the whole stick**, so copy
your files off first.

- In the app choose **Format a disk as exFAT**, or run `sycros format /dev/sdX --label Storage`.

To remove only the Bootable Diagnostic and keep everything else: on the stick, delete the folder
`sycrOS/diag`. Then open `ventoy/ventoy_grub.cfg` with a text editor, delete the lines from
`# >>> sycrOS diagnostic` to `# <<< sycrOS diagnostic`, and save.

## The app

Run `sycros` with nothing after it. It opens one centred panel in your terminal (arrow keys +
Enter, Esc = back):

```
                    ╭──────────────── sycrOS 0.3.4 ────────────────╮
                    │        SanDisk 3.2Gen1  57.3 GB  sdb         │
                    │   ██████████████████████████░░░░░░░░░░░░░░   │
                    │   ■ sycrOS 23.3 GB  ■ boot 32.0 MB           │
                    │   ■ Sequoia 16.1 GB ■ Mojave 5.7 GB          │
                    │                                              │
                    │      › Prepare a USB stick (erases it)       │
                    │        Add files to a stick (ISO, DMG, ...)  │
                    │        ...                                   │
                    ╰─────── ↑↓ choose   Enter select   q quit ────╯
```

- It stays centred when you resize the window.
- It shows a picture of your stick, and notices sticks being plugged in and out.
- Long jobs show a progress bar and the time left.
- It follows your terminal's colours, so light and dark themes both work.
- It adds about 0.5 MB. It redraws only when something changes, and the spinner runs only while
  working. (It does look for sticks every 2 seconds, or 5 on Windows.)

In a very small or basic terminal, or with `sycros --simple`, you get the plain menu instead.

**Choosing the sizes:** you type the macOS space, and the ISO part gets the rest. The app shows the
split as you type. It is fixed when you prepare the stick, and changing it means erasing the stick
again. One full macOS installer needs about 18G, two need about 34G, and a
Recovery image about 2G. If you type 0, sycrOS asks you to confirm, because you then cannot
add macOS images to that stick.

When you run it with `sudo` on Linux, the stick is opened for *your* user, so you can also
drag ISO files onto it with the Files app.

You can drag files from your file manager into
the terminal window to add them.

## Typed commands (same things, for scripts)

```bash
# 1. find your USB stick
sycros disks

# 2. prepare it (ERASES the stick). Keep 40 GB for macOS images:
sycros init /dev/sdb --mac-space 40G

# 3. add files. ISOs are sorted into Windows/Linux/Tools; macOS images become sections
sycros add /dev/sdb Win11_24H2.iso ubuntu-24.04.iso
sycros add /dev/sdb macOS_Sequoia_15.7.dmg.img  "Recovery_Tahoe.iso"

# 4. check
sycros status /dev/sdb --files

# remove a macOS section (number from status) or a file
sycros remove /dev/sdb --slot 3
sycros remove /dev/sdb --file Linux/ubuntu-24.04.iso

# put the newest boot files on a stick you made earlier (your files stay)
sycros upgrade /dev/sdb
```

Disk names: Linux `/dev/sdb` · macOS `/dev/disk4` · Windows `2` (the disk number from `disks`).

sycrOS only writes to USB/SD disks. It refuses the disk your system runs from, and an internal
disk needs the extra flag `--internal`.

After `init` you can also drag ISO files into the `Windows`, `Linux` or `Tools` folders
yourself. sycrOS only needs to be used for macOS images.

### Format a disk or SSD as exFAT (for Mac, Windows and Linux)

FAT32 works everywhere, but a single file can be at most 4 GB, so a big video or a Windows ISO
does not fit. **exFAT** has no such limit and is read by macOS, Windows and Linux. Choose
**Format a disk as exFAT (Mac, Windows, Linux)** in the app, or run:

```bash
sycros format /dev/sdc --label Storage       # Linux; Mac: /dev/disk4; Windows: the disk number, e.g. 2
```

- The whole disk becomes **one** exFAT disk with the name you choose (up to 11 characters). It
  is a plain data disk: no boot files, no macOS space. To make a stick that boots, use **Prepare a USB stick**.
- **This erases everything on the disk.** It asks you to type the exact disk name (such as `ERASE sdc`), shows
  the model, size and what is on it first, and has the same protections as everything else: the disk your
  system runs from is refused, and an internal disk, or one that seems to hold a computer's system, needs `--internal`.
- Works on USB sticks, USB SSDs and SD cards. Disks of 64 MB or more.
- It checks the new file system when it is done, and Linux's own exFAT checker agrees (tested).
  A 4.5 GB file was written to a disk made this way (on Linux, with an image file).
- exFAT opens on macOS (all recent versions), Windows (Vista SP1 and newer) and Linux (kernel 5.7 and newer,
  that is Ubuntu 22.04 and later; older ones need the `exfatprogs` package).
- Some old TVs, car radios and game consoles read FAT32 only. Check what the device supports first.
- For a Mac-only disk that Time Machine can use, Apple's own formats are better; this is for sharing between systems.

### Bootable Diagnostic: check a PC that does not start

Put it on your stick once, then start any PC from the stick to see its battery health, parts and
disks, even when Windows or Linux on it no longer starts.

1. In the app choose **Add the Bootable Diagnostic to a stick** (or `sycros diagnostic /dev/sdb`). The
   first time it downloads the Linux kernel from Debian (about 105 MB) and checks its fingerprint.
   The files it puts on the stick take about 16 MB.
2. Start the PC from the stick (usually F12, F9, F11 or Esc at power-on).
3. In the sycrOS menu press **F6**, then choose **sycrOS Bootable Diagnostic**. If the stick has no ISO files,
   the menu says "No ISO or supported IMG files found (Press enter to reboot)": do not press Enter, press F6.
4. You get a short summary and a menu: **Full report**, **Restart**, **Shut down**. If you press nothing
   for 15 seconds, the report opens by itself and turns its pages.

- It runs from memory. The computer's own disks are only read, never written.
- It says which systems it finds on the disks (Windows, Linux, macOS, or locked with BitLocker).
- **Secure Boot must be off.** With it on, the whole stick (not only the diagnostic) is stopped with
  "Security Violation" until Secure Boot is turned off or the boot program's key is approved once. The
  key approval has not been tested with the diagnostic.
- For 64-bit Intel/AMD PCs. Macs are not supported yet.
- The kernel is Debian's own, unchanged, downloaded from Debian (GPLv2); sycrOS does not ship it.

### Check this computer

Choose **Check this computer (battery, parts, disks)** in the app, or run `sycros check`. It only
looks and shows the result on the screen: nothing is written or saved. It works on Linux, Windows and Mac,
and you can run it from any computer, not only one with a stick in it.

- **Battery:** how much it holds now compared with when it was new (health in %, with a plain
  verdict: Good / Getting weak / Worn out), both sizes, charge cycles and the charge right now.
- **Computer:** model, serial number, BIOS version and system.
- **Processor:** name, cores, threads and top speed.
- **Memory:** the total, each memory stick (size, type, speed, maker), and the most memory the
  main board can take and how many slots it has.
- **Graphics** and **disks:** size, type, health, how much of an SSD's life is used, hours switched
  on and temperature.

Some answers need admin rights (`sudo sycros check` on Linux, open as Administrator on Windows): the
memory sticks, the serial number and the health of disks. Without them sycrOS says what is missing.
Health of hard disks and SATA SSDs on Linux and Mac needs `smartctl` (smartmontools) if you want it; NVMe
drives and Windows work without it. A laptop that cannot start Windows cannot run this yet: you
need a working system to run it.

### Upgrade the boot files of an old stick

When a new version of sycrOS comes with newer boot files, you do not need to erase your stick.
Choose **Upgrade the boot files of a stick** in the app, or run `sycros upgrade /dev/sdb`.
It replaces only the boot part of the stick (the boot code and the small `sycrOS-boot` section).
Your ISO files, your macOS sections, the stick's partition list and its ID are not touched. It checks
what it wrote by reading it back. If it is stopped half way, the stick may not start from a PC until you run
the upgrade again, so do not unplug the stick while it works.

### Build an image file instead of writing a stick

Like mkmaciso's `.dmg.img`, you can build a ready-made image and flash it later with
Rufus, balenaEtcher or `dd`:

```bash
sycros init stick.img --size 64G --mac-space 40G
sycros add  stick.img Win11.iso macOS_Sonoma.dmg.img
```

Works on Linux (and on macOS through `hdiutil`). No root needed on Linux desktops.
Not on Windows yet.

### Check a file first

```bash
sycros inspect macOS_Tahoe.iso
#   macOS image -> macOS slot. HFS volume 'Install macOS Tahoe', 16.8 GB, type: installer
```

## Which macOS files work

| File | From | Result |
|---|---|---|
| `macOS_*.iso` | mkmaciso / macos-iso-builder (ISO) | section (HFS+) |
| `macOS_*.dmg.img` | mkmaciso / macos-iso-builder (DMG) | section |
| `*.dmg` compressed (zlib, bzip2, LZMA, LZFSE, ADC) | Apple, hdiutil | unpacked, then section |
| `BaseSystem.dmg` | Apple Recovery | Recovery section (Intel Macs) |

How it works: sycrOS finds the HFS+ or APFS volume inside the file and copies it
byte for byte into its own partition. The volume keeps Apple's "blessed" boot marks,
so the Mac firmware treats it like a stick made with `createinstallmedia`.

## Safety

- Erasing asks you to type the exact disk name, such as `ERASE sdb`. It shows the model, size
  and what is on the disk first.
- USB SSDs look just like USB sticks to a computer. So sycrOS also looks at what is on a disk:
  one that seems to hold Windows, Linux or macOS is not offered in the app, and in typed
  commands it needs `--internal`. This is a best guess from the partitions, so always check
  the model and size yourself.
- `sycros init <file>` asks before overwriting an existing file.
- Disks that hold your running system are refused. Internal disks need `--internal`.
- Everything written is read back and compared with the original. A macOS section or ISO only
  appears on the stick after this check passes, so adding files takes about twice as long.
- **Safely remove a stick** in the menu (or `sycros eject <disk>`) finishes all writing, so the
  stick can be unplugged without damaging files.
- Removing a macOS section clears its first megabyte so no system finds stale data.

## Limits

- Tested so far:
  - Stick images on Linux, checked with `sgdisk -v` and byte for byte against the boot files.
  - Real Sequoia 15.8.1 and Mojave 10.14.6 images from mkmaciso: added to a stick image, and
    Linux opens the resulting macOS sections.
  - Every push runs the program on GitHub's virtual Linux, Windows and Apple silicon Mac
    machines, including the menu in a real terminal. The Mac one builds a stick image with
    Apple-made DMGs. The Windows one writes to a virtual disk the same way as to a stick.
- Not yet confirmed:
  - Starting from a stick on a real PC or a real Mac.
  - Writing to a real USB stick from Windows or macOS.
  - The Intel Mac program has been built but never run.
  - **Safely remove** on Windows and macOS.
- Upgrading the boot files of a stick has been tested on stick images only, never on a real USB stick.
- **Check this computer** was run for real on one Linux laptop only (battery, processor, graphics, disk sizes). The memory-stick and NVMe-health reading is tested with made-up data, because those need admin rights. The Windows and Mac readers are tested with made-up answers and have never run on a real Windows or Mac computer (the Windows test machine on GitHub runs the Windows one for a real answer).
- The Linux ARM program is built on GitHub's ARM machine, but has never been run by me on a real ARM computer.
- To change the macOS space of a stick, you still have to prepare it again (this erases it).
- The **Bootable Diagnostic** has been started only in virtual machines (old-style BIOS and UEFI start-up, from a stick image). It has not been started on a real PC yet. A virtual machine has no battery, so the battery reading there is untested inside the diagnostic.
- **Format a disk as exFAT** was tested on image files on Linux (checked by Linux's exFAT checker, and a 4.5 GB file was written to one). On a real disk, and on real Windows and Mac computers, it is only run by GitHub's virtual machines, never by me on real hardware.
- 4K-sector "native" disks are not supported (normal USB sticks use 512-byte sectors).

## Tests

```bash
cargo test
```

The tests build small fake macOS volumes (HFS+, APFS, GPT, Apple Partition Map,
compressed DMG with zlib + LZFSE), so no Mac and no root are needed. The full-stick test
builds a real image and checks it with `sgdisk` and against the boot files, byte for byte.


## Credits / license

- Inspired by [Ventoy](https://www.ventoy.net) by longpanda (GPLv3). sycrOS rewrites the disk setup
  in Rust, but the boot program that starts your ISO files is Ventoy's own, downloaded unchanged
  from its official release. It has not been rebuilt.
- Idea for macOS images: [macos-iso-builder / mkmaciso](https://github.com/LongQT-sea/macos-iso-builder) by LongQT-sea.
