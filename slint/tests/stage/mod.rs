//! The window without a screen: Slint's own software drawing into memory, with the clicks and keys sent by hand, on the
//! made-up Noctorium of `client/tests/noctorium.py`.
#![allow(dead_code)] // Each test uses its own part of it.

use i_slint_backend_testing::ElementHandle;
use noctorium_slint::{app, AppWindow};
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{EventLoopProxy, Platform, PointerEventButton, WindowAdapter, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, PhysicalSize, Rgb8Pixel};
use std::cell::RefCell;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

type Task = Box<dyn FnOnce() + Send>;

struct Headless {
    /// The big window first, then the mini player's.
    windows: Rc<RefCell<Vec<Rc<MinimalSoftwareWindow>>>>,
    tasks: Arc<Mutex<Vec<Task>>>,
    started: Instant,
}

impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        self.windows.borrow_mut().push(window.clone());
        Ok(window)
    }

    fn duration_since_start(&self) -> Duration {
        self.started.elapsed()
    }

    fn new_event_loop_proxy(&self) -> Option<Box<dyn EventLoopProxy>> {
        struct Proxy(Arc<Mutex<Vec<Task>>>);
        impl EventLoopProxy for Proxy {
            fn quit_event_loop(&self) -> Result<(), slint::EventLoopError> {
                Ok(())
            }
            fn invoke_from_event_loop(&self, event: Task) -> Result<(), slint::EventLoopError> {
                self.0.lock().unwrap().push(event);
                Ok(())
            }
        }
        Some(Box::new(Proxy(self.tasks.clone())))
    }
}

pub struct Stage {
    pub win: AppWindow,
    windows: Rc<RefCell<Vec<Rc<MinimalSoftwareWindow>>>>,
    tasks: Arc<Mutex<Vec<Task>>>,
    noctorium: Option<Child>,
}

impl Drop for Stage {
    fn drop(&mut self) {
        if let Some(noctorium) = &mut self.noctorium {
            let _ = noctorium.kill();
        }
    }
}

impl Stage {
    /// None where Base's fixtures are not said to be anywhere (`NOCTORIUM_FIXTURES`): the test then has nothing to look at.
    pub fn open(port: u16, long: u32) -> Option<Stage> {
        let Some(fixtures) = std::env::var_os("NOCTORIUM_FIXTURES") else {
            eprintln!("skipped: NOCTORIUM_FIXTURES is not set");
            return None;
        };
        let script = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../client/tests/noctorium.py");
        let python = if cfg!(windows) { "python" } else { "python3" };
        let noctorium = Command::new(python)
            .arg(script)
            .arg(fixtures)
            .arg(port.to_string())
            .env("NOCTORIUM_LONG", long.to_string())
            .env("NOCTORIUM_COVERS", "covers/")
            .stdout(Stdio::null())
            // It is let go of in the middle of a word, which it has much to say about.
            .stderr(Stdio::null())
            .spawn()
            .expect("python with the websockets package");
        Some(Stage::on(format!("http://127.0.0.1:{port}/?key=made-up"), Some(noctorium)))
    }

    /// The window on the Noctorium at `address`.
    pub fn on(address: String, noctorium: Option<Child>) -> Stage {
        let (windows, tasks) = (Rc::new(RefCell::new(Vec::new())), Arc::new(Mutex::new(Vec::new())));
        slint::platform::set_platform(Box::new(Headless { windows: windows.clone(), tasks: tasks.clone(), started: Instant::now() })).unwrap();
        let win = app::open(address).unwrap();
        app::connect();
        win.show().unwrap();
        let stage = Stage { win, windows, tasks, noctorium };
        stage.size(1240, 800);
        let since = Instant::now();
        while !app::with(|a| a.state.connected).unwrap() {
            assert!(since.elapsed() < Duration::from_secs(20), "Noctorium did not answer");
            stage.settle(50);
        }
        stage.settle(700);
        stage
    }

    pub fn size(&self, w: u32, h: u32) {
        self.size_of(0, w, h);
    }

    pub fn size_of(&self, window: usize, w: u32, h: u32) {
        self.windows.borrow()[window].set_size(PhysicalSize::new(w, h));
    }

    /// Lets `ms` go by, with everything that happens in it.
    pub fn settle(&self, ms: u64) {
        let since = Instant::now();
        loop {
            let tasks = std::mem::take(&mut *self.tasks.lock().unwrap());
            tasks.into_iter().for_each(|t| t());
            slint::platform::update_timers_and_animations();
            for window in self.windows.borrow().iter() {
                draw(window);
            }
            if since.elapsed() >= Duration::from_millis(ms) {
                break;
            }
            std::thread::sleep(Duration::from_millis(8));
        }
    }

    pub fn click(&self, x: f32, y: f32, button: PointerEventButton) {
        let window = self.win.window();
        let position = LogicalPosition::new(x, y);
        window.dispatch_event(WindowEvent::PointerMoved { position });
        window.dispatch_event(WindowEvent::PointerPressed { position, button });
        window.dispatch_event(WindowEvent::PointerReleased { position, button });
        self.settle(60);
    }

    /// Clicks what a screen reader calls `label`, the first of that name.
    pub fn press(&self, label: &str, button: PointerEventButton) {
        let one = ElementHandle::find_by_accessible_label(&self.win, label).next().unwrap_or_else(|| panic!("nothing is called {label}"));
        let (at, size) = (one.absolute_position(), one.size());
        self.click(at.x + size.width / 2.0, at.y + size.height / 2.0, button);
    }

    pub fn key(&self, text: impl Into<slint::SharedString>) {
        let text = text.into();
        self.win.window().dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        self.win.window().dispatch_event(WindowEvent::KeyReleased { text });
        self.settle(60);
    }

    /// The window as it is now, as a picture in `NOCTORIUM_PICTURES`.
    pub fn picture(&self, name: &str) {
        self.picture_of(0, name);
    }

    pub fn picture_of(&self, window: usize, name: &str) {
        let window = self.windows.borrow()[window].clone();
        window.request_redraw();
        let (pixels, w, h) = draw(&window).expect("a redraw was asked for");
        let folder = std::env::var_os("NOCTORIUM_PICTURES").map_or_else(|| PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("pictures"), PathBuf::from);
        std::fs::create_dir_all(&folder).unwrap();
        let bytes: Vec<u8> = pixels.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
        image::save_buffer(folder.join(format!("{name}.png")), &bytes, w, h, image::ColorType::Rgb8).unwrap();
        // Something is there: more than one colour of it.
        assert!(pixels.iter().any(|p| *p != pixels[0]), "{name} is one plain colour");
    }
}

fn draw(window: &MinimalSoftwareWindow) -> Option<(Vec<Rgb8Pixel>, u32, u32)> {
    let size = slint::platform::WindowAdapter::size(window);
    let mut out = None;
    if size.width == 0 || size.height == 0 {
        return None;
    }
    window.draw_if_needed(|renderer| {
        let mut pixels = vec![Rgb8Pixel::default(); (size.width * size.height) as usize];
        renderer.render(&mut pixels, size.width as usize);
        out = Some((pixels, size.width, size.height));
    });
    out
}
