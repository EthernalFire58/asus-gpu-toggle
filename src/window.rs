//! The notice window: never takes focus, lets clicks through, fades out.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

use tiny_skia::Pixmap;
use winsafe::{self as w, co, gui, prelude::*};

use crate::config::Position;
use crate::draw::{Fonts, Notice, render};

struct State {
    window: gui::WindowMain,
    incoming: Receiver<Notice>,
    position: Position,
    /// Turns true once a newer notice has replaced this one.
    replaced: Box<dyn Fn() -> bool>,
    fonts: Fonts,
    image: RefCell<Option<Pixmap>>,
    until: Cell<Instant>,
    alpha: Cell<u8>,
    closed: Cell<bool>,
}

/// Shows notices until the channel closes and the last one has faded.
pub fn run(incoming: Receiver<Notice>, position: Position, replaced: Box<dyn Fn() -> bool>) -> w::AnyResult<()> {
    let window = gui::WindowMain::new(gui::WindowMainOpts {
        class_name: "AsusGpuToggleNotice",
        title: "asus-gpu-toggle",
        size: (1, 1),
        style: co::WS::POPUP,
        ex_style: co::WS_EX::LAYERED | co::WS_EX::TRANSPARENT | co::WS_EX::TOPMOST | co::WS_EX::TOOLWINDOW | co::WS_EX::NOACTIVATE,
        ..Default::default()
    });
    let state = Rc::new(State {
        window: window.clone(),
        incoming,
        position,
        replaced,
        fonts: Fonts::load(),
        image: RefCell::new(None),
        until: Cell::new(Instant::now()),
        alpha: Cell::new(0),
        closed: Cell::new(false),
    });
    let s = state.clone();
    window.on().wm_create(move |_| {
        s.window.hwnd().SetTimer(1, 15, None)?;
        Ok(0)
    });
    window.on().wm_timer(1, move || state.tick());
    window.run_main(Some(co::SW::SHOWNOACTIVATE))?;
    Ok(())
}

impl State {
    fn tick(&self) -> w::AnyResult<()> {
        loop {
            match self.incoming.try_recv() {
                Ok(notice) => {
                    let dpi = w::HWND::NULL.GetDC()?.GetDeviceCaps(co::GDC::LOGPIXELSX);
                    *self.image.borrow_mut() = render(&notice, &self.fonts, dpi as f32 / 96.0);
                    self.until.set(Instant::now() + Duration::from_millis(notice.ms));
                    self.alpha.set(255);
                    self.present()?;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.closed.set(true);
                    break;
                }
            }
        }
        if self.alpha.get() > 0 {
            if (self.replaced)() {
                self.alpha.set(0);
                self.window.hwnd().ShowWindow(co::SW::HIDE);
            } else if Instant::now() >= self.until.get() {
                self.alpha.set(self.alpha.get().saturating_sub(20));
                self.present()?;
            }
        }
        if self.closed.get() && self.alpha.get() == 0 {
            self.window.close();
        }
        Ok(())
    }

    /// Puts the image on screen with its transparency.
    fn present(&self) -> w::AnyResult<()> {
        let image = self.image.borrow();
        let Some(image) = image.as_ref() else { return Ok(()) };
        let size = w::SIZE { cx: image.width() as i32, cy: image.height() as i32 };

        let mut info = w::BITMAPINFO::default();
        info.bmiHeader.biWidth = size.cx;
        info.bmiHeader.biHeight = -size.cy; // top-down
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        info.bmiHeader.biCompression = co::BI::RGB;
        let bgra: Vec<u8> = image.pixels().iter().flat_map(|p| [p.blue(), p.green(), p.red(), p.alpha()]).collect();

        let screen = w::HWND::NULL.GetDC()?;
        let bitmap = screen.CreateCompatibleBitmap(size.cx, size.cy)?;
        screen.SetDIBits(&bitmap, 0, image.height(), &bgra, &info, co::DIB::RGB_COLORS)?;
        let memory = screen.CreateCompatibleDC()?;
        let _selected = memory.SelectObject(&*bitmap)?;

        let (width, height) = (w::GetSystemMetrics(co::SM::CXSCREEN), w::GetSystemMetrics(co::SM::CYSCREEN));
        let y = match self.position {
            Position::Top => height / 10,
            Position::Center => (height - size.cy) / 2,
            Position::Bottom => height * 4 / 5 - size.cy,
        };
        let mut blend = w::BLENDFUNCTION::default();
        blend.SourceConstantAlpha = self.alpha.get();
        self.window.hwnd().UpdateLayeredWindow(
            Some(&screen),
            Some(&w::POINT { x: (width - size.cx) / 2, y }),
            Some(&size),
            Some(&memory),
            Some(&w::POINT { x: 0, y: 0 }),
            w::COLORREF::from_rgb(0, 0, 0),
            &blend,
            co::ULW::ALPHA,
        )?;
        Ok(())
    }
}
