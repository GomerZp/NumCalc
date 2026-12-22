//! Окно в одну линию, меню, темы, трей и перехват клавиши вызова на чистом Win32.

use crate::calc::{self, Angle};
use crate::config::{self, Config};
use crate::forms::Op;
use crate::hotkey::{Detector, Hotkey, Pressed, HOTKEYS};
use crate::lang::{self, tr, LANGS};
use crate::modes::{self, Key, Mode};
use crate::shop;
use crate::t;
use crate::skins::{self, Shape, SKINS};
use std::cell::RefCell;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::SystemInformation::GetTickCount;
use windows_sys::Win32::System::DataExchange::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Memory::*;
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::Controls::Dialogs::*;
use windows_sys::Win32::UI::Controls::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const WM_TOGGLE: u32 = WM_APP + 1;
const TIMER_NUMLOCK: usize = 1;
const WM_CHECK_NUMLOCK: u32 = WM_APP + 3;
const WM_NUMPAD_IS: u32 = WM_APP + 4;
const WM_TRAY: u32 = WM_APP + 2;
const ID_SHOW: usize = 1;
const ID_EXIT: usize = 2;
const ID_TOPMOST: usize = 10;
const ID_AUTOSTART: usize = 11;
const ID_SKIN: usize = 50; // 50 + номер шкурки
const ID_LANG: usize = 70; // 70 + номер языка
const ID_HOTKEY: usize = 60; // 60 + номер клавиши вызова
const ID_SAVE_HISTORY: usize = 13;
const ID_DEGREES: usize = 14;
const ID_RADIANS: usize = 15;
const ID_GRADS: usize = 17;
const ID_CLEAR: usize = 16;
const ID_HELP: usize = 20;
const ID_ABOUT: usize = 21;
const ID_MODE: usize = 30; // 30..38 включительно
const ID_LINE_FONT: usize = 40;
const ID_KEY_FONT: usize = 41;
const ID_SAME_FONT: usize = 42;
const ID_PAD_LEFT: usize = 43;
const ID_PAD_RIGHT: usize = 44;
const ID_EDIT_MATERIALS: usize = 1001;
const ID_CHOICE: usize = 200; // 200 + номер пункта списка
const ID_SHOW_MENU: usize = 45;
const ID_HISTORY: usize = 100; // 100 + номер записи
const HISTORY_SHOWN: usize = 20;
const CF_UNICODE: u32 = 13;
const EM_GETSEL: u32 = 0x00B0;
const EM_SETSEL: u32 = 0x00B1;
const EM_REPLACESEL: u32 = 0x00C2;
const BM_SETSTATE: u32 = 0x00F3;

// размеры в пикселях при 96 DPI
const MIN_W: i32 = 660;
const KEYS_MIN_H: i32 = 195;
const FORM_MIN_H: i32 = 310;
/// Сколько строк результата формы показываем.
const OUTPUT_LINES: usize = 12;
const EDGE: i32 = 6; // полоса для изменения размеров
const TITLE_X: i32 = 30;

// кнопки верхней линии
const B_SETTINGS: usize = 0;
const B_HELP: usize = 1;
const B_HISTORY: usize = 2;
const B_PAD: usize = 3;
const B_MIN: usize = 4;
const B_CLOSE: usize = 5;

static MAIN: AtomicIsize = AtomicIsize::new(0);
/// Метка своих нажатий: перехват их узнаёт и дальше не отдаёт.
const OWN_KEY: usize = 0x4E43_4C43;
/// Скан-код «1» на цифровом блоке.
const SCAN_NUMPAD_1: u8 = 0x4F;
/// Когда началась проверка NumLock (0 — не идёт) и сколько раз подряд исправляли.
static CHECK_SINCE: AtomicU32 = AtomicU32::new(0);
static CHECK_AGAIN: AtomicBool = AtomicBool::new(false);
static CHECK_TRIES: AtomicU32 = AtomicU32::new(0);
// отдельно от STATE: перехват может сработать, пока состояние занято
thread_local!(static DETECTOR: RefCell<Detector> = const { RefCell::new(Detector::new(Hotkey::NumLock)) });

#[derive(Clone, Copy, Default)]
struct Theme {
    /// обычная светлая: меню рисует сама Windows
    native_menu: bool,
    shape: Shape,
    back: COLORREF,
    text: COLORREF,
    field: COLORREF,
    field_text: COLORREF,
    down: COLORREF,
    key_text: COLORREF,
    border: COLORREF,
    skin: usize,
    back_brush: HBRUSH,
    field_brush: HBRUSH,
}

/// 0xRRGGBB → порядок байтов Windows.
const fn color(c: u32) -> COLORREF {
    (c & 0xFF) << 16 | c & 0xFF00 | c >> 16
}

unsafe fn theme(skin: usize) -> Theme {
    let s = &SKINS[skin];
    Theme {
        native_menu: skin == 0,
        shape: s.shape,
        back: color(s.back),
        text: color(s.text),
        field: color(s.field),
        field_text: color(s.field_text),
        down: color(s.down),
        key_text: color(s.key_text),
        border: color(s.border),
        skin,
        back_brush: CreateSolidBrush(color(s.back)),
        field_brush: CreateSolidBrush(color(s.field)),
    }
}

struct Input {
    /// под каким именем помнить введённое и что считать нетронутым
    key: String,
    default: String,
    label: HWND,
    /// поле ввода или кнопка списка
    ctl: HWND,
    /// исходный список, может содержать метку материалов
    source: &'static [&'static str],
    choices: Vec<String>,
    choice: usize,
}

#[derive(Default)]
struct State {
    edit: HWND,
    result: HWND,
    bases: HWND,
    bar: [HWND; 6],
    /// кнопка, клавиша, в цифровом ли блоке, номер в блоке
    keys: Vec<(HWND, Key, bool, usize)>,
    tabs: Vec<HWND>,
    inputs: Vec<Input>,
    output: HWND,
    /// выбранная вкладка каждого вида
    op: [usize; modes::ALL.len()],
    /// поле, в которое печатают кнопки
    focus: HWND,
    picking: usize,
    items: Vec<Item>,
    history: Vec<(String, String)>,
    /// введённое в формы, до выхода из программы
    entered: std::collections::HashMap<String, String>,
    line_place: [i32; 4],
    /// полный результат формы и число показанных строк
    output_text: String,
    output_lines: i32,
    udf_count: usize,
    udf_list: String,
    pos: usize,
    memory: f64,
    taskbar_msg: u32,
    scale: i32,
    ui: HFONT,
    line_font: HFONT,
    key_font: HFONT,
    icon: HICON,
    theme: Theme,
    config: Option<Config>,
}

thread_local!(static STATE: RefCell<State> = RefCell::new(State::default()));

/// Короткий доступ к состоянию. Внутри нельзя вызывать Win32, шлющий сообщения.
fn with<T>(f: impl FnOnce(&mut State) -> T) -> T {
    STATE.with(|s| f(&mut s.borrow_mut()))
}

fn cfg<T>(f: impl FnOnce(&mut Config) -> T) -> T {
    with(|s| f(s.config.get_or_insert_with(Config::default)))
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

unsafe fn text_of(h: HWND) -> String {
    let mut buf = vec![0u16; GetWindowTextLengthW(h) as usize + 1];
    let n = GetWindowTextW(h, buf.as_mut_ptr(), buf.len() as i32);
    String::from_utf16_lossy(&buf[..n as usize])
}

unsafe fn set_window_text(h: HWND, s: &str) {
    SetWindowTextW(h, wide(s).as_ptr());
}

/// Глобальный перехват клавиши вызова.
unsafe extern "system" fn hook(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code >= 0 {
        let k = &*(lp as *const KBDLLHOOKSTRUCT);
        if k.dwExtraInfo == OWN_KEY {
            if k.scanCode == SCAN_NUMPAD_1 as u32 && k.flags & LLKHF_UP == 0 {
                PostMessageW(MAIN.load(Ordering::Relaxed), WM_NUMPAD_IS, (k.vkCode == VK_NUMPAD1 as u32) as usize, 0);
            }
            return 1;
        }
        if k.flags & LLKHF_INJECTED == 0 {
            let down = wp as u32 == WM_KEYDOWN || wp as u32 == WM_SYSKEYDOWN;
            let key = match k.vkCode as u16 {
                VK_NUMLOCK => Pressed::NumLock,
                VK_SCROLL => Pressed::ScrollLock,
                _ => Pressed::Other,
            };
            let reaction = DETECTOR.with(|d| d.borrow_mut().key(key, down, k.time, GetDoubleClickTime()));
            if reaction.call {
                PostMessageW(MAIN.load(Ordering::Relaxed), WM_TOGGLE, 0, 0);
            }
            if reaction.restore {
                PostMessageW(MAIN.load(Ordering::Relaxed), WM_CHECK_NUMLOCK, 0, 0);
            }
            if reaction.swallow {
                return 1;
            }
        }
    }
    CallNextHookEx(0, code, wp, lp)
}

/// Включает выбранную клавишу и обновляет подсказку значка.
unsafe fn apply_hotkey(h: HWND, hotkey: Hotkey) {
    DETECTOR.with(|d| *d.borrow_mut() = Detector::new(hotkey));
    tray(h, NIM_MODIFY);
}

unsafe fn tap(vk: u16, scan: u8, flags: u32, mark: usize) {
    keybd_event(vk as u8, scan, flags, mark);
    keybd_event(vk as u8, scan, flags | KEYEVENTF_KEYUP, mark);
}

/// Проверяет, печатает ли цифровой блок цифры. У Windows два состояния NumLock: одно видно
/// программам, другое решает, цифры или стрелки. Второе узнаётся только нажатием: шлём «1»
/// цифрового блока, а перехват сообщает, во что она превратилась (WM_NUMPAD_IS), и глотает её.
unsafe fn check_numlock(h: HWND) {
    let now = GetTickCount().max(1);
    let since = CHECK_SINCE.load(Ordering::Relaxed);
    if since != 0 && now.wrapping_sub(since) < 1000 {
        CHECK_AGAIN.store(true, Ordering::Relaxed);
        return;
    }
    // с Shift цифровой блок и должен давать стрелки — проверим позже
    if GetAsyncKeyState(VK_SHIFT as i32) < 0 {
        SetTimer(h, TIMER_NUMLOCK, 100, None);
        return;
    }
    CHECK_SINCE.store(now, Ordering::Relaxed);
    tap(0, SCAN_NUMPAD_1, KEYEVENTF_SCANCODE, OWN_KEY);
}

/// Ответ перехвата: digits — цифровой блок печатает цифры.
unsafe fn numpad_is(h: HWND, digits: bool) {
    // наш поток не видит переключений в других программах, а новый получает текущее состояние
    let reported = std::thread::spawn(|| GetKeyState(VK_NUMLOCK as i32) & 1 != 0).join().unwrap_or(true);
    if digits != reported {
        // проглоченное нажатие меняет только цифровой блок
        tap(VK_NUMLOCK, 0x45, KEYEVENTF_EXTENDEDKEY, OWN_KEY);
    }
    if !reported {
        // обычное меняет оба состояния
        tap(VK_NUMLOCK, 0x45, KEYEVENTF_EXTENDEDKEY, 0);
    }
    CHECK_SINCE.store(0, Ordering::Relaxed);
    let fixed = digits != reported || !reported;
    let tries = if fixed { CHECK_TRIES.fetch_add(1, Ordering::Relaxed) + 1 } else { 0 };
    if !fixed || tries > 3 {
        CHECK_TRIES.store(0, Ordering::Relaxed);
    }
    // после исправления убеждаемся, что помогло
    if CHECK_AGAIN.swap(false, Ordering::Relaxed) || (fixed && tries <= 3) {
        check_numlock(h);
    }
}

unsafe fn show(h: HWND) {
    // обходим запрет Windows на перехват фокуса фоновым процессом
    let other = GetWindowThreadProcessId(GetForegroundWindow(), null_mut());
    let me = GetCurrentThreadId();
    let attached = other != 0 && other != me && AttachThreadInput(me, other, 1) != 0;
    ShowWindow(h, SW_SHOW);
    ShowWindow(h, SW_RESTORE);
    SetForegroundWindow(h);
    SetFocus(with(|s| s.edit));
    if attached {
        AttachThreadInput(me, other, 0);
    }
}

unsafe fn toggle(h: HWND) {
    if IsWindowVisible(h) != 0 && IsIconic(h) == 0 && GetForegroundWindow() == h {
        ShowWindow(h, SW_HIDE);
    } else {
        show(h);
    }
}

unsafe fn copy(owner: HWND, s: &str) {
    let data = wide(s);
    if OpenClipboard(owner) == 0 {
        return;
    }
    EmptyClipboard();
    let mem = GlobalAlloc(GMEM_MOVEABLE, data.len() * 2);
    if !mem.is_null() {
        let p = GlobalLock(mem) as *mut u16;
        if !p.is_null() {
            std::ptr::copy_nonoverlapping(data.as_ptr(), p, data.len());
            GlobalUnlock(mem);
            SetClipboardData(CF_UNICODE, mem as HANDLE);
        }
    }
    CloseClipboard();
}

/// Столбец или строка из Excel: переводы строк и табуляции становятся ";".
unsafe fn paste_list(owner: HWND, edit: HWND) -> bool {
    if OpenClipboard(owner) == 0 {
        return false;
    }
    let mut text = String::new();
    let data = GetClipboardData(CF_UNICODE);
    if data != 0 {
        let p = GlobalLock(data as *mut _) as *const u16;
        if !p.is_null() {
            let max = GlobalSize(data as *mut _) / 2;
            let len = (0..max).take_while(|&i| *p.add(i) != 0).count();
            text = String::from_utf16_lossy(std::slice::from_raw_parts(p, len));
            GlobalUnlock(data as *mut _);
        }
    }
    CloseClipboard();
    let parts: Vec<&str> = text.split(['\r', '\n', '\t']).map(str::trim).filter(|s| !s.is_empty()).collect();
    // неразрывный пробел Excel ставит между тысячами
    let joined = parts.join("; ").replace(['\u{a0}', '\u{202f}'], "");
    SendMessageW(edit, EM_REPLACESEL, 1, wide(&joined).as_ptr() as LPARAM);
    true
}

unsafe fn tray(h: HWND, action: u32) {
    let mut d: NOTIFYICONDATAW = zeroed();
    d.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    d.hWnd = h;
    d.uID = 1;
    d.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    d.uCallbackMessage = WM_TRAY;
    d.hIcon = with(|s| s.icon);
    for (dst, src) in d.szTip.iter_mut().zip(wide(&format!("NumCalc ({})", tr(cfg(|c| c.hotkey).title())))) {
        *dst = src;
    }
    Shell_NotifyIconW(action, &d);
}

/// Значение строки в текущем режиме, уже отформатированное.
unsafe fn evaluate(src: &str) -> Option<String> {
    let (mode, angle, vat) = cfg(|c| (c.mode, c.angle, c.vat));
    if mode == Mode::Programmer {
        calc::eval_int(src).map(|v| v.to_string())
    } else {
        calc::eval_line(src, angle, vat).map(|r| r.0)
    }
}

unsafe fn update_result() {
    let (edit, result, bases) = with(|s| (s.edit, s.result, s.bases));
    let src = text_of(edit);
    let value = evaluate(&src);
    // необычную единицу углов показываем рядом с результатом
    let unit = match cfg(|c| (c.mode, c.angle)) {
        (Mode::Programmer, _) | (_, Angle::Degrees) => "",
        (_, Angle::Radians) => "RAD ",
        (_, Angle::Grads) => "GRAD ",
    };
    set_window_text(result, &value.as_ref().map_or(String::new(), |v| format!("{}= {}", unit, v)));
    layout_line(MAIN.load(Ordering::Relaxed));
    if cfg(|c| c.mode) == Mode::Programmer {
        let lines = calc::eval_int(&src).map_or("HEX\r\nDEC\r\nOCT\r\nBIN".to_string(), |v| {
            format!("HEX  {:X}\r\nDEC  {}\r\nOCT  {:o}\r\nBIN  {:b}", v, v, v, v)
        });
        set_window_text(bases, &lines);
    }
}

unsafe fn put(text: &str) {
    let edit = with(|s| s.edit);
    set_window_text(edit, text);
    let end = text.encode_utf16().count();
    SendMessageW(edit, EM_SETSEL, end, end as isize);
    update_result();
}

fn mode_index(mode: Mode) -> usize {
    modes::ALL.iter().position(|m| m.0 == mode).unwrap_or(0)
}

fn current_op() -> Option<&'static Op> {
    let mode = cfg(|c| c.mode);
    mode.ops().get(with(|s| s.op[mode_index(mode)]))
}

unsafe fn today() -> String {
    let mut t: SYSTEMTIME = zeroed();
    GetLocalTime(&mut t);
    format!("{:02}.{:02}.{}", t.wDay, t.wMonth, t.wYear)
}

unsafe fn update_form() {
    let Some(op) = current_op() else { return };
    let (inputs, output) = with(|s| {
        let v: Vec<(HWND, bool, usize)> = s.inputs.iter().map(|i| (i.ctl, i.choices.is_empty(), i.choice)).collect();
        (v, s.output)
    });
    if inputs.len() != op.fields.len() {
        return;
    }
    let args: Vec<String> = inputs
        .iter()
        .map(|&(h, is_text, choice)| if is_text { text_of(h) } else { choice.to_string() })
        .collect();
    let text = (op.run)(&args).unwrap_or_else(|| tr("Проверьте значения").into());
    let all: Vec<&str> = text.lines().collect();
    let mut shown = text.clone();
    if all.len() > OUTPUT_LINES {
        shown = all[..OUTPUT_LINES - 1].join("\r\n");
        shown += &t!("\r\n… ещё {}, Ctrl+Enter — копировать все", all.len() - OUTPUT_LINES + 1);
    }
    let lines = all.len().min(OUTPUT_LINES) as i32;
    with(|s| {
        s.output_lines = lines;
        s.output_text = text;
    });
    set_window_text(output, &shown);
    // окно растёт, если результат не помещается
    let h = MAIN.load(Ordering::Relaxed);
    let mode = cfg(|c| c.mode);
    let scale = with(|s| s.scale);
    let need = (top_height(mode) + min_pad(mode) + EDGE) * scale / 96;
    let mut r: RECT = zeroed();
    GetWindowRect(h, &mut r);
    if r.bottom - r.top < need && IsIconic(h) == 0 {
        SetWindowPos(h, 0, 0, 0, r.right - r.left, need, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
    }
}

/// Поля ввода по порядку, начиная со строки вычислений.
fn edits() -> Vec<HWND> {
    with(|s| std::iter::once(s.edit).chain(s.inputs.iter().filter(|i| i.choices.is_empty()).map(|i| i.ctl)).collect())
}

unsafe fn focus_next(back: bool) {
    let all = edits();
    let now = all.iter().position(|&e| e == GetFocus()).unwrap_or(0);
    let next = all[(now + if back { all.len() - 1 } else { 1 }) % all.len()];
    SetFocus(next);
    SendMessageW(next, EM_SETSEL, 0, -1);
}

/// Куда печатают кнопки: последнее поле, где был курсор.
fn target() -> HWND {
    let all = edits();
    let focus = with(|s| s.focus);
    if all.contains(&focus) { focus } else { all[0] }
}

unsafe fn persist_history() {
    let keep = cfg(|c| c.save_history);
    let history = with(|s| s.history.clone());
    config::save_history(if keep { &history } else { &[] });
}

/// Записать в историю и продолжить с результата.
unsafe fn commit(h: HWND, copy_only: bool) {
    let src = text_of(with(|s| s.edit));
    let Some(value) = evaluate(&src) else { return };
    if copy_only {
        copy(h, &value);
        return;
    }
    let (mode, angle, vat) = cfg(|c| (c.mode, c.angle, c.vat));
    let action = match calc::eval_line(&src, angle, vat) {
        Some((_, a)) if mode != Mode::Programmer => a,
        _ => calc::Action::None,
    };
    calc::apply(&action);
    if let calc::Action::Clear(..) = action {
        put("");
        return;
    }
    with(|s| {
        if src != value {
            s.history.push((src, value.clone()));
            if s.history.len() > config::HISTORY_LIMIT {
                s.history.remove(0);
            }
        }
        s.pos = s.history.len();
    });
    persist_history();
    // текст (время, градусы) остаётся только в результате
    if value.parse::<f64>().is_ok() || mode == Mode::Programmer {
        put(&value);
    }
}

/// Alt+буква вставляет функцию.
fn function_key(vk: u16) -> Option<Key> {
    Some(match u8::try_from(vk).ok()? {
        b'Q' => Key::Ins("sqrt("),
        b'S' => Key::Ins("sin("),
        b'C' => Key::Ins("cos("),
        b'T' => Key::Ins("tan("),
        b'L' => Key::Ins("ln("),
        b'G' => Key::Ins("log("),
        b'P' => Key::Ins("pi"),
        b'E' => Key::Ins("e"),
        b'X' => Key::Ins("^"),
        b'F' => Key::Ins("!"),
        b'A' => Key::Ins("abs("),
        b'R' => Key::Ins("round("),
        b'I' => Key::Wrap("1/("),
        b'V' => Key::Wrap("vat("),
        b'N' => Key::Wrap("novat("),
        b'W' => Key::Wrap("vatin("),
        b'M' => Key::Wrap("money("),
        _ => return None,
    })
}

/// Ctrl+клавиша. Ctrl+C, V, X, Z остаются обычными.
unsafe fn hotkey(h: HWND, vk: u16, shift: bool) -> bool {
    let Ok(c) = u8::try_from(vk) else { return false };
    match c {
        b'1'..=b'9' => menu_command(h, ID_MODE + usize::from(c - b'1')),
        b'K' => press(h, with(|s| s.bar[B_PAD])),
        b'H' => history_menu(h),
        b'D' => {
            let step = if shift { SKINS.len() - 1 } else { 1 };
            menu_command(h, ID_SKIN + (cfg(|c| c.skin) + step) % SKINS.len());
        }
        b'T' => menu_command(h, ID_TOPMOST),
        b'B' => menu_command(h, ID_SHOW_MENU),
        b'N' => menu_command(h, if cfg(|c| c.numpad_left) { ID_PAD_RIGHT } else { ID_PAD_LEFT }),
        b'G' => {
            let next = match cfg(|c| c.angle) {
                Angle::Degrees => ID_RADIANS,
                Angle::Radians => ID_GRADS,
                Angle::Grads => ID_DEGREES,
            };
            menu_command(h, next)
        },
        b'F' => menu_command(h, if shift { ID_KEY_FONT } else { ID_LINE_FONT }),
        b'E' => put(""),
        b'L' => press_key(h, Key::MemClear),
        b'R' => press_key(h, Key::MemRead),
        b'P' => press_key(h, Key::MemAdd),
        b'M' => press_key(h, Key::MemSub),
        b'Q' => menu_command(h, ID_EXIT),
        _ if vk == VK_TAB => {
            let mode = cfg(|c| c.mode);
            let n = mode.ops().len();
            if n > 0 {
                let now = with(|s| s.op[mode_index(mode)]);
                with(|s| s.op[mode_index(mode)] = (now + if shift { n - 1 } else { 1 }) % n);
                set_mode(h, mode);
            }
        }
        _ => return false,
    }
    true
}

/// Возвращает true, если клавиша обработана.
unsafe fn on_key(h: HWND, m: &MSG) -> bool {
    let all = edits();
    if !all.contains(&m.hwnd) {
        return false;
    }
    let key = m.wParam as u16;
    let line = m.hwnd == all[0];
    let ctrl = GetKeyState(VK_CONTROL as i32) < 0;
    let alt = GetKeyState(VK_MENU as i32) < 0;
    let shift = GetKeyState(VK_SHIFT as i32) < 0;
    if alt {
        // Ctrl+Alt — это AltGr, его не трогаем
        let Some(k) = function_key(key).filter(|_| !ctrl) else { return false };
        press_key(h, k);
        return true;
    }
    if ctrl && key == u16::from(b'V') && !line && cfg(|c| c.mode) == Mode::Statistics {
        return paste_list(h, m.hwnd);
    }
    if ctrl && hotkey(h, key, shift) {
        return true;
    }
    match key {
        VK_F10 => settings_menu(h),
        VK_ESCAPE => {
            ShowWindow(h, SW_HIDE);
        }
        VK_F1 => help(h),
        VK_TAB => focus_next(GetKeyState(VK_SHIFT as i32) < 0),
        VK_RETURN if line => commit(h, GetKeyState(VK_CONTROL as i32) < 0),
        VK_RETURN if !line && ctrl => copy(h, &with(|s| s.output_text.clone())),
        VK_RETURN | VK_DOWN if !line => focus_next(false),
        VK_UP if !line => focus_next(true),
        VK_F4 => history_menu(h),
        VK_UP | VK_DOWN => {
            let text = with(|s| {
                s.pos = if key == VK_UP {
                    s.pos.saturating_sub(1)
                } else {
                    (s.pos + 1).min(s.history.len())
                };
                s.history.get(s.pos).map(|e| e.0.clone()).unwrap_or_default()
            });
            put(&text);
        }
        _ => return false,
    }
    true
}

unsafe fn press_key(h: HWND, key: Key) {
    let line = with(|s| s.edit);
    let edit = target();
    if GetFocus() != edit {
        SetFocus(edit);
    }
    let insert = |t: &str| SendMessageW(edit, EM_REPLACESEL, 1, wide(t).as_ptr() as LPARAM);
    match key {
        Key::Ins(t) => {
            insert(t);
        }
        Key::Wrap(prefix) => {
            let whole = text_of(line);
            if !whole.is_empty() {
                put(&format!("{}{})", prefix, whole));
            }
        }
        Key::Clear => set_window_text(edit, ""),
        Key::Equals if edit == line => commit(h, false),
        Key::Equals => focus_next(false),
        Key::Back => {
            let (mut a, mut b) = (0u32, 0u32);
            SendMessageW(edit, EM_GETSEL, &mut a as *mut u32 as WPARAM, &mut b as *mut u32 as LPARAM);
            if a == b && a > 0 {
                SendMessageW(edit, EM_SETSEL, a as usize - 1, b as isize);
            }
            insert("");
        }
        Key::MemClear => with(|s| s.memory = 0.0),
        Key::MemRead => {
            let m = with(|s| s.memory);
            let t = if m < 0.0 { format!("({})", calc::format(m)) } else { calc::format(m) };
            insert(&t);
        }
        Key::MemAdd | Key::MemSub => {
            let (angle, vat) = cfg(|c| (c.angle, c.vat));
            if let Some(v) = calc::eval(&text_of(line), angle, vat) {
                let sign = if matches!(key, Key::MemAdd) { 1.0 } else { -1.0 };
                with(|s| s.memory += sign * v);
            }
        }
    }
    update_result();
    InvalidateRect(h, null(), 0); // значок памяти в заголовке
}

unsafe fn press(h: HWND, button: HWND) {
    let (bar, key, tab, choice) = with(|s| {
        (
            s.bar,
            s.keys.iter().find(|k| k.0 == button).map(|k| k.1),
            s.tabs.iter().position(|&t| t == button),
            s.inputs.iter().position(|i| i.ctl == button && !i.choices.is_empty()),
        )
    });
    if let Some(key) = key {
        press_key(h, key);
    } else if let Some(tab) = tab {
        let mode = cfg(|c| c.mode);
        with(|s| s.op[mode_index(mode)] = tab);
        set_mode(h, mode);
    } else if let Some(i) = choice {
        let mut items: Vec<Item> = with(|s| {
            s.picking = i;
            let input = &s.inputs[i];
            input
                .choices
                .iter()
                .enumerate()
                .map(|(n, t)| Item::check(ID_CHOICE + n, t, n == input.choice))
                .collect()
        });
        if with(|s| s.inputs[i].source.contains(&shop::MATERIALS_MARK)) {
            items.extend([Item::new(0, ""), Item::new(ID_EDIT_MATERIALS, "Добавить или изменить…")]);
        }
        drop_menu(h, button, items);
    } else if button == bar[B_SETTINGS] {
        settings_menu(h);
    } else if button == bar[B_HELP] {
        let items = vec![Item::new(ID_HELP, "Клавиши и функции\tF1"), Item::new(ID_ABOUT, "О программе")];
        drop_menu(h, button, items);
    } else if button == bar[B_HISTORY] {
        history_menu(h);
    } else if button == bar[B_PAD] {
        let (mode, last) = cfg(|c| (c.mode, c.last_pad));
        set_mode(h, if mode == Mode::Line { last } else { Mode::Line });
    } else if button == bar[B_MIN] {
        ShowWindow(h, SW_MINIMIZE);
    } else if button == bar[B_CLOSE] {
        ShowWindow(h, SW_HIDE);
    }
}

/// Мышь по кнопкам обрабатываем сами, чтобы курсор оставался в строке.
unsafe fn on_mouse(h: HWND, m: &MSG) -> bool {
    let ours = with(|s| {
        s.bar.contains(&m.hwnd)
            || s.tabs.contains(&m.hwnd)
            || s.keys.iter().any(|k| k.0 == m.hwnd)
            || s.inputs.iter().any(|i| i.ctl == m.hwnd && !i.choices.is_empty())
    });
    if !ours {
        return false;
    }
    match m.message {
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            SetCapture(m.hwnd);
            SendMessageW(m.hwnd, BM_SETSTATE, 1, 0);
        }
        WM_LBUTTONUP if GetCapture() == m.hwnd => {
            ReleaseCapture();
            SendMessageW(m.hwnd, BM_SETSTATE, 0, 0);
            let mut r: RECT = zeroed();
            GetClientRect(m.hwnd, &mut r);
            let x = (m.lParam & 0xFFFF) as i16 as i32;
            let y = ((m.lParam >> 16) & 0xFFFF) as i16 as i32;
            if x >= 0 && y >= 0 && x < r.right && y < r.bottom {
                press(h, m.hwnd);
            }
        }
        _ => return false,
    }
    true
}

// ---------- меню ----------

#[derive(Clone)]
struct Item {
    id: usize, // 0 — разделитель
    text: String,
    checked: bool,
    /// 0 — обычный, 1 — открывает подменю, 2 — пункт подменю
    level: u8,
}

/// Переводит подпись, сохраняя клавишу после табуляции.
fn menu_text(text: &str) -> String {
    match text.split_once('\t') {
        Some((name, key)) => format!("{}\t{}", tr(name), key),
        None => tr(text).to_string(),
    }
}

impl Item {
    /// Заголовок подменю и его пункты.
    fn submenu(text: &str, items: impl IntoIterator<Item = Item>) -> Vec<Item> {
        let head = Item { level: 1, ..Item::new(usize::MAX, text) };
        std::iter::once(head).chain(items.into_iter().map(|i| Item { level: 2, ..i })).collect()
    }

    fn new(id: usize, text: &str) -> Item {
        Item { id, text: menu_text(text), checked: false, level: 0 }
    }

    fn check(id: usize, text: &str, checked: bool) -> Item {
        Item { id, text: menu_text(text), checked, level: 0 }
    }
}

/// Показывает меню и выполняет выбранный пункт. Кроме светлой шкурки, рисуем пункты сами.
unsafe fn popup(h: HWND, x: i32, y: i32, items: Vec<Item>) {
    let t = with(|s| {
        s.items = items.clone();
        s.theme
    });
    let menu = CreatePopupMenu();
    let mut sub = 0;
    for (i, it) in items.iter().enumerate() {
        let mut flags = if it.checked { MF_CHECKED } else { 0 };
        let mut id = it.id;
        if it.level == 1 {
            sub = CreatePopupMenu();
            flags |= MF_POPUP;
            id = sub as usize;
        }
        let parent = if it.level == 2 { sub } else { menu };
        if !t.native_menu {
            flags |= MF_OWNERDRAW | if it.id == 0 { MF_DISABLED } else { 0 };
            AppendMenuW(parent, flags, id, i as *const u16);
        } else if it.id == 0 {
            AppendMenuW(parent, MF_SEPARATOR, 0, null());
        } else {
            AppendMenuW(parent, MF_STRING | flags, id, wide(&it.text).as_ptr());
        }
    }
    if !t.native_menu {
        let mut info: MENUINFO = zeroed();
        info.cbSize = size_of::<MENUINFO>() as u32;
        info.fMask = MIM_BACKGROUND | MIM_APPLYTOSUBMENUS;
        info.hbrBack = t.field_brush;
        SetMenuInfo(menu, &info);
    }
    SetForegroundWindow(h);
    let id = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, x, y, 0, h, null());
    DestroyMenu(menu);
    if id > 0 {
        menu_command(h, id as usize);
    }
}

unsafe fn drop_menu(h: HWND, anchor: HWND, items: Vec<Item>) {
    let mut r: RECT = zeroed();
    GetWindowRect(anchor, &mut r);
    popup(h, r.left, r.bottom, items);
}

unsafe fn settings_menu(h: HWND) {
    let (mode, topmost, save, angle) = cfg(|c| (c.mode, c.topmost, c.save_history, c.angle));
    let (skin, hotkey) = cfg(|c| (c.skin, c.hotkey));
    let (same, left) = cfg(|c| (c.same_font, c.numpad_left));
    let sep = Item::new(0, "");
    let mut items: Vec<Item> = modes::ALL
        .iter()
        .enumerate()
        .map(|(i, m)| Item::check(ID_MODE + i, &format!("{}\tCtrl+{}", m.2, i + 1), m.0 == mode))
        .collect();
    items.extend([
        sep.clone(),
        Item::check(ID_SHOW_MENU, "Показывать заголовок и меню\tCtrl+B", cfg(|c| c.show_menu)),
    ]);
    // название по-английски, чтобы пункт нашёлся на любом языке
    let lang = lang::current();
    items.extend(Item::submenu("Language", LANGS.iter().enumerate().map(|(i, l)| Item::check(ID_LANG + i, l.1, i == lang))));
    items.extend(Item::submenu("Шкурка", SKINS.iter().enumerate().map(|(i, s)| Item::check(ID_SKIN + i, s.title, i == skin))));
    items.extend(Item::submenu("Клавиша вызова", HOTKEYS.iter().enumerate().map(|(i, k)| Item::check(ID_HOTKEY + i, k.2, k.0 == hotkey))));
    items.extend(Item::submenu("Шрифты", [
        Item::new(ID_LINE_FONT, "Шрифт строки…\tCtrl+F"),
        Item::new(ID_KEY_FONT, if same { "Шрифт клавиш (как у строки)" } else { "Шрифт клавиш…" }),
        Item::check(ID_SAME_FONT, "Одинаковые шрифты", same),
    ]));
    items.extend(Item::submenu("Цифровой блок", [
        Item::check(ID_PAD_LEFT, "Слева", left),
        Item::check(ID_PAD_RIGHT, "Справа", !left),
    ]));
    items.extend(Item::submenu("Углы", [
        Item::check(ID_DEGREES, "Градусы (круг 360)\tCtrl+G", angle == Angle::Degrees),
        Item::check(ID_RADIANS, "Радианы (круг 2π)", angle == Angle::Radians),
        Item::check(ID_GRADS, "Грады (круг 400)", angle == Angle::Grads),
    ]));
    items.extend([
        sep.clone(),
        Item::check(ID_TOPMOST, "Поверх всех окон\tCtrl+T", topmost),
        Item::check(ID_AUTOSTART, "Запускать вместе с Windows", autostart()),
        Item::check(ID_SAVE_HISTORY, "Сохранять историю", save),
        Item::new(ID_CLEAR, "Очистить историю"),
        sep.clone(),
        Item::new(ID_HELP, "Клавиши и функции\tF1"),
        Item::new(ID_ABOUT, "О программе"),
        sep,
        Item::new(ID_EXIT, "Выход из программы\tCtrl+Q"),
    ]);
    let anchor = with(|s| s.bar[B_SETTINGS]);
    drop_menu(h, anchor, items);
}

unsafe fn history_menu(h: HWND) {
    let mut items: Vec<Item> = with(|s| {
        s.history
            .iter()
            .enumerate()
            .rev()
            .take(HISTORY_SHOWN)
            .map(|(i, (e, v))| Item::new(ID_HISTORY + i, &format!("{} = {}", e, v).replace('&', "&&")))
            .collect()
    });
    if items.is_empty() {
        items.push(Item::new(1000, "История пуста"));
    }
    let mut r: RECT = zeroed();
    GetWindowRect(with(|s| s.edit), &mut r);
    popup(h, r.left, r.bottom + 4, items);
}

unsafe fn measure_item(m: &mut MEASUREITEMSTRUCT) {
    let (text, ui, scale) = with(|s| (s.items.get(m.itemData).map(|i| i.text.clone()), s.ui, s.scale));
    let px = |v: i32| v * scale / 96;
    let text = text.unwrap_or_default();
    if text.is_empty() {
        m.itemWidth = 10;
        m.itemHeight = px(9) as u32;
        return;
    }
    let dc = GetDC(0);
    let old = SelectObject(dc, ui);
    let mut r: RECT = zeroed();
    DrawTextW(dc, wide(&text).as_ptr(), -1, &mut r, DT_CALCRECT | DT_SINGLELINE | DT_EXPANDTABS);
    SelectObject(dc, old);
    ReleaseDC(0, dc);
    m.itemWidth = (r.right + px(40)) as u32;
    m.itemHeight = px(24) as u32;
}

unsafe fn fill(dc: HDC, r: &RECT, color: COLORREF) {
    let brush = CreateSolidBrush(color);
    FillRect(dc, r, brush);
    DeleteObject(brush);
}

unsafe fn label(dc: HDC, text: &str, mut r: RECT, color: COLORREF, flags: u32) {
    SetBkMode(dc, TRANSPARENT as _);
    SetTextColor(dc, color);
    DrawTextW(dc, wide(text).as_ptr(), -1, &mut r, flags | DT_VCENTER | DT_SINGLELINE);
}

/// Номер цвета клавиши; None — цифры.
fn group(key: Key, text: &str) -> Option<usize> {
    match key {
        Key::Clear | Key::Back => Some(3),
        Key::MemClear | Key::MemRead | Key::MemAdd | Key::MemSub => Some(2),
        _ if ["÷", "×", "−", "+", "%", "MOD", "(", ")"].contains(&text) => Some(0),
        Key::Ins(t) if t.chars().all(|c| c.is_ascii_hexdigit() || ",:; ".contains(c)) && text != "e" => None,
        _ => Some(1),
    }
}

/// Клавиша по форме шкурки; face — 0xRRGGBB.
unsafe fn draw_key(dc: HDC, r: &RECT, t: &Theme, face: u32, down: bool, scale: i32) {
    let light = color(skins::mix(face, 0xFFFFFF, 45));
    let shade = color(skins::mix(face, 0, 35));
    let inner = RECT { left: r.left + 1, top: r.top + 1, right: r.right - 1, bottom: r.bottom - 1 };
    match t.shape {
        Shape::Flat => {
            fill(dc, r, t.border);
            fill(dc, &inner, color(face));
        }
        Shape::Bevel => {
            let n = (scale / 72).max(1);
            let (top, bottom) = if down { (shade, light) } else { (light, shade) };
            fill(dc, r, t.border);
            fill(dc, &inner, bottom);
            fill(dc, &RECT { right: inner.right - n, bottom: inner.bottom - n, ..inner }, top);
            fill(dc, &RECT { left: inner.left + n, top: inner.top + n, right: inner.right - n, bottom: inner.bottom - n }, color(face));
        }
        Shape::Round | Shape::Glossy => {
            let d = 10 * scale / 96;
            fill(dc, r, t.back);
            let pen = SelectObject(dc, CreatePen(PS_SOLID as _, 1, t.border));
            let brush = SelectObject(dc, CreateSolidBrush(color(face)));
            RoundRect(dc, r.left, r.top, r.right, r.bottom, d, d);
            DeleteObject(SelectObject(dc, brush));
            if t.shape == Shape::Glossy {
                let clip = CreateRoundRectRgn(inner.left, inner.top, inner.right + 1, inner.bottom + 1, d - 2, d - 2);
                SelectClipRgn(dc, clip);
                let h = (inner.bottom - inner.top).max(1);
                for y in 0..h {
                    // сверху светлее; у нажатой наоборот
                    let at = if down { h - 1 - y } else { y };
                    let c = skins::mix(skins::mix(face, 0xFFFFFF, 55), face, (at * 100 / h) as u32);
                    fill(dc, &RECT { top: inner.top + y, bottom: inner.top + y + 1, ..inner }, color(c));
                }
                SelectClipRgn(dc, 0);
                DeleteObject(clip);
            }
            DeleteObject(SelectObject(dc, pen));
        }
    }
}

unsafe fn draw_item(d: &DRAWITEMSTRUCT) {
    let (t, scale, ui) = with(|s| (s.theme, s.scale, s.ui));
    let px = |v: i32| v * scale / 96;
    let selected = d.itemState & ODS_SELECTED != 0;
    let mut r = d.rcItem;
    let old = SelectObject(d.hDC, ui);
    if d.CtlType == ODT_MENU {
        let item = with(|s| s.items.get(d.itemData).cloned());
        let Some(item) = item else { return };
        let lit = selected && item.id != 0;
        let ink = if lit { t.key_text } else { t.field_text };
        fill(d.hDC, &r, if lit { t.down } else { t.field });
        if item.id == 0 {
            let line = RECT { left: r.left + px(8), right: r.right - px(8), top: (r.top + r.bottom) / 2, bottom: (r.top + r.bottom) / 2 + 1 };
            fill(d.hDC, &line, t.border);
        } else {
            if item.checked {
                label(d.hDC, "•", RECT { right: r.left + px(24), ..r }, ink, DT_CENTER);
            }
            r.left += px(26);
            label(d.hDC, &item.text, r, ink, DT_LEFT | DT_EXPANDTABS);
            if item.level == 1 {
                label(d.hDC, "›", RECT { left: r.right - px(18), ..r }, ink, DT_CENTER);
                // Windows рисует поверх свою чёрную стрелку — не даём
                ExcludeClipRect(d.hDC, d.rcItem.left, d.rcItem.top, d.rcItem.right, d.rcItem.bottom);
            }
        }
    } else {
        let bar = with(|s| s.bar.iter().position(|&b| b == d.hwndItem));
        let text = text_of(d.hwndItem);
        let mode = cfg(|c| c.mode);
        let active = with(|s| s.tabs.iter().position(|&t| t == d.hwndItem) == Some(s.op[mode_index(mode)]));
        let keys_font = with(|s| s.key_font);
        if bar.is_none() {
            SelectObject(d.hDC, keys_font);
        }
        let ink = match bar {
            // кнопки линии плоские
            Some(i) => {
                let (plain, ink) = if i == B_HISTORY { (t.field, t.field_text) } else { (t.back, t.text) };
                fill(d.hDC, &r, if selected { t.down } else { plain });
                if selected { t.key_text } else { ink }
            }
            None => {
                let skin = &SKINS[t.skin];
                let face = if selected {
                    skin.down
                } else if text == "=" || active {
                    skin.accent
                } else {
                    let key = with(|s| s.keys.iter().find(|k| k.0 == d.hwndItem).map(|k| k.1));
                    key.and_then(|k| group(k, &text)).map_or(skin.key, |g| skin.groups[g])
                };
                draw_key(d.hDC, &r, &t, face, selected, scale);
                color(skins::readable(skin.key_text, face))
            }
        };
        label(d.hDC, &text, r, ink, DT_CENTER | DT_NOPREFIX);
        if bar == Some(B_SETTINGS) && text.is_empty() {
            // три полоски рисуем сами: такого значка нет в шрифтах Windows 7
            let (cx, cy) = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
            for dy in [-5, 0, 5] {
                let line = RECT { left: cx - px(8), right: cx + px(8), top: cy + px(dy), bottom: cy + px(dy) + px(2) };
                fill(d.hDC, &line, ink);
            }
        }
    }
    SelectObject(d.hDC, old);
}

// ---------- окно ----------

fn row_height() -> i32 {
    // пункты → пиксели при 96 DPI, плюс поля
    cfg(|c| (c.line_pt * 4 / 3 + 18).max(36))
}

/// Ряды и столбцы вкладок.
fn tab_grid(n: i32) -> (i32, i32) {
    let rows = match n {
        0..=3 => 1,
        4..=10 => 2,
        11..=12 => 3,
        _ => 4,
    };
    (rows, (n + rows - 1) / rows)
}

/// Наименьшая высота клавиатуры или формы.
fn min_pad(mode: Mode) -> i32 {
    if !mode.ops().is_empty() {
        let fields = current_op().map_or(0, |op| op.fields.len() as i32);
        let line = cfg(|c| c.line_pt) * 3 / 2 + 2;
        let (rows, _) = tab_grid(mode.ops().len() as i32);
        FORM_MIN_H.max((rows + fields) * 28 + 10 + with(|s| s.output_lines) * line)
    } else if mode == Mode::Line {
        0
    } else {
        KEYS_MIN_H
    }
}

/// Четыре строки HEX/DEC/OCT/BIN шрифтом строки.
fn bases_height() -> i32 {
    cfg(|c| (c.line_pt * 4 / 3 + 4) * 4 + 6)
}

fn top_height(mode: Mode) -> i32 {
    row_height() + if mode == Mode::Programmer { bases_height() } else { 0 }
}

fn window_height(mode: Mode) -> i32 {
    let pad = min_pad(mode);
    top_height(mode) + if pad == 0 { 0 } else { cfg(|c| c.pad).max(pad) + EDGE }
}

unsafe fn place(h: HWND, x: i32, y: i32, w: i32, ht: i32) {
    let scale = with(|s| s.scale);
    let px = |v: i32| v * scale / 96;
    MoveWindow(h, px(x), px(y), px(w), px(ht), 0);
}

/// Начало строки ввода при 96 DPI.
fn line_x() -> i32 {
    if cfg(|c| c.show_menu) { 275 } else { 67 }
}

/// Строка ввода тянется до кнопки клавиатуры; результат берёт столько, сколько ему нужно.
unsafe fn layout_line(h: HWND) {
    let (edit, hist, result, scale, font) = with(|s| (s.edit, s.bar[B_HISTORY], s.result, s.scale, s.line_font));
    if edit == 0 || h == 0 || IsIconic(h) != 0 {
        return;
    }
    let mut rc: RECT = zeroed();
    GetClientRect(h, &mut rc);
    let width = rc.right * 96 / scale;
    let text = text_of(result);
    let mut need = 0;
    if !text.is_empty() {
        let dc = GetDC(h);
        let old = SelectObject(dc, font);
        let mut r: RECT = zeroed();
        DrawTextW(dc, wide(&text).as_ptr(), -1, &mut r, DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX);
        SelectObject(dc, old);
        ReleaseDC(h, dc);
        need = r.right * 96 / scale + 8;
    }
    let row = row_height();
    let text_h = cfg(|c| c.line_pt) * 4 / 3 + 5;
    let x = line_x();
    let room = width - 126 - x;
    let result_w = need.min(room * 3 / 5);
    // при наборе ширина чаще всего та же — не мигаем
    let now = [x, room, result_w, row];
    if with(|s| std::mem::replace(&mut s.line_place, now)) == now {
        return;
    }
    place(edit, x, (row - text_h) / 2, room - result_w, text_h);
    place(result, x + room - result_w, 7, result_w, row - 14);
    place(hist, width - 123, 6, 20, row - 12);
    let top = RECT { left: 0, top: 0, right: rc.right, bottom: row * scale / 96 };
    RedrawWindow(h, &top, 0, RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN);
}

/// Расставляет всё по текущему размеру окна.
unsafe fn layout(h: HWND) {
    let (edit, bar, bases, output, scale) = with(|s| (s.edit, s.bar, s.bases, s.output, s.scale));
    if edit == 0 || IsIconic(h) != 0 {
        return;
    }
    let mut rc: RECT = zeroed();
    GetClientRect(h, &mut rc);
    let (width, height) = (rc.right * 96 / scale, rc.bottom * 96 / scale);
    let (mode, left) = cfg(|c| (c.mode, c.numpad_left));
    let row = row_height();
    let by = (row - 30) / 2;
    let show_menu = cfg(|c| c.show_menu);
    set_window_text(bar[B_SETTINGS], if show_menu { tr("Настройки") } else { "" });
    if show_menu {
        place(bar[B_SETTINGS], 106, by, 110, 30);
    } else {
        place(bar[B_SETTINGS], 30, by, 28, 30);
    }
    place(bar[B_HELP], 216, by, 56, 30);
    ShowWindow(bar[B_HELP], if show_menu { SW_SHOW } else { SW_HIDE });
    layout_line(h);
    place(bar[B_PAD], width - 96, by, 32, 30);
    place(bar[B_MIN], width - 62, by, 28, 30);
    place(bar[B_CLOSE], width - 32, by, 28, 30);
    place(bases, 10, row, width - 20, bases_height() - 4);

    let top = top_height(mode);
    let area_h = height - top - EDGE;
    let keys = with(|s| s.keys.iter().map(|k| (k.0, k.2, k.3)).collect::<Vec<_>>());
    let (extra_cols, _) = mode.extra();
    let forms = !mode.ops().is_empty();
    let inner = width - 2 * EDGE;
    let np = modes::NUMPAD_COLS as i32;
    // ширина блоков: цифровой и всё остальное
    let numpad_w = if forms {
        (inner * 2 / 5).min(420)
    } else if extra_cols == 0 {
        inner
    } else {
        inner * np / (np + extra_cols as i32)
    };
    // промежуток между блоками клавиш
    let gap = if extra_cols == 0 && !forms { 0 } else { 12 };
    let numpad_w = if gap == 0 { numpad_w } else { numpad_w - gap / 2 };
    let other_w = if gap == 0 { 0 } else { inner - numpad_w - gap };
    let numpad_x = if left { EDGE } else { EDGE + inner - numpad_w };
    let other_x = if left { EDGE + numpad_w + gap } else { EDGE };
    let rows = modes::PAD_ROWS as i32;
    for (button, is_numpad, i) in keys {
        let (bx, bw, cols) = if is_numpad { (numpad_x, numpad_w, np) } else { (other_x, other_w, extra_cols as i32) };
        let (col, r) = (i as i32 % cols, i as i32 / cols);
        let (x0, x1) = (bx + bw * col / cols, bx + bw * (col + 1) / cols);
        let (y0, y1) = (top + area_h * r / rows, top + area_h * (r + 1) / rows);
        place(button, x0 + 2, y0 + 2, x1 - x0 - 4, y1 - y0 - 4);
    }

    if forms {
        let (tabs, inputs) = with(|s| (s.tabs.clone(), s.inputs.iter().map(|i| (i.label, i.ctl)).collect::<Vec<_>>()));
        let x = other_x + 4;
        let w = other_w - 8;
        let (tab_rows, per_row) = tab_grid(tabs.len() as i32);
        for (i, &t) in tabs.iter().enumerate() {
            let (col, r) = (i as i32 % per_row, i as i32 / per_row);
            let (x0, x1) = (x + w * col / per_row, x + w * (col + 1) / per_row);
            place(t, x0 + 1, top + r * 28, x1 - x0 - 2, 26);
        }
        let mut y = top + 28 * tab_rows + 6;
        for (label, ctl) in inputs {
            place(label, x + 2, y + 3, 156, 20);
            // списки чисел длинные — поле во всю ширину
            let field_w = if mode == Mode::Statistics { w - 164 } else { (w - 164).min(220) };
            place(ctl, x + 162, y + 1, field_w, 23);
            y += 28;
        }
        place(output, x + 2, y + 4, w - 4, (height - EDGE - y - 4).max(20));
    }
    redraw(h);
}

unsafe fn set_mode(h: HWND, mode: Mode) {
    let typed: Vec<(String, String, HWND)> =
        with(|s| s.inputs.iter().filter(|i| i.choices.is_empty()).map(|i| (i.key.clone(), i.default.clone(), i.ctl)).collect());
    for (key, default, ctl) in typed {
        let text = text_of(ctl);
        with(|s| if text == default { s.entered.remove(&key) } else { s.entered.insert(key, text) });
    }
    let (old, scale, ui, key_font, bases, output, edit) = with(|s| {
        let mut old: Vec<HWND> = std::mem::take(&mut s.keys).into_iter().map(|k| k.0).collect();
        old.append(&mut s.tabs);
        for i in std::mem::take(&mut s.inputs) {
            old.extend([i.label, i.ctl]);
        }
        (old, s.scale, s.ui, s.key_font, s.bases, s.output, s.edit)
    });
    cfg(|c| {
        c.mode = mode;
        if mode != Mode::Line {
            c.last_pad = mode;
        }
        c.save();
    });
    for k in old {
        DestroyWindow(k);
    }
    let button = WS_VISIBLE | BS_OWNERDRAW as u32;
    let new = |class: &str, text: &str, style: u32| child(h, class, text, style, [0, 0, 10, 10], key_font, scale);

    let mut keys = Vec::new();
    for (i, &(text, key)) in mode.numpad().iter().enumerate() {
        keys.push((new("BUTTON", text, button), key, true, i));
    }
    for (i, &(text, key)) in mode.extra().1.iter().enumerate() {
        keys.push((new("BUTTON", text, button), key, false, i));
    }
    with(|s| s.keys = keys);

    with(|s| s.output_lines = 0);
    let ops = mode.ops();
    let tabs: Vec<HWND> = ops.iter().map(|op| new("BUTTON", op.title, button)).collect();
    with(|s| s.tabs = tabs);
    ShowWindow(output, if ops.is_empty() { SW_HIDE } else { SW_SHOW });
    if let Some(op) = current_op() {
        let mut inputs = Vec::new();
        for field in op.fields {
            let label = child(h, "STATIC", field.label, WS_VISIBLE, [0, 0, 10, 10], ui, scale);
            let default = if field.default == "@today" { today() } else { field.default.to_string() };
            // в статистике одни и те же данные общие для всех вкладок
            let tab = if mode == Mode::Statistics { "" } else { op.title };
            let key = format!("{}/{}/{}", mode.name(), tab, field.label);
            let choices = shop::expand(field.choices);
            let mut choice = 0;
            let ctl = if field.choices.is_empty() {
                let value = with(|s| s.entered.get(&key).cloned()).unwrap_or_else(|| default.clone());
                new("EDIT", &value, WS_VISIBLE | WS_BORDER | ES_AUTOHSCROLL as u32)
            } else {
                let text = with(|s| s.entered.get(&key).cloned());
                choice = text.and_then(|t| choices.iter().position(|c| *c == t)).unwrap_or(0);
                new("BUTTON", &format!("{}  ▼", tr(&choices[choice])), button)
            };
            inputs.push(Input { key, default, label, ctl, source: field.choices, choices, choice });
        }
        with(|s| s.inputs = inputs);
    }
    ShowWindow(bases, if mode == Mode::Programmer { SW_SHOW } else { SW_HIDE });

    let mut r: RECT = zeroed();
    GetWindowRect(h, &mut r);
    let width = cfg(|c| c.width);
    SetWindowPos(h, 0, 0, 0, width * scale / 96, window_height(mode) * scale / 96, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
    layout(h);
    with(|s| s.focus = edit);
    SetFocus(edit);
    update_result();
    update_form();
}

unsafe fn apply_fonts(h: HWND) {
    let (scale, edit, result, bases, output) = with(|s| (s.scale, s.edit, s.result, s.bases, s.output));
    let (line_name, line_pt, key_name, key_pt, same) =
        cfg(|c| (c.line_font.clone(), c.line_pt, c.key_font.clone(), c.key_pt, c.same_font));
    let line = font(&line_name, line_pt * scale / 72);
    let key = if same { font(&line_name, line_pt * scale / 72) } else { font(&key_name, key_pt * scale / 72) };
    let (old_line, old_key) = with(|s| (std::mem::replace(&mut s.line_font, line), std::mem::replace(&mut s.key_font, key)));
    for child in [edit, result, bases, output] {
        SendMessageW(child, WM_SETFONT, line as usize, 1);
    }
    // клавиши пересоздаются с новым шрифтом
    set_mode(h, cfg(|c| c.mode));
    DeleteObject(old_line);
    DeleteObject(old_key);
}

/// Стандартное окно Windows для выбора шрифта.
unsafe fn choose_font(h: HWND, for_line: bool) {
    let (name, pt) = cfg(|c| {
        if for_line { (c.line_font.clone(), c.line_pt) } else { (c.key_font.clone(), c.key_pt) }
    });
    let mut lf: LOGFONTW = zeroed();
    lf.lfHeight = -(pt * with(|s| s.scale) / 72);
    lf.lfCharSet = 1;
    for (dst, src) in lf.lfFaceName.iter_mut().take(31).zip(name.encode_utf16()) {
        *dst = src;
    }
    let mut cf: CHOOSEFONTW = zeroed();
    cf.lStructSize = size_of::<CHOOSEFONTW>() as u32;
    cf.hwndOwner = h;
    cf.lpLogFont = &mut lf;
    cf.Flags = CF_SCREENFONTS | CF_INITTOLOGFONTSTRUCT | CF_LIMITSIZE | CF_FORCEFONTEXIST | CF_NOVERTFONTS;
    cf.nSizeMin = 8;
    cf.nSizeMax = 28;
    if ChooseFontW(&mut cf) == 0 {
        return;
    }
    let end = lf.lfFaceName.iter().position(|&c| c == 0).unwrap_or(32);
    let face = String::from_utf16_lossy(&lf.lfFaceName[..end]);
    let size = (cf.iPointSize / 10).clamp(8, 28);
    cfg(|c| {
        if for_line {
            c.line_font = face;
            c.line_pt = size;
        } else {
            c.key_font = face;
            c.key_pt = size;
            c.same_font = false;
        }
        c.save();
    });
    apply_fonts(h);
}

unsafe fn redraw(h: HWND) {
    RedrawWindow(h, null(), 0, RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN);
}

unsafe fn apply_theme(h: HWND, skin: usize) {
    let new = theme(skin);
    let old = with(|s| std::mem::replace(&mut s.theme, new));
    DeleteObject(old.back_brush);
    DeleteObject(old.field_brush);
    redraw(h);
}

/// Фон, значок, заголовок и рамки. Рамки окна у Windows нет — рисуем свою.
unsafe fn paint(h: HWND) {
    let mut ps: PAINTSTRUCT = zeroed();
    let dc = BeginPaint(h, &mut ps);
    let (t, scale, ui, icon, memory) = with(|s| (s.theme, s.scale, s.ui, s.icon, s.memory));
    let px = |v: i32| v * scale / 96;
    let mut r: RECT = zeroed();
    GetClientRect(h, &mut r);
    fill(dc, &r, t.border);
    let inner = RECT { left: 1, top: 1, right: r.right - 1, bottom: r.bottom - 1 };
    fill(dc, &inner, t.back);
    let row = row_height();
    DrawIconEx(dc, px(8), px((row - 16) / 2), icon, px(16), px(16), 0, 0, DI_NORMAL);
    let old = SelectObject(dc, ui);
    if cfg(|c| c.show_menu) {
        let title = if memory != 0.0 { "NumCalc  M" } else { "NumCalc" };
        label(dc, title, RECT { left: px(TITLE_X), top: 0, right: px(TITLE_X + 76), bottom: px(row) }, t.text, DT_LEFT);
    } else if memory != 0.0 {
        label(dc, "M", RECT { left: px(8), top: px(row / 2 + 4), right: px(26), bottom: px(row) }, t.text, DT_CENTER);
    }
    SelectObject(dc, old);
    // поле строки с результатом и кнопкой истории
    let frame = RECT { left: px(line_x() - 5), top: px(5), right: r.right - px(100), bottom: px(row - 5) };
    fill(dc, &frame, t.border);
    let field = RECT { left: frame.left + 1, top: frame.top + 1, right: frame.right - 1, bottom: frame.bottom - 1 };
    fill(dc, &field, t.field);
    EndPaint(h, &ps);
}

unsafe fn save_position(h: HWND) {
    let mode = cfg(|c| c.mode);
    let (scale, top, line_mode) = (with(|s| s.scale), top_height(mode), mode == Mode::Line);
    let mut r: RECT = zeroed();
    if IsIconic(h) == 0 && GetWindowRect(h, &mut r) != 0 {
        cfg(|c| {
            c.pos = Some((r.left, r.top));
            c.width = ((r.right - r.left) * 96 / scale).max(MIN_W);
            let pad = (r.bottom - r.top) * 96 / scale - top - EDGE;
            if !line_mode {
                c.pad = pad.max(KEYS_MIN_H);
            }
            c.save();
        });
    }
}

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";

unsafe fn autostart() -> bool {
    RegGetValueW(HKEY_CURRENT_USER, wide(RUN_KEY).as_ptr(), wide("NumCalc").as_ptr(), RRF_RT_REG_SZ, null_mut(), null_mut(), null_mut()) == 0
}

unsafe fn set_autostart(on: bool) {
    let (key, name) = (wide(RUN_KEY), wide("NumCalc"));
    if on {
        let Ok(exe) = std::env::current_exe() else { return };
        let data = wide(&format!("\"{}\" --tray", exe.display()));
        RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), REG_SZ, data.as_ptr().cast(), (data.len() * 2) as u32);
    } else {
        RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr());
    }
}

unsafe fn message(h: HWND, title: &str, text: &str) {
    MessageBoxW(h, wide(text).as_ptr(), wide(title).as_ptr(), MB_ICONINFORMATION);
}

unsafe fn open_file(h: HWND, path: &std::path::Path) -> bool {
    ShellExecuteW(h, wide("open").as_ptr(), wide(&path.to_string_lossy()).as_ptr(), null(), null(), SW_SHOWNORMAL) > 32
}

/// Перечитывает материалы; выбранный остаётся выбранным, если он ещё есть в списке.
unsafe fn refresh_materials() {
    if !shop::set_materials(config::load_materials().as_deref()) {
        return;
    }
    let changed: Vec<(HWND, String)> = with(|s| {
        s.inputs
            .iter_mut()
            .filter(|i| i.source.contains(&shop::MATERIALS_MARK))
            .map(|i| {
                let old = i.choices.get(i.choice).cloned();
                i.choices = shop::expand(i.source);
                i.choice = old.and_then(|o| i.choices.iter().position(|c| *c == o)).unwrap_or(0);
                (i.ctl, format!("{}  ▼", tr(&i.choices[i.choice])))
            })
            .collect()
    });
    for (button, text) in changed {
        set_window_text(button, &text);
        InvalidateRect(button, null(), 0);
    }
    update_form();
}

/// Полная справка открывается в Блокноте: окно сообщения для неё мало.
unsafe fn help(h: HWND) {
    let mut text = String::from(lang::help());
    text += &with(|s| s.udf_list.clone());
    let path = std::env::temp_dir().join("NumCalc_help.txt");
    // BOM и CRLF, чтобы Блокнот Windows 7 показал правильно
    let data = format!("\u{feff}{}", text.replace('\r', "").replace('\n', "\r\n"));
    let opened = std::fs::write(&path, data).is_ok()
        && open_file(h, &path);
    if !opened {
        message(h, tr("Справка NumCalc"), tr("Не удалось открыть файл справки"));
    }
}

unsafe fn menu_command(h: HWND, id: usize) {
    if id >= ID_HISTORY && id < ID_HISTORY + config::HISTORY_LIMIT {
        let expr = with(|s| {
            s.pos = id - ID_HISTORY;
            s.history.get(s.pos).map(|e| e.0.clone())
        });
        if let Some(expr) = expr {
            put(&expr);
        }
        return;
    }
    if id == ID_EDIT_MATERIALS {
        let opened = config::materials_file().map_or(false, |p| open_file(h, &p));
        if !opened {
            message(h, tr("Материалы"), tr("Не удалось открыть список. Возможно, в папку программы нельзя записывать файлы."));
        }
        return;
    }
    if id >= ID_CHOICE {
        let chosen = with(|s| {
            let i = s.picking;
            let input = s.inputs.get_mut(i)?;
            let text = input.choices.get(id - ID_CHOICE)?.clone();
            input.choice = id - ID_CHOICE;
            s.entered.insert(input.key.clone(), text.clone());
            Some((input.ctl, format!("{}  ▼", tr(&text))))
        });
        if let Some((button, text)) = chosen {
            set_window_text(button, &text);
            InvalidateRect(button, null(), 0);
            update_form();
        }
        return;
    }
    if let Some(m) = id.checked_sub(ID_MODE).and_then(|i| modes::ALL.get(i)) {
        set_mode(h, m.0);
        return;
    }
    if let Some(i) = id.checked_sub(ID_SKIN).filter(|&i| i < SKINS.len()) {
        cfg(|c| {
            c.skin = i;
            c.save();
        });
        apply_theme(h, i);
        return;
    }
    if let Some(i) = id.checked_sub(ID_LANG).filter(|&i| i < LANGS.len()) {
        let (mode, hotkey) = cfg(|c| {
            c.lang = Some(i);
            c.save();
            (c.mode, c.hotkey)
        });
        lang::set(i);
        set_window_text(with(|s| s.bar[B_HELP]), tr("Справка"));
        refresh_materials();
        apply_hotkey(h, hotkey);
        set_mode(h, mode);
        redraw(h);
        return;
    }
    if let Some(k) = id.checked_sub(ID_HOTKEY).and_then(|i| HOTKEYS.get(i)) {
        cfg(|c| {
            c.hotkey = k.0;
            c.save();
        });
        apply_hotkey(h, k.0);
        return;
    }
    match id {
        ID_SHOW => show(h),
        ID_EXIT => {
            DestroyWindow(h);
        }
        ID_TOPMOST => {
            let on = cfg(|c| {
                c.topmost = !c.topmost;
                c.save();
                c.topmost
            });
            apply_topmost(h, on);
        }
        ID_SHOW_MENU => {
            cfg(|c| {
                c.show_menu = !c.show_menu;
                c.save();
            });
            layout(h);
        }
        ID_AUTOSTART => set_autostart(!autostart()),
        ID_LINE_FONT => choose_font(h, true),
        ID_KEY_FONT => {
            if !cfg(|c| c.same_font) {
                choose_font(h, false);
            }
        }
        ID_SAME_FONT => {
            cfg(|c| {
                c.same_font = !c.same_font;
                c.save();
            });
            apply_fonts(h);
        }
        ID_PAD_LEFT | ID_PAD_RIGHT => {
            cfg(|c| {
                c.numpad_left = id == ID_PAD_LEFT;
                c.save();
            });
            layout(h);
        }
        ID_SAVE_HISTORY => {
            cfg(|c| {
                c.save_history = !c.save_history;
                c.save();
            });
            persist_history();
        }
        ID_DEGREES | ID_RADIANS | ID_GRADS => {
            cfg(|c| {
                c.angle = match id {
                    ID_RADIANS => Angle::Radians,
                    ID_GRADS => Angle::Grads,
                    _ => Angle::Degrees,
                };
                c.save();
            });
            update_result();
        }
        ID_CLEAR => {
            with(|s| {
                s.history.clear();
                s.pos = 0;
            });
            persist_history();
        }
        ID_HELP => help(h),
        ID_ABOUT => {
            let text = t!(
                "NumCalc {}\nКалькулятор выражений\nКлавиша вызова: {}\nФункций и констант из .udf: {}",
                env!("CARGO_PKG_VERSION"),
                tr(cfg(|c| c.hotkey).title()),
                with(|s| s.udf_count)
            );
            message(h, tr("О программе"), &text);
        }
        _ => {}
    }
}

unsafe fn apply_topmost(h: HWND, on: bool) {
    let order: HWND = if on { HWND_TOPMOST } else { HWND_NOTOPMOST };
    SetWindowPos(h, order, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
}

unsafe fn hit_test(h: HWND, lp: LPARAM) -> u32 {
    let mut r: RECT = zeroed();
    GetWindowRect(h, &mut r);
    let x = (lp & 0xFFFF) as i16 as i32;
    let y = ((lp >> 16) & 0xFFFF) as i16 as i32;
    let edge = EDGE * with(|s| s.scale) / 96;
    let (l, rt) = (x < r.left + edge, x >= r.right - edge);
    let line = cfg(|c| c.mode) == Mode::Line;
    let (t, b) = (!line && y < r.top + 3, !line && y >= r.bottom - edge);
    match (l, rt, t, b) {
        (true, _, true, _) => HTTOPLEFT,
        (true, _, _, true) => HTBOTTOMLEFT,
        (_, true, true, _) => HTTOPRIGHT,
        (_, true, _, true) => HTBOTTOMRIGHT,
        (true, ..) => HTLEFT,
        (_, true, ..) => HTRIGHT,
        (_, _, true, _) => HTTOP,
        (_, _, _, true) => HTBOTTOM,
        _ => HTCAPTION,
    }
}

unsafe extern "system" fn wndproc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_TOGGLE => toggle(h),
        WM_CHECK_NUMLOCK => check_numlock(h),
        WM_NUMPAD_IS => numpad_is(h, wp != 0),
        WM_TIMER if wp == TIMER_NUMLOCK => {
            KillTimer(h, TIMER_NUMLOCK);
            check_numlock(h);
        }
        WM_TRAY => match lp as u32 {
            WM_LBUTTONUP => show(h),
            WM_RBUTTONUP => {
                let mut p: POINT = zeroed();
                GetCursorPos(&mut p);
                popup(h, p.x, p.y, vec![Item::new(ID_SHOW, "Открыть"), Item::new(ID_EXIT, "Выход")]);
            }
            _ => {}
        },
        WM_COMMAND if (wp >> 16) as u32 == EN_CHANGE => {
            if lp as HWND == with(|s| s.edit) {
                update_result();
            } else if with(|s| s.inputs.iter().any(|i| i.ctl == lp as HWND)) {
                update_form();
            }
        }
        WM_COMMAND if (wp >> 16) as u32 == EN_SETFOCUS => with(|s| s.focus = lp as HWND),
        WM_PAINT => paint(h),
        WM_ERASEBKGND => return 1,
        // рамки нет: клиентская область занимает всё окно
        WM_NCCALCSIZE if wp != 0 => return 0,
        WM_NCACTIVATE => return 1,
        // края меняют размер, за свободное место окно таскают
        WM_NCHITTEST => return hit_test(h, lp) as LRESULT,
        WM_GETMINMAXINFO => {
            let info = &mut *(lp as *mut MINMAXINFO);
            let scale = with(|s| s.scale);
            if scale != 0 {
                let mode = cfg(|c| c.mode);
                let px = |v: i32| v * scale / 96;
                info.ptMinTrackSize.x = px(MIN_W);
                info.ptMinTrackSize.y = px(top_height(mode) + if mode == Mode::Line { 0 } else { min_pad(mode) + EDGE });
                if mode == Mode::Line {
                    info.ptMaxTrackSize.y = info.ptMinTrackSize.y;
                }
            }
        }
        WM_SIZE => layout(h),
        WM_EXITSIZEMOVE => save_position(h),
        WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC => {
            let t = with(|s| s.theme);
            let is_edit = msg == WM_CTLCOLOREDIT;
            let in_field = is_edit || lp as HWND == with(|s| s.result);
            SetTextColor(wp as HDC, if in_field { t.field_text } else { t.text });
            SetBkColor(wp as HDC, if in_field { t.field } else { t.back });
            return if in_field { t.field_brush } else { t.back_brush };
        }
        WM_MEASUREITEM => {
            measure_item(&mut *(lp as *mut MEASUREITEMSTRUCT));
            return 1;
        }
        WM_DRAWITEM => {
            draw_item(&*(lp as *const DRAWITEMSTRUCT));
            return 1;
        }
        WM_ACTIVATE if wp & 0xFFFF != 0 => {
            PostMessageW(h, WM_CHECK_NUMLOCK, 0, 0);
            refresh_materials();
            SetFocus(target());
        }
        // после Alt+буква Windows решила бы, что нажат один Alt, и увела бы ввод в системное меню
        WM_SYSCOMMAND if wp & 0xFFF0 == SC_KEYMENU as usize && lp != 32 => {}
        WM_CLOSE => {
            ShowWindow(h, SW_HIDE);
        }
        WM_DESTROY => {
            tray(h, NIM_DELETE);
            PostQuitMessage(0);
        }
        _ => {
            // Проводник перезапустился — вернуть значок
            if msg != 0 && msg == STATE.with(|s| s.try_borrow().map_or(0, |s| s.taskbar_msg)) {
                tray(h, NIM_ADD);
            }
            return DefWindowProcW(h, msg, wp, lp);
        }
    }
    0
}

unsafe fn child(parent: HWND, class: &str, text: &str, style: u32, rect: [i32; 4], font: HFONT, scale: i32) -> HWND {
    // значения полей не переводим
    let text = if class == "EDIT" { text } else { tr(text) };
    let [x, y, w, ht] = rect.map(|v| v * scale / 96);
    let h = CreateWindowExW(
        0,
        wide(class).as_ptr(),
        wide(text).as_ptr(),
        WS_CHILD | style,
        x,
        y,
        w,
        ht,
        parent,
        0,
        GetModuleHandleW(null()),
        null(),
    );
    SendMessageW(h, WM_SETFONT, font as usize, 1);
    h
}

unsafe fn font(name: &str, size: i32) -> HFONT {
    CreateFontW(-size, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 0, 0, wide(name).as_ptr())
}

pub fn run() {
    unsafe {
        CreateMutexW(null(), 0, wide("NumCalcSingleInstance").as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }
        SetProcessDPIAware();
        let instance = GetModuleHandleW(null());
        // значок с номером 1 из ресурсов программы
        let icon = LoadIconW(instance, 1 as *const u16);
        let class = wide("NumCalcWindow");
        let mut wc: WNDCLASSW = zeroed();
        wc.style = CS_DROPSHADOW;
        wc.lpfnWndProc = Some(wndproc);
        wc.hInstance = instance;
        wc.hCursor = LoadCursorW(0, IDC_ARROW);
        wc.hIcon = icon;
        wc.lpszClassName = class.as_ptr();
        RegisterClassW(&wc);

        let dc = GetDC(0);
        let scale = GetDeviceCaps(dc, LOGPIXELSY as _);
        ReleaseDC(0, dc);
        let px = |v: i32| v * scale / 96;

        let mut settings = Config::load();
        let language = settings.lang.unwrap_or_else(|| lang::from_windows(GetUserDefaultUILanguage()));
        settings.lang = Some(language);
        lang::set(language);
        let library = config::load_library();
        let udf_count = library.len();
        let mut names: Vec<String> = library
            .iter()
            .map(|(n, (p, body))| if p.is_empty() { format!("{} = {}", n, body) } else { format!("{}({}) = {}", n, p.join(";"), body) })
            .collect();
        names.sort();
        let udf_list: String = names.iter().map(|n| format!("  {}\n", n)).collect();
        calc::set_library(library);
        let history = if settings.save_history { config::load_history() } else { Vec::new() };
        let (topmost, skin, hotkey) = (settings.topmost, settings.skin, settings.hotkey);
        // сохранённое место, если оно ещё на экране
        let (vx, vy) = (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN));
        let (vw, vh) = (GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN));
        let (x, y) = settings
            .pos
            .filter(|&(x, y)| x > vx - px(MIN_W) / 2 && x < vx + vw - px(100) && y >= vy && y < vy + vh - px(36))
            .unwrap_or(((GetSystemMetrics(SM_CXSCREEN) - px(settings.width)) / 2, GetSystemMetrics(SM_CYSCREEN) / 4));

        let width = settings.width;
        let h = CreateWindowExW(
            0,
            class.as_ptr(),
            wide("NumCalc").as_ptr(),
            WS_POPUP | WS_THICKFRAME | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN,
            x,
            y,
            px(width),
            px(36),
            0,
            0,
            instance,
            null(),
        );
        MAIN.store(h, Ordering::Relaxed);

        let ui = font("Segoe UI", px(15));
        let button = WS_VISIBLE | BS_OWNERDRAW as u32;
        let zero = [0, 0, 10, 10];
        let bar_button = |text: &str| child(h, "BUTTON", text, button, zero, ui, scale);
        let settings_button = bar_button("Настройки");
        let help_button = bar_button("Справка");
        let edit = child(h, "EDIT", "", WS_VISIBLE | ES_AUTOHSCROLL as u32, zero, ui, scale);
        let hist = bar_button("▼");
        let result = child(h, "STATIC", "", WS_VISIBLE | 0x282 /* вправо, по центру, без & */, zero, ui, scale);
        let pad = bar_button("123");
        let min = bar_button("—");
        let close = bar_button("×");
        let bases = child(h, "STATIC", "", 0, zero, ui, scale);
        let output = child(h, "STATIC", "", 0x80 /* & — обычный символ */, zero, ui, scale);
        let taskbar_msg = RegisterWindowMessageW(wide("TaskbarCreated").as_ptr());
        let new_theme = theme(skin);
        with(|s| {
            s.edit = edit;
            s.result = result;
            s.bases = bases;
            s.bar = [settings_button, help_button, hist, pad, min, close];
            s.pos = history.len();
            s.history = history;
            s.udf_count = udf_count;
            s.udf_list = udf_list;
            s.taskbar_msg = taskbar_msg;
            s.scale = scale;
            s.ui = ui;
            s.output = output;
            s.icon = icon;
            s.theme = new_theme;
            s.config = Some(settings);
        });
        refresh_materials();
        apply_fonts(h);
        apply_topmost(h, topmost);
        tray(h, NIM_ADD);
        apply_hotkey(h, hotkey);

        if SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), instance, 0) == 0 {
            MessageBoxW(h, wide(tr("Не удалось перехватить клавишу вызова")).as_ptr(), wide("NumCalc").as_ptr(), MB_ICONERROR);
        }
        PostMessageW(h, WM_CHECK_NUMLOCK, 0, 0);
        // при автозапуске окно не показываем
        if !std::env::args().any(|a| a == "--tray") {
            show(h);
        }

        let mut m: MSG = zeroed();
        while GetMessageW(&mut m, 0, 0, 0) > 0 {
            // своё проверочное нажатие, если перехват его почему-то пропустил
            if (WM_KEYFIRST..=WM_KEYLAST).contains(&m.message) && GetMessageExtraInfo() as usize == OWN_KEY {
                continue;
            }
            if (m.message == WM_KEYDOWN || m.message == WM_SYSKEYDOWN) && on_key(h, &m) {
                continue;
            }
            if on_mouse(h, &m) {
                continue;
            }
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
}
