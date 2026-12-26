//! One COM apartment owns the synthesizer. Plain text only, never XML or filenames.
use std::time::{Duration, Instant};
use windows::{
    core::{Result, BSTR},
    Win32::{Media::Speech::*, System::Com::*},
};
pub struct Speaker {
    voice: ISpeechVoice,
    tokens: ISpeechObjectTokens,
    pub names: Vec<String>,
}
impl Speaker {
    pub fn open() -> Result<Self> {
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            let voice: ISpeechVoice = CoCreateInstance(&SpVoice, None, CLSCTX_INPROC_SERVER)?;
            let tokens = voice.GetVoices(&BSTR::new(), &BSTR::new())?;
            let mut names = vec![];
            for i in 0..tokens.Count()? {
                let desc = tokens.Item(i)?.GetDescription(0)?.to_string();
                names.push(
                    desc.split(" Desktop")
                        .next()
                        .unwrap_or(&desc)
                        .trim_start_matches("Microsoft ")
                        .to_owned(),
                );
            }
            Ok(Self {
                voice,
                tokens,
                names,
            })
        }
    }
    fn select(&self, index: usize, volume: i32) -> Result<()> {
        unsafe {
            self.voice.putref_Voice(&self.tokens.Item(index as i32)?)?;
            self.voice.SetVolume(volume)
        }
    }
    pub fn say(
        &self,
        index: usize,
        volume: i32,
        text: &str,
        stop: impl Fn() -> bool,
    ) -> Result<&'static str> {
        self.select(index, volume)?;
        unsafe {
            let flags = SpeechVoiceSpeakFlags(SVSFIsNotXML.0 | SVSFlagsAsync.0);
            self.voice.Speak(&BSTR::from(text), flags)?;
            let start = Instant::now();
            while !self.voice.WaitUntilDone(75)?.as_bool() {
                if stop() || start.elapsed() > Duration::from_secs(50) {
                    self.voice.Speak(
                        &BSTR::new(),
                        SpeechVoiceSpeakFlags(flags.0 | SVSFPurgeBeforeSpeak.0),
                    )?;
                    return Ok("stopped");
                }
            }
        }
        Ok("spoken")
    }
    // Test both installed engines without making noise in the room.
    pub fn render_test(&self, i: usize, path: &str) -> Result<()> {
        self.select(i, 60)?;
        unsafe {
            let stream: ISpeechFileStream =
                CoCreateInstance(&SpFileStream, None, CLSCTX_INPROC_SERVER)?;
            stream.Open(&BSTR::from(path), SSFMCreateForWrite, false.into())?;
            self.voice.putref_AudioOutputStream(&stream)?;
            self.voice.Speak(
                &BSTR::from("Hello from Kotodama. Your timer has finished."),
                SVSFIsNotXML,
            )?;
            stream.Close()
        }
    }
}
