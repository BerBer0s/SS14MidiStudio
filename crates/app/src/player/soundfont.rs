use std::sync::{Arc, mpsc};
use std::io::{BufReader, Cursor};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use rustysynth::{SoundFont, Synthesizer, SynthesizerSettings};
use super::Shared;

pub const BANK: &str = "SS14 · GeneralUser GS";

pub struct Synth {
    _stream: cpal::Stream,
    tx: mpsc::Sender<Option<[u8; 3]>>,
}

fn load(name: &str, rate: u32) -> Result<Synthesizer, Box<dyn std::error::Error>> {
    let font = if let Some(path) = name.strip_prefix("SF2: ") {
        SoundFont::new(&mut BufReader::new(std::fs::File::open(path)?))?
    } else {
        SoundFont::new(&mut Cursor::new(include_bytes!("../../soundfonts/GeneralUser-GS.sf2").as_slice()))?
    };
    Ok(Synthesizer::new(&Arc::new(font), &SynthesizerSettings::new(rate as i32))?)
}

impl Synth {
    pub fn new(name: &str, shared: Arc<Shared>) -> Result<Self, Box<dyn std::error::Error>> {
        let device = cpal::default_host().default_output_device().ok_or("No audio device")?;
        let cfg = device.default_output_config()?;
        let channels = cfg.channels() as usize;
        if cfg.sample_format() != cpal::SampleFormat::F32 { return Err("Expected float audio output".into()); }
        let mut synth = load(name, cfg.sample_rate().0)?;
        let (tx,rx) = mpsc::channel::<Option<[u8; 3]>>();
        let stream = device.build_output_stream(&cfg.into(), move |buf: &mut [f32], _| {
            let mut left = [0.0; 128];
            let mut right = [0.0; 128];
            for chunk in buf.chunks_mut(128 * channels) {
                for msg in rx.try_iter() {
                    if let Some([status,a,b]) = msg {
                        synth.process_midi_message((status & 15) as i32, (status & 240) as i32, a as i32, b as i32);
                    } else { synth.reset(); }
                }
                let n = chunk.len() / channels;
                synth.render(&mut left[..n], &mut right[..n]);
                for (i,frame) in chunk.chunks_exact_mut(channels).enumerate() {
                    frame.fill(0.0);
                    if channels == 1 { frame[0] = (left[i]+right[i])*0.5; }
                    else { frame[0] = left[i]; frame[1] = right[i]; }
                }
            }
        }, move |err| *shared.error.lock().unwrap() = Some(err.to_string()), None)?;
        stream.play()?;
        Ok(Self { _stream: stream, tx })
    }

    pub fn reset(&self) { let _ = self.tx.send(None); }
    pub fn send(&self, bytes: &[u8]) {
        let _ = self.tx.send(Some([bytes[0],bytes[1],bytes.get(2).copied().unwrap_or(0)]));
    }
}
