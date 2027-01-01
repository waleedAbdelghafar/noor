//! Renders the app UI off-screen to a PPM image (for previews on a machine
//! without a phone). Usage: shot <out.ppm> [home|quran|reader|adhkar|chapter|settings]

use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType, Rgb565Pixel};
use slint::platform::{Platform, PlatformError, WindowAdapter};
use std::rc::Rc;

struct TestPlatform {
    window: Rc<MinimalSoftwareWindow>,
}

impl Platform for TestPlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        Ok(self.window.clone())
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let out = args.next().unwrap_or_else(|| "shot.ppm".to_string());
    let screen = args.next().unwrap_or_else(|| "home".to_string());
    let width: u32 = 430;
    let height: u32 = 932;

    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    window.set_size(slint::PhysicalSize::new(width, height));
    slint::platform::set_platform(Box::new(TestPlatform { window: window.clone() }))
        .expect("platform already set");

    let ui = noor::App::new().expect("failed to build UI");
    noor::app::setup(&ui);

    match screen.as_str() {
        "quran" => ui.set_tab(1),
        "adhkar" => ui.set_tab(2),
        "settings" => ui.set_tab(3),
        "reader" => {
            ui.invoke_open_surah(2);
        }
        "chapter" => {
            ui.invoke_quick_open(0);
        }
        "cities" => {
            ui.set_tab(3);
            ui.invoke_open_city();
        }
        // شاشة الأذان: الصلوات الخمس وتصحيح الأذان تحتهم
        "adhan" => {
            ui.set_tab(3);
            ui.invoke_open_adhan();
        }
        // شاشة اختيار المؤذن: نفس اللي بتفتح من الإعدادات ← الأذان ← اسم الشيخ
        "voices" => {
            ui.set_tab(3);
            ui.invoke_open_adhan();
            ui.invoke_open_voices(0);
        }
        _ => ui.set_tab(0),
    }

    let mut buffer = vec![Rgb565Pixel::from_rgb(255, 255, 255); (width * height) as usize];
    for _ in 0..4 {
        slint::platform::update_timers_and_animations();
        window.request_redraw();
        window.draw_if_needed(|renderer| {
            renderer.render(&mut buffer, width as usize);
        });
        std::thread::sleep(std::time::Duration::from_millis(30));
    }

    let mut ppm = format!("P6\n{} {}\n255\n", width, height).into_bytes();
    for px in &buffer {
        ppm.push(px.red());
        ppm.push(px.green());
        ppm.push(px.blue());
    }
    std::fs::write(&out, ppm).expect("failed to write image");
    println!("wrote {}", out);
}
