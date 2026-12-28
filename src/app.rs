//! Window, input, walking and flying.

use crate::audio::{Audio, Scene};
use crate::gfx::{Camera, Env, Gpu, Renderer};
use crate::trees::{self, Library};
use crate::util::smooth;
use crate::world::{World, log};
use crate::{ViewArgs, capture, quality};
use anyhow::{Context, Result};
use glam::{UVec2, Vec2, Vec3};
use std::collections::HashSet;
use std::sync::Arc;
use std::time::Instant;
use winit::application::ApplicationHandler;
use winit::event::{DeviceEvent, DeviceId, ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{CursorGrabMode, Window, WindowId};

struct State {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    gpu: Gpu,
    r: Renderer,
}

struct App {
    args: ViewArgs,
    lib: Library,
    world: World,
    cam: Camera,
    env: Env,
    state: Option<State>,
    keys: HashSet<KeyCode>,
    grabbed: bool,
    walk: bool,
    overlay: bool,
    fall: f32,
    stride: f32,
    speed: f32,
    day_speed: f32,
    last: Instant,
    fps: f32,
    text_at: Instant,
    error: Option<anyhow::Error>,
    audio: Option<Audio>,
}

pub fn run(args: ViewArgs) -> Result<()> {
    let lib = trees::grow_library();
    let world = World::generate(args.seed, &lib);
    log(&format!("seed {} hash {}", world.seed, world.hash));
    let cams = capture::cameras(&world);
    let cam = cams.iter().find(|c| c.0 == "street").or(cams.iter().find(|c| c.0 == "river")).unwrap().1;
    let el = EventLoop::new().context("no display to open a window on")?;
    el.set_control_flow(ControlFlow::Poll);
    let env = Env { hour: args.hour, wet: args.rain, wind: args.wind, time: 0.0, damp: args.damp };
    let mut app = App {
        args,
        lib,
        world,
        cam,
        env,
        state: None,
        keys: HashSet::new(),
        grabbed: false,
        walk: true,
        overlay: true,
        fall: 0.0,
        stride: 0.0,
        speed: 1.0,
        day_speed: 0.0,
        last: Instant::now(),
        fps: 0.0,
        text_at: Instant::now(),
        error: None,
        audio: Audio::open(),
    };
    println!(
        "WASD move, mouse look, Shift faster, Space/C up/down, F walk or fly, H overlay, T day cycle, R rain, wheel fly speed, Esc release or quit"
    );
    el.run_app(&mut app)?;
    app.error.map_or(Ok(()), Err)
}

impl App {
    fn open(&mut self, el: &ActiveEventLoop) -> Result<State> {
        let size = capture::parse_size(&self.args.size)?;
        let attr = Window::default_attributes()
            .with_title("onekm")
            .with_inner_size(winit::dpi::PhysicalSize::new(size.x, size.y));
        let window = Arc::new(el.create_window(attr)?);
        let instance = Gpu::instance(Some(el.owned_display_handle()));
        let surface = instance.create_surface(window.clone())?;
        let gpu = Gpu::new(instance, Some(&surface))?;
        log(&gpu.name());
        let caps = surface.get_capabilities(&gpu.adapter);
        let format = caps.formats.iter().copied().find(|f| *f != f.remove_srgb_suffix()).unwrap_or(caps.formats[0]);
        let s = window.inner_size();
        let mut config = surface
            .get_default_config(&gpu.adapter, s.width.max(1), s.height.max(1))
            .context("surface not supported")?;
        config.format = format;
        config.present_mode = wgpu::PresentMode::AutoVsync;
        surface.configure(&gpu.device, &config);
        let q = quality(self.args.quality.as_deref(), gpu.integrated())?;
        let r = Renderer::new(&gpu, &self.world, &self.lib, q, format);
        Ok(State { window, surface, config, gpu, r })
    }

    fn grab(&mut self, on: bool) {
        if let Some(s) = &self.state {
            if on {
                let _ = s
                    .window
                    .set_cursor_grab(CursorGrabMode::Locked)
                    .or_else(|_| s.window.set_cursor_grab(CursorGrabMode::Confined));
            } else {
                let _ = s.window.set_cursor_grab(CursorGrabMode::None);
            }
            s.window.set_cursor_visible(!on);
            self.grabbed = on;
        }
    }

    fn step(&mut self, dt: f32) {
        let key = |k| self.keys.contains(&k);
        let axis = |a, b| key(a) as i32 as f32 - key(b) as i32 as f32;
        let f = self.cam.dir();
        let flat = Vec3::new(self.cam.yaw.cos(), 0.0, self.cam.yaw.sin());
        let right = Vec3::new(-flat.z, 0.0, flat.x);
        let fast = key(KeyCode::ShiftLeft);
        let mv = Vec2::new(axis(KeyCode::KeyD, KeyCode::KeyA), axis(KeyCode::KeyW, KeyCode::KeyS));
        self.env.time += dt;
        self.env.hour = (self.env.hour + dt * self.day_speed).rem_euclid(24.0);
        if self.walk {
            let mut p = Vec2::new(self.cam.pos.x, self.cam.pos.z);
            let mut dir = right * mv.x + flat * mv.y;
            if dir.length_squared() > 0.0 {
                dir = dir.normalize();
            }
            let v = if fast { 4.6 } else { 1.5 };
            p += Vec2::new(dir.x, dir.z) * v * dt;
            p = p.clamp(Vec2::splat(-497.0), Vec2::splat(497.0));
            let feet = self.cam.pos.y - 1.68;
            p = self.world.collide(p, feet);
            let floor = self.world.footing(p, feet);
            self.stride += dir.length() * v * dt;
            let bob = (self.stride * 4.2).sin() * 0.018 * dir.length();
            // Fall under gravity, climb smoothly.
            if feet > floor + 0.35 {
                self.fall += 9.81 * dt;
                self.cam.pos.y -= self.fall * dt;
            } else {
                self.fall = 0.0;
                let k = 1.0 - (-dt * 12.0).exp();
                self.cam.pos.y += (floor + 1.68 + bob - self.cam.pos.y) * k;
            }
            self.cam.pos.x = p.x;
            self.cam.pos.z = p.y;
        } else {
            let up = axis(KeyCode::Space, KeyCode::KeyC);
            let v = 9.0 * self.speed * if fast { 6.0 } else { 1.0 };
            self.cam.pos += (right * mv.x + f * mv.y + Vec3::Y * up) * v * dt;
            self.cam.pos = self.cam.pos.clamp(Vec3::new(-620.0, -20.0, -620.0), Vec3::new(620.0, 700.0, 620.0));
            let g = self.world.ground(Vec2::new(self.cam.pos.x, self.cam.pos.z)) + 0.08;
            self.cam.pos.y = self.cam.pos.y.max(g);
        }
    }

    /// Sound sources around the listener, read from the same maps as the picture.
    fn listen(&self) -> Scene {
        let (w, c) = (&self.world, self.cam.pos);
        let p = Vec2::new(c.x, c.z);
        let i = w.terrain.h.index(p);
        let above = (c.y - w.ground(p)).max(0.0);
        let near = (-above / 25.0).exp();
        let roof = w.indoor(p);
        let inside = roof[0] > 0.5 && c.y < roof[1];
        let fire = w
            .lamps
            .iter()
            .filter(|l| l.portal < 0.5 && !l.night_only && l.radius > 7.0)
            .map(|l| l.pos.distance(c))
            .fold(f32::MAX, f32::min);
        let feet = c.y - 1.68;
        let floor = if w.footing(p, feet) > w.ground(p) + 0.02 {
            if inside { 3 } else { 2 }
        } else if w.maps.way[i][2] > 120 {
            5
        } else if w.maps.canopy.d[i] > 0.4 {
            4
        } else if w.maps.path.d[i] < 0.0 || w.terrain.alluvium.d[i] > 0.5 {
            1
        } else {
            0
        };
        let herd = |lo: usize, hi: usize| {
            let d = w.beasts.iter().filter(|b| b.kind >= lo && b.kind < hi).map(|b| b.pos.distance(c)).fold(f32::MAX, f32::min);
            (-d / 45.0).exp()
        };
        let day = (self.env.hour - 6.0).min(20.0 - self.env.hour);
        Scene {
            wind: self.env.wind * (0.5 + 0.5 * smooth(0.0, 60.0, above)),
            water: (-w.terrain.water_dist.d[i].max(0.0) / 16.0).exp() * near,
            rain: self.env.wet,
            night: 1.0 - smooth(-0.6, 0.6, day),
            canopy: w.maps.canopy.d[i] * near,
            meadow: (1.0 - w.maps.canopy.d[i]) * near,
            indoor: inside as u8 as f32,
            fire: if inside { smooth(9.0, 1.5, fire) } else { 0.0 },
            steps: if self.walk { (self.stride / 0.75) as u32 } else { 0 },
            floor,
            sheep: herd(8, 11),
            cows: herd(11, 13),
            hamlet: (-w.places.get("church").map_or(400.0, |s| s.pos.distance(c)) / 260.0).exp(),
        }
    }

    fn redraw(&mut self) {
        let dt = self.last.elapsed().as_secs_f32().min(0.1);
        self.last = Instant::now();
        self.fps += (1.0 / dt.max(1e-4) - self.fps) * 0.05;
        self.step(dt);
        if let Some(a) = &self.audio {
            a.set(self.listen());
        }
        let Some(s) = &mut self.state else { return };
        use wgpu::CurrentSurfaceTexture as C;
        let frame = match s.surface.get_current_texture() {
            C::Success(f) | C::Suboptimal(f) => f,
            C::Outdated | C::Lost => {
                s.surface.configure(&s.gpu.device, &s.config);
                return;
            }
            _ => return,
        };
        if self.overlay && self.text_at.elapsed().as_secs_f32() > 0.25 {
            self.text_at = Instant::now();
            let p = self.cam.pos;
            s.r.set_text(&format!(
                "seed {}  {:.0} fps  {:.1} {:.1} {:.1}  {:02}:{:02}",
                self.world.seed,
                self.fps,
                p.x,
                p.y,
                p.z,
                self.env.hour as u32,
                (self.env.hour.fract() * 60.0) as u32
            ));
        }
        let view = frame.texture.create_view(&Default::default());
        s.r.draw(
            &self.world,
            &self.lib,
            &self.cam,
            &self.env,
            &view,
            UVec2::new(s.config.width, s.config.height),
            self.overlay,
        );
        s.window.pre_present_notify();
        s.gpu.queue.present(frame);
        s.window.request_redraw();
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.state.is_some() {
            return;
        }
        match self.open(el) {
            Ok(s) => {
                s.window.request_redraw();
                self.state = Some(s);
                self.last = Instant::now();
            }
            Err(e) => {
                self.error = Some(e);
                el.exit();
            }
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, ev: WindowEvent) {
        match ev {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::Resized(s) => {
                if let Some(st) = &mut self.state {
                    st.config.width = s.width.max(1);
                    st.config.height = s.height.max(1);
                    st.surface.configure(&st.gpu.device, &st.config);
                }
            }
            WindowEvent::Focused(false) => {
                self.keys.clear();
                self.grab(false);
            }
            WindowEvent::MouseInput { state: ElementState::Pressed, button: MouseButton::Left, .. } => self.grab(true),
            WindowEvent::MouseWheel { delta, .. } => {
                let y = match delta {
                    winit::event::MouseScrollDelta::LineDelta(_, y) => y,
                    winit::event::MouseScrollDelta::PixelDelta(p) => p.y as f32 / 40.0,
                };
                self.speed = (self.speed * 1.2f32.powf(y)).clamp(0.02, 12.0);
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let PhysicalKey::Code(k) = event.physical_key else { return };
                if event.state == ElementState::Released {
                    self.keys.remove(&k);
                    return;
                }
                if event.repeat {
                    return;
                }
                self.keys.insert(k);
                match k {
                    KeyCode::Escape if self.grabbed => self.grab(false),
                    KeyCode::Escape => el.exit(),
                    KeyCode::KeyF => {
                        self.walk = !self.walk;
                        self.fall = 0.0;
                    }
                    KeyCode::KeyH => self.overlay = !self.overlay,
                    KeyCode::KeyT => self.day_speed = if self.day_speed > 0.0 { 0.0 } else { 0.05 },
                    KeyCode::KeyR => self.env.wet = if self.env.wet > 0.5 { 0.0 } else { 0.9 },
                    _ => {}
                }
            }
            WindowEvent::RedrawRequested => self.redraw(),
            _ => {}
        }
    }

    fn device_event(&mut self, _: &ActiveEventLoop, _: DeviceId, ev: DeviceEvent) {
        if let DeviceEvent::MouseMotion { delta } = ev
            && self.grabbed
        {
            self.cam.yaw += delta.0 as f32 * 0.0022;
            self.cam.pitch = (self.cam.pitch - delta.1 as f32 * 0.0022).clamp(-1.54, 1.54);
        }
    }
}
