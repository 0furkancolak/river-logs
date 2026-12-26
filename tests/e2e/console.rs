//! Runs the real program in the console of the tests, as `screen.rs` does on a pseudo terminal.

use std::fs::{self, File};
use std::io;
use std::os::windows::io::AsRawHandle;
use std::process::Child;
use std::sync::{Mutex, MutexGuard, PoisonError};

use windows_sys::Win32::System::Console::{
    AllocConsole, COORD, ENABLE_LINE_INPUT, GetConsoleMode, INPUT_RECORD, INPUT_RECORD_0, KEY_EVENT,
    KEY_EVENT_RECORD, KEY_EVENT_RECORD_0, ReadConsoleOutputCharacterW, WriteConsoleInputW,
};

use crate::support::{StopOnDrop, TempDir, ask_to_end, program, wait_for_exit, wait_until};

/// More than the visible part of the console.
const READ_CELLS: usize = 20_000;

/// The only console of the test process, for one test at a time.
struct Console {
    keyboard: File,
    _turn: MutexGuard<'static, ()>,
}

impl Console {
    fn take() -> Self {
        static TURN: Mutex<()> = Mutex::new(());
        let turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
        // SAFETY: the function takes no arguments. It fails when there is a console already.
        unsafe { AllocConsole() };
        Self { keyboard: open("CONIN$"), _turn: turn }
    }

    fn start(&self, args: &[&str], settings: &std::path::Path) -> StopOnDrop {
        let mut command = program();
        command.args(args).env("XDG_CONFIG_HOME", settings);
        command.stdin(self.keyboard.try_clone().unwrap()).stdout(open("CONOUT$"));
        StopOnDrop(command.spawn().unwrap())
    }

    /// In raw mode, which the screen uses, a program receives single keys instead of lines.
    fn receives_lines(&self) -> bool {
        let mut mode = 0;
        // SAFETY: the handle is open and the pointer leads to `mode`.
        let result = unsafe { GetConsoleMode(self.keyboard.as_raw_handle(), &mut mode) };
        assert_ne!(result, 0, "{}", io::Error::last_os_error());
        mode & ENABLE_LINE_INPUT != 0
    }

    fn press(&self, keys: &str) {
        let records: Vec<INPUT_RECORD> = keys.encode_utf16().map(key_press).collect();
        let mut written = 0;
        // SAFETY: the pointer and the length describe `records`, `written` outlives the call.
        let result = unsafe {
            WriteConsoleInputW(
                self.keyboard.as_raw_handle(),
                records.as_ptr(),
                records.len() as u32,
                &mut written,
            )
        };
        assert_ne!(result, 0, "{}", io::Error::last_os_error());
        assert_eq!(written as usize, records.len());
    }

    fn picture(&self) -> String {
        let screen = open("CONOUT$");
        let mut cells = vec![0; READ_CELLS];
        let mut count = 0;
        // SAFETY: the pointer and the length describe `cells`, `count` outlives the call.
        let result = unsafe {
            ReadConsoleOutputCharacterW(
                screen.as_raw_handle(),
                cells.as_mut_ptr(),
                cells.len() as u32,
                COORD { X: 0, Y: 0 },
                &mut count,
            )
        };
        assert_ne!(result, 0, "{}", io::Error::last_os_error());
        String::from_utf16_lossy(&cells[..count as usize])
    }

    fn wait_for(&self, text: &str) {
        wait_until(&format!("the screen shows {text:?}"), || self.picture().contains(text));
    }

    fn assert_restored_after(&self, child: &mut Child) {
        assert!(wait_for_exit(child).success());
        assert!(self.receives_lines(), "the console is still in raw mode");
    }
}

fn open(name: &str) -> File {
    File::options().read(true).write(true).open(name).unwrap()
}

fn key_press(character: u16) -> INPUT_RECORD {
    const RETURN_KEY: u16 = 13;
    let key = KEY_EVENT_RECORD {
        bKeyDown: 1,
        wRepeatCount: 1,
        // Other keys are known by their character.
        wVirtualKeyCode: if character == RETURN_KEY { RETURN_KEY } else { 0 },
        wVirtualScanCode: 0,
        uChar: KEY_EVENT_RECORD_0 { UnicodeChar: character },
        dwControlKeyState: 0,
    };
    INPUT_RECORD { EventType: KEY_EVENT as u16, Event: INPUT_RECORD_0 { KeyEvent: key } }
}

#[test]
fn filters_saves_the_filter_and_quits() {
    let dir = TempDir::new();
    let log = dir.write("a.log", "alpha-line\nbeta-line\n");
    let console = Console::take();
    let mut viewer = console.start(&[log.to_str().unwrap()], &dir.path("config"));
    console.wait_for("beta-line");
    assert!(!console.receives_lines());
    console.press("/alp\r");
    console.wait_for("filter: alp");
    assert!(!console.picture().contains("beta-line"));
    console.press("Smine\r");
    console.wait_for("filter saved as mine");
    console.press("q");
    console.assert_restored_after(&mut viewer.0);
    let settings = fs::read_to_string(dir.path("config").join("river-logs").join("settings.json")).unwrap();
    assert!(settings.contains("mine"), "{settings}");
}

#[test]
fn ctrl_break_restores_the_console() {
    let dir = TempDir::new();
    let log = dir.write("a.log", "gamma-line\n");
    let console = Console::take();
    let mut viewer = console.start(&[log.to_str().unwrap()], &dir.path("config"));
    console.wait_for("gamma-line");
    ask_to_end(&viewer.0).unwrap();
    console.assert_restored_after(&mut viewer.0);
}
