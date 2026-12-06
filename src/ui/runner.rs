use std::cell::RefCell;
use std::num::NonZeroU32;
use std::rc::Rc;
use std::time::{Duration, Instant};

use anyhow::Result;
use egui::{ViewportBuilder, ViewportId};
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::platform::run_on_demand::EventLoopExtRunOnDemand;
use winit::window::{Window, WindowId};

use super::raster::Rasterizer;

pub trait App {
    fn ui(&mut self, root: &mut egui::Ui);
}

struct Gfx {
    window: Rc<Window>,
    surface: softbuffer::Surface<Rc<Window>, Rc<Window>>,
    state: egui_winit::State,
}

struct Runner<A: App> {
    ctx: egui::Context,
    builder: ViewportBuilder,
    app: A,
    gfx: Option<Gfx>,
    raster: Rasterizer,
    info: egui::ViewportInfo,
    next_repaint: Option<Instant>,
    shown: bool,
    exit: bool,
}

impl<A: App> Runner<A> {
    fn paint(&mut self, event_loop: &ActiveEventLoop) {
        let Some(gfx) = self.gfx.as_mut() else { return };
        let window = gfx.window.clone();

        egui_winit::update_viewport_info(&mut self.info, &self.ctx, &window, false);
        let mut input = gfx.state.take_egui_input(&window);
        input.viewports.insert(ViewportId::ROOT, self.info.clone());

        let app = &mut self.app;
        let output = self.ctx.run_ui(input, |ui| app.ui(ui));
        gfx.state
            .handle_platform_output(&window, output.platform_output);

        let mut textures_delta = output.textures_delta;
        self.raster.update_textures(&textures_delta);
        let size = window.inner_size();
        if let (Some(w), Some(h)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) {
            let primitives = self
                .ctx
                .tessellate(super::sdf::convert(output.shapes), output.pixels_per_point);
            if gfx.surface.resize(w, h).is_ok()
                && let Ok(mut buffer) = gfx.surface.buffer_mut()
            {
                let clear = self.ctx.global_style().visuals.panel_fill;
                self.raster.paint(
                    &mut buffer,
                    w.get() as usize,
                    h.get() as usize,
                    output.pixels_per_point,
                    clear,
                    &primitives,
                );
                let _ = buffer.present();
            }
        }
        self.raster.free_textures(&textures_delta);
        textures_delta.clear();
        if !self.shown {
            set_cloaked(&window, false);
            window.focus_window();
            self.shown = true;
        }

        let mut repaint = Duration::MAX;
        for (id, viewport) in output.viewport_output {
            if id != ViewportId::ROOT {
                continue;
            }
            repaint = repaint.min(viewport.repaint_delay);
            let mut actions = Vec::new();
            egui_winit::process_viewport_commands(
                &self.ctx,
                &mut self.info,
                viewport.commands,
                &window,
                &mut actions,
            );
        }
        if self
            .info
            .events
            .iter()
            .any(|e| matches!(e, egui::ViewportEvent::Close))
        {
            self.close(event_loop);
            return;
        }
        self.next_repaint = match repaint {
            Duration::ZERO => {
                window.request_redraw();
                None
            }
            d if d < Duration::from_secs(3600) => Some(Instant::now() + d),
            _ => None,
        };
    }
}

impl<A: App> Runner<A> {
    fn close(&mut self, event_loop: &ActiveEventLoop) {
        self.exit = true;
        self.gfx = None;
        event_loop.exit();
    }
}

impl<A: App> ApplicationHandler for Runner<A> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.gfx.is_some() {
            return;
        }
        let builder = self.builder.clone().with_visible(false).with_active(false);
        let window = match egui_winit::create_window(&self.ctx, event_loop, &builder) {
            Ok(w) => Rc::new(w),
            Err(e) => {
                log::error!("[UI] Failed to create window: {e}");
                event_loop.exit();
                return;
            }
        };

        if let Some(monitor) = window
            .current_monitor()
            .or_else(|| event_loop.primary_monitor())
        {
            let (m, ms, ws) = (monitor.position(), monitor.size(), window.outer_size());
            let x = m.x + (ms.width as i32 - ws.width as i32) / 2;
            let y = m.y + (ms.height as i32 - ws.height as i32) / 2;
            window.set_outer_position(winit::dpi::PhysicalPosition::new(x, y));
        }

        let context = match softbuffer::Context::new(window.clone()) {
            Ok(c) => c,
            Err(e) => {
                log::error!("[UI] softbuffer context: {e}");
                event_loop.exit();
                return;
            }
        };
        let surface = match softbuffer::Surface::new(&context, window.clone()) {
            Ok(s) => s,
            Err(e) => {
                log::error!("[UI] softbuffer surface: {e}");
                event_loop.exit();
                return;
            }
        };
        let state = egui_winit::State::new(
            self.ctx.clone(),
            ViewportId::ROOT,
            event_loop,
            Some(window.scale_factor() as f32),
            window.theme(),
            Some(4096),
        );
        egui_winit::update_viewport_info(&mut self.info, &self.ctx, &window, true);
        set_native_icons(&window);
        set_cloaked(&window, true);
        window.set_visible(true);
        self.gfx = Some(Gfx {
            window,
            surface,
            state,
        });
        self.paint(event_loop);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(gfx) = self.gfx.as_mut() else { return };
        let window = gfx.window.clone();
        if self.exit {
            return;
        }
        match &event {
            WindowEvent::RedrawRequested => {
                self.paint(event_loop);
                return;
            }
            WindowEvent::CloseRequested => {
                self.info.events.push(egui::ViewportEvent::Close);
                let _ = gfx.state.on_window_event(&window, &event);
                self.paint(event_loop);
                self.close(event_loop);
                return;
            }
            _ => {}
        }
        let response = gfx.state.on_window_event(&window, &event);
        if response.repaint
            || matches!(
                event,
                WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. }
            )
        {
            window.request_redraw();
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.exit {
            return;
        }
        match self.next_repaint {
            Some(at) if at <= Instant::now() => {
                self.next_repaint = None;
                if let Some(gfx) = &self.gfx {
                    gfx.window.request_redraw();
                }
                event_loop.set_control_flow(ControlFlow::Wait);
            }
            Some(at) => event_loop.set_control_flow(ControlFlow::WaitUntil(at)),
            None => event_loop.set_control_flow(ControlFlow::Wait),
        }
    }
}

pub fn run<A: App>(
    builder: ViewportBuilder,
    setup: impl FnOnce(&egui::Context),
    app: A,
) -> Result<()> {
    let ctx = egui::Context::default();
    setup(&ctx);
    let mut runner = Runner {
        ctx,
        builder,
        app,
        gfx: None,
        raster: Rasterizer::default(),
        info: egui::ViewportInfo::default(),
        next_repaint: None,
        shown: false,
        exit: false,
    };
    EVENT_LOOP.with(|cell| -> Result<()> {
        let mut slot = cell.borrow_mut();
        if slot.is_none() {
            *slot = Some(EventLoop::new()?);
        }
        slot.as_mut().unwrap().run_app_on_demand(&mut runner)?;
        Ok(())
    })?;
    drop(runner);
    Ok(())
}

fn set_cloaked(window: &Window, cloaked: bool) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
        use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
        const DWMWA_CLOAK: u32 = 13;
        if let Ok(handle) = window.window_handle()
            && let RawWindowHandle::Win32(h) = handle.as_raw()
        {
            let value: i32 = cloaked as i32;
            unsafe {
                DwmSetWindowAttribute(
                    h.hwnd.get() as _,
                    DWMWA_CLOAK,
                    (&value as *const i32).cast(),
                    4,
                );
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (window, cloaked);
    }
}

fn set_native_icons(window: &Window) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GetSystemMetrics, ICON_BIG, ICON_SMALL, IMAGE_ICON, LoadImageW, SM_CXICON, SM_CXSMICON,
            SendMessageW, WM_SETICON,
        };
        use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
        let Ok(handle) = window.window_handle() else {
            return;
        };
        let RawWindowHandle::Win32(h) = handle.as_raw() else {
            return;
        };
        let hwnd = h.hwnd.get() as _;
        let scale = window.scale_factor();
        unsafe {
            let instance = GetModuleHandleW(std::ptr::null());
            for (which, metric) in [(ICON_BIG, SM_CXICON), (ICON_SMALL, SM_CXSMICON)] {
                let size = (GetSystemMetrics(metric) as f64 * scale.max(1.0)).round() as i32;
                let icon = LoadImageW(instance, 1 as _, IMAGE_ICON, size, size, 0);
                if !icon.is_null() {
                    SendMessageW(hwnd, WM_SETICON, which as usize, icon as isize);
                }
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = window;
    }
}

thread_local! {
    static EVENT_LOOP: RefCell<Option<EventLoop<()>>> = const { RefCell::new(None) };
}
