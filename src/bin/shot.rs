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


/// يرسم إطار واحد ويخلّي التخطيط يتحدّث — الشاشات اللي بتعمل أكتر من خطوة
/// (زي «أكمل القراءة») بتحتاج كذا إطار بين الخطوات.
fn frame(window: &MinimalSoftwareWindow, buffer: &mut [Rgb565Pixel], width: u32) {
    slint::platform::update_timers_and_animations();
    window.request_redraw();
    window.draw_if_needed(|renderer| {
        renderer.render(buffer, width as usize);
    });
    std::thread::sleep(std::time::Duration::from_millis(30));
}

fn pump(window: &MinimalSoftwareWindow, buffer: &mut [Rgb565Pixel], width: u32, n: usize) {
    for _ in 0..n {
        frame(window, buffer, width);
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

    let mut buffer = vec![Rgb565Pixel::from_rgb(255, 255, 255); (width * height) as usize];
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
        // «أكمل القراءة»: علّم آية في نص سورة البقرة، اقفل، وارجع من الرئيسية
        "resume" => {
            ui.invoke_open_surah(2);
            pump(&window, &mut buffer, width, 6);
            println!("open surah 2: scroll={}", ui.get_reader_scroll());
            ui.set_reader_scroll(20000.0);
            pump(&window, &mut buffer, width, 6);
            println!("after scrolling down: scroll={}", ui.get_reader_scroll());
            ui.invoke_mark_ayah(7);
            pump(&window, &mut buffer, width, 3);
            ui.invoke_close_reader();
            pump(&window, &mut buffer, width, 3);
            ui.invoke_resume();
            pump(&window, &mut buffer, width, 8);
            println!("after resume: scroll={}", ui.get_reader_scroll());
            // العلامة الذهبية للآية المحفوظة لازم تكون في الشاشة اللي فتحت.
            // لو القارئ فتح على آخر السورة، العلامة تكون بعيدة فوق ومش موجودة.
            let mut gold = 0;
            for y in 110..(height - 80) {
                for x in (width - 20)..width {
                    let px = &buffer[(y * width + x) as usize];
                    let (r, g, b) = (px.red() as i32, px.green() as i32, px.blue() as i32);
                    if (r - 0xBC).abs() < 26 && (g - 0x9A).abs() < 26 && (b - 0x4F).abs() < 26 {
                        gold += 1;
                    }
                }
            }
            println!("gold pixels of the saved verse on screen: {gold}");
            if gold < 40 {
                eprintln!("RESUME WRONG: the saved verse is not on screen after أكمل القراءة");
                std::process::exit(1);
            }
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

    for _ in 0..4 {
        frame(&window, &mut buffer, width);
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
