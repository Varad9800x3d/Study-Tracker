//! The window. Everything is drawn on the processor and copied to the screen,
//! so no graphics card or driver support is needed.

use std::error::Error;
use std::num::NonZeroU32;
use std::rc::Rc;
use std::time::{Duration, Instant};

use egui_software_backend::{BufferMutRef, ColorFieldOrder, EguiSoftwareRender};
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Theme, Window, WindowId};

use crate::app::App;
use crate::desktop::{Request, Tray};

pub const TITLE: &str = "Study Tracker";
const FRAME: Duration = Duration::from_millis(15);

struct Screen {
    window: Rc<Window>,
    surface: softbuffer::Surface<Rc<Window>, Rc<Window>>,
    input: egui_winit::State,
    /// What the title bar was last told to look like.
    dark_title: Option<bool>,
}

struct Shell {
    ctx: egui::Context,
    app: App,
    renderer: EguiSoftwareRender,
    screen: Option<Screen>,
    wake_at: Option<Instant>,
    error: Option<String>,
    tray: Option<Tray>,
    /// Whether the window is hidden behind the tray icon.
    hidden: bool,
    /// When the icon's tooltip is next brought up to date.
    tooltip_at: Option<Instant>,
}

/// Uses the icon built into the .exe (see build.rs), picking the artwork drawn
/// for this screen's scaling.
#[cfg(windows)]
fn set_icons(window: &winit::window::Window) {
    use winit::platform::windows::{IconExtWindows, WindowExtWindows};
    use winit::window::Icon;

    let load = |base: f64| {
        let side = (base * window.scale_factor()).round() as u32;
        Icon::from_resource(1, Some(winit::dpi::PhysicalSize::new(side, side))).ok()
    };
    window.set_window_icon(load(16.0));
    window.set_taskbar_icon(load(32.0));
}

impl Shell {
    fn open_window(&self, event_loop: &ActiveEventLoop) -> Result<Screen, Box<dyn Error>> {
        let builder = egui::ViewportBuilder::default()
            .with_title(TITLE)
            .with_inner_size([1040.0, 720.0])
            .with_min_inner_size([760.0, 500.0])
            .with_clamp_size_to_monitor_size(true);
        let window = Rc::new(egui_winit::create_window(&self.ctx, event_loop, &builder)?);
        #[cfg(windows)]
        set_icons(&window);
        #[cfg(windows)]
        {
            use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
            if let Ok(handle) = window.window_handle()
                && let RawWindowHandle::Win32(handle) = handle.as_raw()
            {
                crate::desktop::set_owner(handle.hwnd.get());
            }
        }
        let context = softbuffer::Context::new(window.clone())?;
        let surface = softbuffer::Surface::new(&context, window.clone())?;
        let input = egui_winit::State::new(
            self.ctx.clone(),
            egui::ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            window.theme(),
            None,
        );
        window.request_redraw();
        Ok(Screen {
            window,
            surface,
            input,
            dark_title: None,
        })
    }

    /// Hides the window, leaving an icon to bring it back. False if Windows
    /// wouldn't show the icon, so the app can close as usual.
    fn hide_to_tray(&mut self) -> bool {
        let (Some(tray), Some(screen)) = (&mut self.tray, &self.screen) else {
            return false;
        };
        if !tray.show(&self.app.tooltip()) {
            return false;
        }
        screen.window.set_visible(false);
        self.hidden = true;
        self.tooltip_at = None;
        true
    }

    fn bring_back(&mut self) {
        self.hidden = false;
        if let Some(screen) = &self.screen {
            screen.window.set_visible(true);
            if screen.window.is_minimized() == Some(true) {
                screen.window.set_minimized(false);
            }
            screen.window.focus_window();
            screen.window.request_redraw();
        }
    }

    fn paint(&mut self) -> Result<(), Box<dyn Error>> {
        let Some(screen) = &mut self.screen else {
            return Ok(());
        };
        let size = screen.window.inner_size();
        let (Some(width), Some(height)) =
            (NonZeroU32::new(size.width), NonZeroU32::new(size.height))
        else {
            return Ok(()); // minimised
        };

        let raw_input = screen.input.take_egui_input(&screen.window);
        let app = &mut self.app;
        let output = self.ctx.run_ui(raw_input, |ui| app.ui(ui));
        screen
            .input
            .handle_platform_output(&screen.window, output.platform_output);
        let delay = output
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .map(|v| v.repaint_delay);
        let primitives = self
            .ctx
            .tessellate(output.shapes, output.pixels_per_point);

        let dark = crate::theme::colors().dark;
        if screen.dark_title != Some(dark) {
            let title = if dark { Theme::Dark } else { Theme::Light };
            screen.window.set_theme(Some(title));
            screen.dark_title = Some(dark);
        }

        screen.surface.resize(width, height)?;
        let mut buffer = screen.surface.buffer_mut()?;
        buffer.fill(0);
        self.renderer.render(
            &mut BufferMutRef::new(
                bytemuck::cast_slice_mut(&mut buffer),
                width.get() as usize,
                height.get() as usize,
            ),
            &primitives,
            &output.textures_delta,
            output.pixels_per_point,
        );
        buffer.present()?;

        // Sleep until something happens, so an idle window uses no processor time.
        match delay {
            // Animations ask for another frame at once; sixty a second is plenty.
            Some(d) => self.wake_at = Instant::now().checked_add(d.max(FRAME)),
            None => self.wake_at = None,
        }
        Ok(())
    }
}

impl ApplicationHandler<Request> for Shell {
    fn user_event(&mut self, event_loop: &ActiveEventLoop, request: Request) {
        match request {
            Request::Open => self.bring_back(),
            Request::Quit => {
                self.app.save_now();
                event_loop.exit();
            }
        }
    }

    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.screen.is_some() {
            return;
        }
        match self.open_window(event_loop) {
            Ok(screen) => self.screen = Some(screen),
            Err(e) => {
                self.error = Some(format!("Couldn't open the window: {e}"));
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => {
                self.app.save_now();
                if !(self.app.data.close_to_tray && self.hide_to_tray()) {
                    event_loop.exit();
                }
            }
            WindowEvent::RedrawRequested if self.hidden => {}
            WindowEvent::RedrawRequested => {
                if let Err(e) = self.paint() {
                    self.error = Some(format!("Couldn't draw the window: {e}"));
                    event_loop.exit();
                }
                // Once the window is drawn, so a slow taskbar never holds it up.
                if let Some(tray) = &mut self.tray {
                    tray.hide();
                }
            }
            other => {
                // Panels settle their sizes a frame after the window changes.
                if matches!(other, WindowEvent::Resized(_)) {
                    self.wake_at = Instant::now().checked_add(FRAME * 3);
                }
                if let Some(screen) = &mut self.screen
                    && screen.input.on_window_event(&screen.window, &other).repaint
                {
                    screen.window.request_redraw();
                }
            }
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.hidden {
            // Nothing to draw, and the timer is worked out from the clock. Only
            // the icon's tooltip has to keep up with it, and with midnight.
            let now = Instant::now();
            if self.tooltip_at.is_none_or(|at| at <= now) {
                if let Some(tray) = &mut self.tray {
                    tray.update(&self.app.tooltip());
                }
                let seconds = if self.app.timing() { 10 } else { 60 };
                self.tooltip_at = now.checked_add(Duration::from_secs(seconds));
            }
            event_loop.set_control_flow(match self.tooltip_at {
                Some(at) => ControlFlow::WaitUntil(at),
                None => ControlFlow::Wait,
            });
            return;
        }
        if let Some(at) = self.wake_at
            && at <= Instant::now()
        {
            self.wake_at = None;
            if let Some(screen) = &self.screen {
                screen.window.request_redraw();
            }
        }
        event_loop.set_control_flow(match self.wake_at {
            Some(at) => ControlFlow::WaitUntil(at),
            None => ControlFlow::Wait,
        });
    }
}

pub fn run(ctx: egui::Context, app: App) -> Result<(), String> {
    let event_loop = EventLoop::<Request>::with_user_event()
        .build()
        .map_err(|e| format!("Couldn't start: {e}"))?;
    let proxy = event_loop.create_proxy();
    let tray = Tray::new(&app.folder(), move |request| {
        let _ = proxy.send_event(request);
    });
    let mut shell = Shell {
        ctx,
        app,
        renderer: EguiSoftwareRender::new(ColorFieldOrder::Bgra),
        screen: None,
        wake_at: None,
        error: None,
        tray,
        hidden: false,
        tooltip_at: None,
    };
    event_loop
        .run_app(&mut shell)
        .map_err(|e| format!("The window stopped unexpectedly: {e}"))?;
    match shell.error {
        Some(e) => Err(e),
        None => Ok(()),
    }
}

#[cfg(windows)]
pub fn message_box(text: &str) {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBoxW(
            window: *mut core::ffi::c_void,
            text: *const u16,
            caption: *const u16,
            kind: u32,
        ) -> i32;
    }
    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let (text, caption) = (wide(text), wide(TITLE));
    const WARNING_ICON: u32 = 0x30;
    // SAFETY: both strings are null-terminated and outlive the call.
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            caption.as_ptr(),
            WARNING_ICON,
        )
    };
}

#[cfg(not(windows))]
pub fn message_box(text: &str) {
    eprintln!("{TITLE}: {text}");
}
