use cfonts::{render, Colors, Fonts, Options};
use colored::Colorize;
use rodio::{source::SineWave, OutputStream, OutputStreamHandle, Sink, Source};
use std::io::{self, Write};
use std::thread;
use std::time::{Duration, Instant};

const FOCUS_DURATION: u64 = 60 * 25;
const BREAK_DURATION: u64 = 60 * 5;

#[derive(PartialEq)]
enum Mode {
    Focus,
    Break,
}

impl Mode {
    fn duration(&self) -> u64 {
        match self {
            Mode::Focus => FOCUS_DURATION,
            Mode::Break => BREAK_DURATION,
        }
    }

    fn display(&self, round: u32, remaining: u64) {
        let (label, font_color) = match self {
            Mode::Focus => ("FOCUS".red(), Colors::Red),
            Mode::Break => ("BREAK".green(), Colors::Green),
        };

        println!(
            "{} : {}\n",
            format!("Round {round}").blue().bold(),
            label.bold()
        );

        let output = render(Options {
            text: format!("{:02}:{:02}", remaining / 60, remaining % 60),
            font: Fonts::FontBlock,
            colors: vec![font_color],
            spaceless: true,
            ..Options::default()
        });
        println!("{}", output.text);
    }
}

const G4: f32 = 392.00;
const C5: f32 = 523.25;
const E5: f32 = 659.25;
const G5: f32 = 783.99;
const B5: f32 = 987.77;

struct BellTone {
    wave: SineWave,
    sample_idx: u64,
    total_samples: u64,
    volume: f32,
}

impl BellTone {
    fn new(freq: f32, duration_ms: u64, volume: f32) -> Self {
        let wave = SineWave::new(freq);
        let total_samples = (wave.sample_rate() as u64 * duration_ms) / 1000;
        Self {
            wave,
            sample_idx: 0,
            total_samples,
            volume,
        }
    }
}

impl Iterator for BellTone {
    type Item = f32;

    fn next(&mut self) -> Option<Self::Item> {
        if self.sample_idx >= self.total_samples {
            return None;
        }

        let sample = self.wave.next()?;
        let progress = self.sample_idx as f32 / self.total_samples as f32;
        self.sample_idx += 1;

        let attack = (progress * 25.0).min(1.0);
        let decay = (1.0 - progress).powi(2);

        Some(sample * self.volume * attack * decay)
    }
}

impl Source for BellTone {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> u16 {
        self.wave.channels()
    }

    fn sample_rate(&self) -> u32 {
        self.wave.sample_rate()
    }

    fn total_duration(&self) -> Option<Duration> {
        let ms = (self.total_samples * 1000) / self.wave.sample_rate() as u64;
        Some(Duration::from_millis(ms))
    }
}

fn play_chime(stream_handle: Option<&OutputStreamHandle>, mode: &Mode) {
    let Some(handle) = stream_handle else {
        return;
    };
    let Ok(sink) = Sink::try_new(handle) else {
        return;
    };

    let notes: &[(f32, u64)] = if mode == &Mode::Break {
        &[(C5, 160), (E5, 160), (G5, 160), (B5, 550)]
    } else {
        &[(G4, 220), (C5, 550)]
    };

    for &(freq, duration_ms) in notes {
        sink.append(BellTone::new(freq, duration_ms, 0.35));
    }

    sink.detach();
}

fn main() {
    let audio = OutputStream::try_default().ok();
    if audio.is_none() {
        eprintln!("[WARNUNG] Töne können auf diesem Gerät nicht abgespielt werden.");
        thread::sleep(Duration::from_secs(2));
    }
    let stream_handle = audio.as_ref().map(|(_, handle)| handle);

    let mut mode = Mode::Focus;
    let mut start_time = Instant::now();
    let mut round = 1;

    loop {
        print!("\x1B[2J\x1B[1;1H");
        io::stdout().flush().expect("[FEHLER] Std konnte nicht geleert werden!");

        let mut elapsed = start_time.elapsed().as_secs();
        if elapsed >= mode.duration() {
            start_time = Instant::now();
            elapsed = 0;
            mode = match mode {
                Mode::Focus => {
                    Mode::Break
                }
                Mode::Break => {
                    round += 1;
                    Mode::Focus
                }
            };

            play_chime(stream_handle, &mode);
        }

        let remaining = mode.duration().saturating_sub(elapsed);
        mode.display(round, remaining);
        thread::sleep(Duration::from_secs(1));
    }
}
