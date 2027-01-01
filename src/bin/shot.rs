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

/// عدد البكسلات الذهبية (علامة الآية) في الإطار — على الشاشة كلها عشان
/// منعتمدش على مكان العلامة بالظبط.
fn gold(buffer: &[Rgb565Pixel], width: u32, height: u32) -> u32 {
    let mut n = 0;
    for y in 0..height {
        for x in 0..width {
            let px = &buffer[(y * width + x) as usize];
            let (r, g, b) = (px.red() as i32, px.green() as i32, px.blue() as i32);
            if (r - 0xBC).abs() < 26 && (g - 0x9A).abs() < 26 && (b - 0x4F).abs() < 26 {
                n += 1;
            }
        }
    }
    n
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
    // سؤال تحديد المدينة بيغطي الشاشة وبيعتّم اللي تحته، فبنقفله عشان الرسمة
    // تبان زي ما هي والفحص بالألوان يبقى دقيق.
    ui.set_locate_open(false);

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
            // الخطوات اللي المستخدم بيعملها: يزوّح، يعلّم آية، يقفل، يدوس «أكمل القراءة».
            // ملاحظة: الرسمة برّه المحاكي مش بتعمل قائمة قابلة للزحلقة، فالزحلقة نفسها
            // بترجع صفر هنا؛ الدليل الحقيقي للزحلقة من المحاكي (لقطات 46a–46e).
            ui.invoke_open_surah(2);
            pump(&window, &mut buffer, width, 6);
            println!("open surah 2: scroll={} gold={}", ui.get_reader_scroll(), gold(&buffer, width, height));
            ui.set_reader_scroll(20000.0);
            pump(&window, &mut buffer, width, 6);
            println!("after scrolling down: scroll={} gold={}", ui.get_reader_scroll(), gold(&buffer, width, height));
            ui.invoke_mark_ayah(7);
            pump(&window, &mut buffer, width, 3);
            println!("after mark ayah 7: scroll={} gold={}", ui.get_reader_scroll(), gold(&buffer, width, height));
            ui.invoke_close_reader();
            pump(&window, &mut buffer, width, 3);
            ui.invoke_resume();
            pump(&window, &mut buffer, width, 10);
            let g = gold(&buffer, width, height);
            println!("after resume: scroll={} gold={}", ui.get_reader_scroll(), g);
            // العلامة الذهبية للآية المحفوظة لازم تكون ظاهرة: «أكمل القراءة» بتبني
            // القائمة من الآية المحفوظة، وأول صف فيها هو «عرض الآيات السابقة».
            // (الزحلقة نفسها مش بتتجرّب هنا — دي بتتأكد على المحاكي في 46a–46e.)
            if g < 40 {
                eprintln!("RESUME WRONG: الآية المحفوظة مش أول حاجة في القارئ (gold={g})");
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
