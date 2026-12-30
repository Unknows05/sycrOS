//! The Bootable Diagnostic: what runs on a computer started from the stick.
//!
//! As `/init` this program is the whole system: it loads the drivers, opens the screen, and must
//! never just end (the kernel stops with an error if it does). It only reads the computer's disks.
//! `sycros diag` shows the same screen inside a normal system, for testing.

use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::Line;
use ratatui::widgets::{Block, BorderType, Paragraph, Wrap};
use ratatui::Frame;
use std::time::{Duration, Instant};
use sycros::sysinfo::{self, Report};
use sycros::Result;

/// No key for this long: show the report by itself (some keyboards do not work, e.g. T2 Macs).
const AUTO_AFTER: Duration = Duration::from_secs(15);
const PAGE_EVERY: Duration = Duration::from_secs(8);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum End {
    PowerOff,
    Restart,
    Quit,
}

struct App {
    report: Report,
    text: Vec<String>,
    /// True on a computer started from the stick: then Restart and Shut down are real.
    booted: bool,
    selected: usize,
    /// Some(first line) while the report is shown.
    reading: Option<usize>,
    touched: bool,
    end: Option<End>,
}

impl App {
    fn new(report: Report, booted: bool) -> App {
        let text = sysinfo::render(&report);
        App { report, text, booted, selected: 0, reading: None, touched: false, end: None }
    }

    fn choices(&self) -> Vec<(&'static str, Option<End>)> {
        let mut c = vec![("Full report (battery, parts, disks)", None)];
        if self.booted {
            c.push(("Restart", Some(End::Restart)));
            c.push(("Shut down", Some(End::PowerOff)));
        } else {
            c.push(("Quit", Some(End::Quit)));
        }
        c
    }

    /// One line about the computer for the top of the menu.
    fn summary(&self) -> Vec<String> {
        let r = &self.report;
        let mut out = vec![];
        let name = [r.machine.vendor.as_str(), r.machine.model.as_str()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
        if !name.is_empty() {
            out.push(name);
        }
        out.push(match r.batteries.iter().find_map(|b| b.health()) {
            Some(h) => format!("Battery {:.0}% - {}", h.min(100.0), sysinfo::battery_verdict(h)),
            None => "No battery reported".to_string(),
        });
        if let Some(found) = &r.machine.found {
            out.push(if found.is_empty() { "No system recognised on the disks".to_string() } else { format!("Found: {}", found.join(", ")) });
        }
        out
    }

    fn key(&mut self, code: KeyCode, page: usize) {
        self.touched = true;
        if let Some(top) = self.reading {
            let last = self.text.len().saturating_sub(page);
            match code {
                KeyCode::Up => self.reading = Some(top.saturating_sub(1)),
                KeyCode::Down => self.reading = Some((top + 1).min(last)),
                KeyCode::PageUp => self.reading = Some(top.saturating_sub(page)),
                KeyCode::PageDown | KeyCode::Char(' ') => self.reading = Some((top + page).min(last)),
                KeyCode::Esc | KeyCode::Enter | KeyCode::Backspace => self.reading = None,
                _ => {}
            }
            return;
        }
        let n = self.choices().len();
        match code {
            KeyCode::Up => self.selected = (self.selected + n - 1) % n,
            KeyCode::Down => self.selected = (self.selected + 1) % n,
            KeyCode::Enter => match self.choices()[self.selected].1 {
                Some(end) => self.end = Some(end),
                None => self.reading = Some(0),
            },
            KeyCode::Esc if !self.booted => self.end = Some(End::Quit),
            _ => {}
        }
    }

    /// Nobody pressed anything: open the report, then turn its pages for ever.
    fn tick(&mut self, idle: Duration, page: usize) -> bool {
        if self.touched {
            return false;
        }
        match self.reading {
            None if idle >= AUTO_AFTER => self.reading = Some(0),
            Some(top) if idle >= PAGE_EVERY => {
                let next = top + page.saturating_sub(1).max(1);
                self.reading = Some(if top + page >= self.text.len() { 0 } else { next });
            }
            _ => return false,
        }
        true
    }
}

/// Lines of the report that fit on the screen.
fn page_size(height: u16) -> usize {
    height.saturating_sub(4).max(1) as usize
}

fn draw(f: &mut Frame, app: &App) {
    let area = f.area();
    let width = area.width.min(80);
    // plain borders and letters: the text console's font has no rounded corners or arrows
    let block = |title: &str, hint: &str| {
        Block::bordered()
            .border_type(BorderType::Plain)
            .title(Line::raw(format!(" {title} ")).centered())
            .title_bottom(Line::raw(format!(" {hint} ")).centered())
            .padding(ratatui::widgets::Padding::new(1, 1, 1, 1))
    };
    let centred = |h: u16| Rect { x: area.x + (area.width - width) / 2, y: area.y + (area.height.saturating_sub(h)) / 2, width, height: h.min(area.height) };
    if let Some(top) = app.reading {
        let page = page_size(area.height);
        let lines: Vec<Line> = app.text.iter().skip(top).take(page).map(|l| Line::raw(l.clone())).collect();
        let hint = if app.touched { "Up/Down scroll   Space next page   Esc menu" } else { "Pages turn by themselves. Press any key to stop." };
        f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }).block(block("Full report", hint)), centred(area.height));
        return;
    }
    let mut lines: Vec<Line> = app.summary().into_iter().map(|s| Line::raw(s).centered()).collect();
    lines.push(Line::raw(""));
    for (i, (label, _)) in app.choices().iter().enumerate() {
        let style = if i == app.selected { Style::new().add_modifier(Modifier::REVERSED) } else { Style::new() };
        let mark = if i == app.selected { "> " } else { "  " };
        lines.push(Line::styled(format!("{mark}{label:<38}"), style).centered());
    }
    if !app.touched {
        lines.push(Line::raw(""));
        lines.push(Line::raw("The full report opens by itself in a few seconds.").centered());
    }
    let h = lines.len() as u16 + 4;
    f.render_widget(Paragraph::new(lines).block(block("sycrOS Bootable Diagnostic", "Up/Down choose   Enter select")), centred(h));
}

/// The screen, until the user chooses to leave.
pub fn screen(booted: bool) -> Result<End> {
    println!("Looking at this computer ...");
    let report = if booted { sysinfo::collect_diagnostic() } else { sysinfo::collect() };
    let mut app = App::new(report, booted);
    let mut terminal = ratatui::init();
    terminal.clear()?; // nothing from the start-up may stay on the screen
    let mut since = Instant::now();
    let result = (|| -> Result<End> {
        loop {
            terminal.draw(|f| draw(f, &app))?;
            if let Some(end) = app.end {
                return Ok(end);
            }
            if event::poll(Duration::from_millis(500))? {
                if let Event::Key(k) = event::read()? {
                    if k.kind != KeyEventKind::Release {
                        let page = page_size(terminal.size()?.height);
                        app.key(k.code, page);
                    }
                }
            } else if app.tick(since.elapsed(), page_size(terminal.size()?.height)) {
                since = Instant::now();
            }
        }
    })();
    ratatui::restore();
    result
}

// ---------------------------------------------------------------------------
// /init: the start of the whole system
// ---------------------------------------------------------------------------
#[cfg(target_os = "linux")]
pub fn init() -> ! {
    linux::init()
}

#[cfg(target_os = "linux")]
mod linux {
    use super::{screen, End};
    use std::ffi::CString;
    use std::fs;
    use std::os::fd::AsRawFd;
    use std::time::Duration;
    use sycros::sysinfo;

    fn mount(kind: &str, at: &str) {
        let (k, a) = (CString::new(kind).unwrap(), CString::new(at).unwrap());
        // already mounted or not possible: go on, the report will show what it can
        unsafe { libc::mount(k.as_ptr(), a.as_ptr(), k.as_ptr(), 0, std::ptr::null()) };
    }

    fn load_drivers() {
        let Ok(dir) = fs::read_dir("/modules") else { return };
        let mut files: Vec<_> = dir.flatten().map(|e| e.path()).collect();
        files.sort();
        for path in files {
            if let Ok(f) = fs::File::open(&path) {
                // a driver for hardware that is not there just does nothing
                unsafe { libc::syscall(libc::SYS_finit_module, f.as_raw_fd(), c"".as_ptr(), 0) };
            }
        }
    }

    /// Make the screen and keyboard (tty1) ours.
    fn take_console() {
        let Ok(tty) = fs::OpenOptions::new().read(true).write(true).open("/dev/tty1") else { return };
        unsafe {
            libc::setsid();
            libc::ioctl(tty.as_raw_fd(), libc::TIOCSCTTY as _, 0);
            for fd in 0..3 {
                libc::dup2(tty.as_raw_fd(), fd);
            }
        }
    }

    fn leave(end: End) -> ! {
        unsafe {
            libc::sync();
            libc::reboot(if end == End::Restart { libc::RB_AUTOBOOT } else { libc::RB_POWER_OFF });
        }
        // only if the computer refused: stay, never end
        loop {
            std::thread::sleep(Duration::from_secs(3600));
        }
    }

    pub fn init() -> ! {
        mount("proc", "/proc");
        mount("sysfs", "/sys");
        mount("devtmpfs", "/dev");
        // kernel messages must not be written over the screen
        let _ = fs::write("/proc/sys/kernel/printk", "1");
        std::env::set_var("TERM", "linux");
        load_drivers();
        std::thread::sleep(Duration::from_secs(5)); // USB and disks show up a moment later
        let test = fs::read_to_string("/proc/cmdline").is_ok_and(|c| c.split_whitespace().any(|w| w == "sycros.test=1"));
        if test {
            // for automatic tests in a virtual machine: print the report and switch off
            for line in sysinfo::render(&sysinfo::collect_diagnostic()) {
                println!("{line}");
            }
            println!("SYCROS-TEST-DONE");
            leave(End::PowerOff);
        }
        take_console();
        let end = std::panic::catch_unwind(|| screen(true));
        match end {
            Ok(Ok(end)) => leave(end),
            _ => {
                println!("\nThe diagnostic screen failed. The report:\n");
                // the report itself may be what failed: that must not end /init either
                match std::panic::catch_unwind(|| sysinfo::render(&sysinfo::collect_diagnostic())) {
                    Ok(lines) => lines.iter().for_each(|line| println!("{line}")),
                    Err(_) => println!("The report could not be made on this computer."),
                }
                println!("\nPress Enter to shut down.");
                let _ = std::io::stdin().read_line(&mut String::new());
                leave(End::PowerOff)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;

    fn app(booted: bool) -> App {
        let mut r = Report::default();
        r.machine.model = "Test PC".into();
        r.machine.found = Some(vec!["Windows".into()]);
        App::new(r, booted)
    }

    fn text(a: &App, w: u16, h: u16) -> String {
        let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
        t.draw(|f| draw(f, a)).unwrap();
        let b = t.backend().buffer().clone();
        (0..h).map(|y| (0..w).map(|x| b[(x, y)].symbol()).collect::<String>() + "\n").collect()
    }

    #[test]
    fn menu_shows_the_computer_and_only_working_choices() {
        let shown = text(&app(true), 100, 30);
        for want in ["Test PC", "Found: Windows", "Full report", "Restart", "Shut down"] {
            assert!(shown.contains(want), "{want}\n{shown}");
        }
        let desktop = text(&app(false), 80, 25);
        assert!(desktop.contains("Quit") && !desktop.contains("Shut down"), "{desktop}");
    }

    #[test]
    fn report_opens_by_itself_and_turns_pages_until_a_key() {
        let mut a = app(true);
        assert!(!a.tick(Duration::from_secs(5), 10));
        assert!(a.tick(AUTO_AFTER, 10));
        assert_eq!(a.reading, Some(0));
        assert!(a.tick(PAGE_EVERY, 10));
        assert_eq!(a.reading, Some(9), "one line of the last page stays");
        for _ in 0..20 {
            a.tick(PAGE_EVERY, 10);
        }
        assert!(a.reading.unwrap() < a.text.len(), "it starts again from the top");
        a.key(KeyCode::Down, 10);
        assert!(!a.tick(Duration::from_secs(60), 10), "a key stops the automatic pages");
    }

    #[test]
    fn keys_move_and_shut_down() {
        let mut a = app(true);
        a.key(KeyCode::Enter, 10);
        assert_eq!(a.reading, Some(0));
        a.key(KeyCode::Esc, 10);
        assert_eq!(a.reading, None);
        a.key(KeyCode::Esc, 10);
        assert_eq!(a.end, None, "Esc on the booted menu must not end the system");
        a.key(KeyCode::Up, 10);
        a.key(KeyCode::Enter, 10);
        assert_eq!(a.end, Some(End::PowerOff));
    }
}
