//! Akış tabanlı, kübik (Catmull-Rom) örnekleme hızı dönüştürücü.
//! Cihaz 48 kHz değilse (ör. 44.1 kHz) devreye girer.

pub struct Resampler {
    /// Her çıkış örneği için girişte ilerlenecek miktar (in_rate / out_rate).
    step: f64,
    pos: f64,
    buf: Vec<f32>,
    passthrough: bool,
}

impl Resampler {
    pub fn new(in_rate: u32, out_rate: u32) -> Self {
        Resampler {
            step: in_rate as f64 / out_rate as f64,
            pos: 1.0,
            // İlk interpolasyon için bir örneklik geçmiş.
            buf: vec![0.0],
            passthrough: in_rate == out_rate,
        }
    }

    pub fn process(&mut self, input: &[f32], out: &mut Vec<f32>) {
        if self.passthrough {
            out.extend_from_slice(input);
            return;
        }
        self.buf.extend_from_slice(input);
        let b = &self.buf;
        while self.pos + 2.0 < b.len() as f64 {
            let i = self.pos as usize;
            let t = (self.pos - i as f64) as f32;
            let (y0, y1, y2, y3) = (b[i - 1], b[i], b[i + 1], b[i + 2]);
            let a = -0.5 * y0 + 1.5 * y1 - 1.5 * y2 + 0.5 * y3;
            let bb = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
            let c = -0.5 * y0 + 0.5 * y2;
            out.push(((a * t + bb) * t + c) * t + y1);
            self.pos += self.step;
        }
        let consumed = (self.pos as usize).saturating_sub(1);
        if consumed > 0 {
            self.buf.drain(..consumed);
            self.pos -= consumed as f64;
        }
    }
}
