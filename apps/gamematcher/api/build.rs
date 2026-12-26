//! Firmware settings come from the environment or a gitignored `.env`; see
//! `miniframework_build::Settings`. Values are never printed.
use miniframework_build::{bundled_web, certificate, firmware, fonts, Settings};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    // Glyph atlases for the board's screen, and the desktop's preview of it.
    fonts::generate(&fonts::hyperlegible(fonts::TEXT));

    certificate("GAMEMATCHER", "gamematcher");
    bundled_web();

    // Settings are compiled into firmware only; the desktop server reads its
    // own at run time.
    if !firmware() {
        return;
    }
    #[cfg(feature = "esp32")]
    embuild::espidf::sysenv::output();
    let mut settings = Settings::load("../../../../.env");
    settings.board("GAMEMATCHER");
    // A Brevo *API* key (xkeysib-...), not an SMTP key.
    let mail = settings.compile_in(
        "GAMEMATCHER_BREVO_API_KEY",
        &["BREVO_API_KEY", "BREVO_OTHER_KEY"],
    );
    if !mail && settings.mentions("BREVO_SMTP_KEY") {
        println!("cargo:warning=Only BREVO_SMTP_KEY is set; the board sends through Brevo's API and needs an API key (BREVO_API_KEY=xkeysib-...)");
    }
    settings.compile_in("GAMEMATCHER_MAIL_FROM", &["BREVO_SENDER"]);
    settings.compile_in("GAMEMATCHER_GATE_HOUSEHOLD_URL", &[]);
    settings.compile_in("GAMEMATCHER_GATE_PUBLIC_URL", &[]);
}
