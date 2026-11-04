//! The comparison run: the same voice and key path as the Tauri app, in a bare window with no
//! webview, to separate the webview's cost from everything else.

use std::num::NonZeroU32;
use std::rc::Rc;
use std::sync::Arc;

use softbuffer::{Context, Surface};
use ui_tech_core::engine::prepare_process;
use ui_tech_core::{Config, Spike};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

const BACKGROUND: u32 = 0x0020_2428;

fn midi_of(key: KeyCode) -> Option<u8> {
    match key {
        KeyCode::KeyA => Some(60),
        KeyCode::KeyS => Some(62),
        KeyCode::KeyD => Some(64),
        KeyCode::KeyF => Some(65),
        KeyCode::KeyG => Some(67),
        KeyCode::KeyH => Some(69),
        KeyCode::KeyJ => Some(71),
        _ => None,
    }
}

struct App {
    spike: Arc<Spike>,
    window: Option<Rc<Window>>,
    surface: Option<Surface<Rc<Window>, Rc<Window>>>,
    presses: usize,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let attrs = Window::default_attributes()
            .with_title("Bare window test: press A S D F G H J (0)");
        let window = Rc::new(event_loop.create_window(attrs).expect("create window"));
        let context = Context::new(window.clone()).expect("softbuffer context");
        self.surface = Some(Surface::new(&context, window.clone()).expect("softbuffer surface"));
        window.request_redraw();
        self.window = Some(window);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::RedrawRequested => self.paint(),
            WindowEvent::KeyboardInput { event, .. } if !event.repeat => {
                let PhysicalKey::Code(code) = event.physical_key else { return };
                let Some(midi) = midi_of(code) else { return };
                match event.state {
                    ElementState::Pressed => {
                        self.spike.note_on(midi);
                        self.presses += 1;
                        if let Some(w) = &self.window {
                            w.set_title(&format!(
                                "Bare window test: press A S D F G H J ({})",
                                self.presses
                            ));
                        }
                    }
                    ElementState::Released => self.spike.note_off(midi),
                }
            }
            _ => {}
        }
    }
}

impl App {
    /// A Wayland window only appears once a buffer is attached.
    fn paint(&mut self) {
        let (Some(window), Some(surface)) = (&self.window, &mut self.surface) else {
            return;
        };
        let size = window.inner_size();
        let (Some(w), Some(h)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else {
            return;
        };
        surface.resize(w, h).expect("resize");
        let mut buffer = surface.buffer_mut().expect("buffer");
        buffer.fill(BACKGROUND);
        buffer.present().expect("present");
    }
}

fn main() {
    prepare_process();
    let config = match Config::from_args() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };
    let spike = match Spike::start(config) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    };
    let event_loop = EventLoop::new().expect("event loop");
    let mut app = App { spike, window: None, surface: None, presses: 0 };
    event_loop.run_app(&mut app).expect("run");
}
