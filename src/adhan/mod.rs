//! الأذان: الخطة (plan) والجدولة والمنصات.
//!
//! - `plan` — الأصوات وحساب الخطة، Rust خالص وقابل للاختبار.
//! - `platform` — واجهة واحدة لكل منصة (أندرويد / ويب / لينكس).
//! - `android` — جسر الـJNI لأندرويد بس.

#[cfg(target_os = "android")]
mod android;
mod plan;
mod platform;

pub use plan::*;
pub use platform::*;
