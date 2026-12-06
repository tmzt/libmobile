//! Finding and reading QR codes in a grey frame (plan 6.1 and 9): an
//! adapter over libtextcode 0.1.0's reader, which libmobile's own reader
//! became (libtextcode's QR reader extraction plan, decision 9). Here are
//! what libtextcode leaves to its callers: the frame handed to the QR
//! thread, the scanner's options for `QrOptions`, what the controller acts
//! on, and the luma statistics of the screen test (7.1) with its
//! thresholds.
//!
//! Everything here runs on the `libmobile-qr` thread (or a host test); it
//! never touches the camera.

pub(crate) use libtextcode::{Code, Measure};
use libtextcode::{GapRepair, LumaStats, ScanOptions, Scanner};

use super::{QR_RETRY_MODULE_PX, QR_SAT_FRACTION, QR_SAT_LEVEL, QR_SAT_MEAN};

/// A greyscale image as the sensor delivers it (not turned upright): the
/// analysis stream's Y plane, `height` rows of `stride` bytes, of which the
/// first `width` are pixels. Owned, to cross to the QR thread; scanned in
/// place, padding and all, as a [`libtextcode::Luma`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct GreyFrame {
    pub width: usize,
    pub height: usize,
    /// Bytes from one row to the next, at least `width`.
    pub stride: usize,
    /// At least `(height − 1) × stride + width` bytes, 0 black to 255
    /// white.
    pub data: Vec<u8>,
}

impl GreyFrame {
    /// The rows of a Y plane `y` with its row stride, copied as they are
    /// (one copy of the plane, no repacking). `None` when the plane is
    /// shorter than its rows.
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub(crate) fn from_plane(width: usize, height: usize, stride: usize, y: &[u8]) -> Option<Self> {
        let len = height
            .checked_sub(1)?
            .checked_mul(stride)?
            .checked_add(width)?;
        (stride >= width).then_some(())?;
        Some(Self {
            width,
            height,
            stride,
            data: y.get(..len)?.to_vec(),
        })
    }

    /// The frame as libtextcode reads it, without a copy. `None` when it
    /// is not a frame libtextcode takes (empty, over its size limit, or
    /// short).
    pub(crate) fn luma(&self) -> Option<libtextcode::Luma<'_>> {
        libtextcode::Luma::new(self.width, self.height, self.stride, &self.data).ok()
    }
}

/// A box in frame fractions: left, top, right, bottom.
pub(crate) type FracBox = (f32, f32, f32, f32);

/// The central 50 % of the frame.
pub(crate) const CENTRE: FracBox = (0.25, 0.25, 0.75, 0.75);

/// The luma of an area (plan 7.1), sampling every second pixel each way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Luma {
    pub mean: f32,
    /// The fraction of samples at or above `QR_SAT_LEVEL`.
    pub p_sat: f32,
}

impl Luma {
    pub(crate) fn of(frame: &libtextcode::Luma<'_>, area: FracBox) -> Option<Luma> {
        LumaStats::of(frame, area, QR_SAT_LEVEL).map(|s| Luma {
            mean: s.mean,
            p_sat: s.p_sat,
        })
    }

    /// Whether this looks like an overexposed screen.
    pub(crate) fn overexposed(&self) -> bool {
        self.p_sat >= QR_SAT_FRACTION || self.mean >= QR_SAT_MEAN
    }
}

/// What the controller acts on for one frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Target {
    /// A code was read (the largest, if several).
    Decoded(Measure),
    /// A code was found but not read (the largest).
    Found(Measure),
    /// No code at all.
    Missed,
}

impl From<libtextcode::Target> for Target {
    fn from(target: libtextcode::Target) -> Self {
        match target {
            libtextcode::Target::Decoded(m) => Self::Decoded(m),
            libtextcode::Target::Found(m) => Self::Found(m),
            // `Missed`, and any later kind the controller cannot act on.
            _ => Self::Missed,
        }
    }
}

/// One analysed frame: the codes read, and what auto zoom and exposure
/// look at.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Scan {
    pub width: usize,
    pub height: usize,
    /// The codes read, each with the pass that read it.
    pub codes: Vec<Code>,
    pub target: Target,
    /// Over the target's bounding box, or the central 50 % when missed.
    pub luma: Option<Luma>,
}

/// The scanner's options for a QR session. Every pass is on: the gap
/// repair (`terminal_qr_compatibility` widens it to a terminal's line
/// spacing), the inverted frame, the 2 × 2 retry from
/// `QR_RETRY_MODULE_PX`, and the straightener for codes drawn with half
/// blocks in a terminal, in every mode.
pub(crate) fn options(terminal_qr_compatibility: bool) -> ScanOptions {
    ScanOptions {
        gap_repair: if terminal_qr_compatibility {
            GapRepair::Terminal
        } else {
            GapRepair::Standard
        },
        invert: true,
        retry_halved_px: QR_RETRY_MODULE_PX,
        straighten: true,
    }
}

/// Scan `grey` with rqrr, through libtextcode's passes with
/// [`options`]`(terminal_qr_compatibility)`.
pub(crate) fn analyse(grey: &GreyFrame, terminal_qr_compatibility: bool) -> Scan {
    analyse_with(&mut Scanner::new(options(terminal_qr_compatibility)), grey)
}

/// Scan `grey` with `scanner`. The luma statistics are always of `grey`
/// itself, never of a frame a pass made from it.
pub(crate) fn analyse_with(scanner: &mut Scanner, grey: &GreyFrame) -> Scan {
    let Some(frame) = grey.luma() else {
        return Scan {
            width: grey.width,
            height: grey.height,
            codes: Vec::new(),
            target: Target::Missed,
            luma: None,
        };
    };
    let scan = scanner.scan(frame);
    let target = Target::from(scan.target);
    let area = match target {
        Target::Decoded(m) | Target::Found(m) => m.bbox,
        Target::Missed => CENTRE,
    };
    Scan {
        width: scan.width,
        height: scan.height,
        codes: scan.codes,
        target,
        luma: Luma::of(&frame, area),
    }
}

/// A point in frame fractions, turned clockwise by `quarter_turns`: where it
/// lands in the upright frame.
pub(crate) fn turn_point((x, y): (f32, f32), quarter_turns: u8) -> (f32, f32) {
    match quarter_turns % 4 {
        0 => (x, y),
        1 => (1.0 - y, x),
        2 => (1.0 - x, 1.0 - y),
        _ => (y, 1.0 - x),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::sync::{Arc, Mutex};

    use libtextcode::{Decoder, Detection, Pass};

    use super::*;

    /// A frame `size × size` (white) with `payload` rendered as a QR code of
    /// `module` px per module at `(left, top)` (the quiet zone included in
    /// the code's area, 4 modules).
    pub(crate) fn render(
        payload: &str,
        module: usize,
        frame: (usize, usize),
        at: (usize, usize),
    ) -> GreyFrame {
        let code = qrcode::QrCode::new(payload.as_bytes()).unwrap();
        let n = code.width();
        let colors = code.to_colors();
        let mut data = vec![255u8; frame.0 * frame.1];
        let quiet = 4;
        for my in 0..n {
            for mx in 0..n {
                if colors[my * n + mx] != qrcode::Color::Dark {
                    continue;
                }
                for dy in 0..module {
                    for dx in 0..module {
                        let x = at.0 + (mx + quiet) * module + dx;
                        let y = at.1 + (my + quiet) * module + dy;
                        if x < frame.0 && y < frame.1 {
                            data[y * frame.0 + x] = 0;
                        }
                    }
                }
            }
        }
        packed(frame.0, frame.1, data)
    }

    /// A frame with rows packed.
    fn packed(width: usize, height: usize, data: Vec<u8>) -> GreyFrame {
        GreyFrame {
            width,
            height,
            stride: width,
            data,
        }
    }

    /// The same frame with `pad` bytes of `fill` after every row, as a
    /// camera's Y plane often has.
    fn padded(grey: &GreyFrame, pad: usize, fill: u8) -> GreyFrame {
        let stride = grey.width + pad;
        let mut data = Vec::with_capacity(stride * grey.height);
        for row in grey.data.chunks(grey.stride).take(grey.height) {
            data.extend_from_slice(&row[..grey.width]);
            data.extend(std::iter::repeat_n(fill, pad));
        }
        GreyFrame {
            width: grey.width,
            height: grey.height,
            stride,
            data,
        }
    }

    /// The inverted frame (255 − each value).
    fn inverted(grey: &GreyFrame) -> GreyFrame {
        GreyFrame {
            data: grey.data.iter().map(|v| 255 - v).collect(),
            ..grey.clone()
        }
    }

    /// The number of modules per side of `payload`'s code.
    pub(crate) fn modules_of(payload: &str) -> usize {
        qrcode::QrCode::new(payload.as_bytes()).unwrap().width()
    }

    #[test]
    fn decodes_at_several_module_sizes() {
        let payload = "https://example.com/pair?k=0123456789";
        let n = modules_of(payload);
        for module in [3usize, 4, 6, 10] {
            let side = (n + 8) * module;
            let grey = render(payload, module, (side + 40, side + 20), (20, 10));
            let scan = analyse(&grey, false);
            assert_eq!(scan.codes.len(), 1, "module {module}");
            assert_eq!(scan.codes[0].bytes, payload.as_bytes());
            let Target::Decoded(m) = scan.target else {
                panic!("module {module}: {:?}", scan.target);
            };
            assert!(
                (m.module_px - module as f32).abs() < 0.6,
                "module {module}: {}",
                m.module_px
            );
        }
    }

    #[test]
    fn a_plane_with_row_padding_reads_as_its_packed_rows() {
        let payload = "https://example.com/pair?k=0123456789";
        let side = (modules_of(payload) + 8) * 4;
        let grey = render(payload, 4, (side + 40, side + 20), (20, 10));
        // Dark padding: were it read as pixels, the frame would change.
        let plane = padded(&grey, 24, 0);
        let copied =
            GreyFrame::from_plane(plane.width, plane.height, plane.stride, &plane.data).unwrap();
        assert_eq!(copied.stride, grey.width + 24);
        // The last row's padding is not needed, and not copied.
        assert_eq!(copied.data.len(), plane.data.len() - 24);
        for compatibility in [false, true] {
            assert_eq!(
                analyse(&copied, compatibility),
                analyse(&grey, compatibility)
            );
        }
        // A plane shorter than its rows is refused.
        let short = &plane.data[..plane.data.len() - 25];
        assert_eq!(
            GreyFrame::from_plane(plane.width, plane.height, plane.stride, short),
            None
        );
        assert_eq!(GreyFrame::from_plane(10, 2, 9, &[0; 64]), None);
        assert_eq!(GreyFrame::from_plane(10, 0, 10, &[0; 64]), None);
    }

    #[test]
    fn nothing_in_a_blank_frame() {
        let grey = packed(64, 48, vec![128; 64 * 48]);
        let scan = analyse(&grey, false);
        assert_eq!(scan.target, Target::Missed);
        assert!(scan.codes.is_empty());
        assert_eq!(scan.luma.unwrap().mean, 128.0);
    }

    #[test]
    fn a_frame_libtextcode_does_not_take_is_missed() {
        let empty = packed(0, 0, Vec::new());
        let scan = analyse(&empty, true);
        assert_eq!(scan.target, Target::Missed);
        assert!(scan.codes.is_empty());
        assert_eq!(scan.luma, None);
    }

    #[test]
    fn measure_from_corners() {
        // A 100 px code of 25 modules, centred at (300, 120) in 400 × 200.
        let c = [(250.0, 70.0), (350.0, 70.0), (350.0, 170.0), (250.0, 170.0)];
        let m = Measure::of(&c, 25, 400, 200);
        assert_eq!(m.module_px, 4.0);
        assert_eq!(m.offset, (0.5, 0.2));
        assert_eq!(m.half, (0.25, 0.5));
        assert_eq!(m.bbox, (0.625, 0.35, 0.875, 0.85));
    }

    #[test]
    fn luma_and_the_screen_test() {
        let mut grey = packed(100, 100, vec![100; 100 * 100]);
        let luma = Luma::of(&grey.luma().unwrap(), (0.0, 0.0, 1.0, 1.0)).unwrap();
        assert_eq!((luma.mean, luma.p_sat), (100.0, 0.0));
        assert!(!luma.overexposed());
        // A tenth of the samples saturated: overexposed.
        for y in 0..10 {
            for x in 0..100 {
                grey.data[y * 100 + x] = 250;
            }
        }
        let luma = Luma::of(&grey.luma().unwrap(), (0.0, 0.0, 1.0, 1.0)).unwrap();
        assert!((luma.p_sat - 0.1).abs() < 1e-6, "{}", luma.p_sat);
        assert!(luma.overexposed());
        // A bright mean without saturation: overexposed too.
        let bright = packed(10, 10, vec![210; 100]);
        let bright = bright.luma().unwrap();
        assert!(Luma::of(&bright, CENTRE).unwrap().overexposed());
        // An empty area has no statistics.
        assert_eq!(Luma::of(&bright, (0.5, 0.5, 0.5, 0.5)), None);
    }

    /// A screen's pixel grid at a code's scale: a dark dot at every odd
    /// pixel of the light area, as the gaps between a display's pixels look
    /// close up. The finder patterns still show on the even rows, but light
    /// modules sampled at their centres read dark.
    fn with_pixel_grid(mut grey: GreyFrame) -> GreyFrame {
        for y in (1..grey.height).step_by(2) {
            for x in (1..grey.width).step_by(2) {
                let i = y * grey.stride + x;
                if grey.data[i] > 128 {
                    grey.data[i] = 0;
                }
            }
        }
        grey
    }

    #[test]
    fn the_two_by_two_retry_reads_through_a_pixel_grid() {
        let payload = "TV-PAIRING-0042";
        let module = 10;
        let side = (modules_of(payload) + 8) * module;
        let clean = render(payload, module, (side + 40, side + 40), (20, 20));
        let grey = with_pixel_grid(clean);
        // Without the retry (and the straightener) the grid defeats the
        // decoder.
        let mut without = Scanner::new(ScanOptions {
            retry_halved_px: f32::INFINITY,
            straighten: false,
            ..options(false)
        });
        let direct = analyse_with(&mut without, &grey);
        assert!(direct.codes.is_empty(), "{:?}", direct.target);
        // With it, the halved frame reads, and corners are in full pixels.
        let scan = analyse(&grey, false);
        assert_eq!(scan.codes.len(), 1, "{:?}", scan.target);
        assert_eq!(scan.codes[0].bytes, payload.as_bytes());
        assert_eq!(scan.codes[0].pass, Pass::Halved);
        let Target::Decoded(m) = scan.target else {
            panic!("{:?}", scan.target);
        };
        assert!((m.module_px - module as f32).abs() < 1.0, "{}", m.module_px);
    }

    #[test]
    fn terminal_gap_repair_keeps_pairing_payload_decodable() {
        let payload = "flankr://pair?token=0123456789abcdef";
        let module = 6;
        let side = (modules_of(payload) + 8) * module;
        let at = (20, 20);
        let clean = render(payload, module, (side + 40, side + 40), at);
        let mut damaged = clean.clone();
        // Blank the inter-line gap inside a dark finder-pattern module. The
        // rows on both sides retain the same horizontal blobs, like the
        // terminal's line spacing in a captured Mac screenshot.
        let y0 = at.1 + (4 + 1) * module + 1;
        for y in y0..y0 + 7 {
            for x in at.0 + 4 * module..at.0 + (modules_of(payload) + 4) * module {
                damaged.data[y * damaged.width + x] = 220;
            }
        }

        let clean_scan = analyse(&clean, true);
        assert_eq!(clean_scan.codes[0].bytes, payload.as_bytes());
        let repaired_scan = analyse(&damaged, true);
        assert_eq!(repaired_scan.codes[0].bytes, payload.as_bytes());
        assert_eq!(repaired_scan.codes[0].pass, Pass::GapRepaired);
        assert_eq!(
            (repaired_scan.width, repaired_scan.height),
            (damaged.width, damaged.height)
        );
    }

    #[test]
    fn an_inverted_code_reads_on_a_second_pass() {
        let payload = "flankr://m4.tail1a2b3c.ts.net:7347/pair#flankr1abcdef";
        let module = 4;
        let side = (modules_of(payload) + 8) * module;
        let normal = render(payload, module, (side + 40, side + 40), (20, 20));
        let light_on_dark = inverted(&normal);

        for compatibility in [false, true] {
            // The normal code reads on the first pass.
            let scan = analyse(&normal, compatibility);
            assert_eq!(scan.codes.len(), 1);
            assert_eq!(scan.codes[0].bytes, payload.as_bytes());
            assert_eq!(scan.codes[0].pass, Pass::Plain);

            // The inverted one reads on the inverted pass, with the same
            // geometry.
            let scan = analyse(&light_on_dark, compatibility);
            assert_eq!(scan.codes.len(), 1, "{:?}", scan.target);
            assert_eq!(scan.codes[0].bytes, payload.as_bytes());
            assert_eq!(scan.codes[0].pass, Pass::Inverted);
            let Target::Decoded(m) = scan.target else {
                panic!("{:?}", scan.target);
            };
            assert!((m.module_px - module as f32).abs() < 0.6, "{}", m.module_px);
            // The luma is the frame's own, not the inverted frame's.
            assert_eq!(scan.luma, Luma::of(&light_on_dark.luma().unwrap(), m.bbox));
        }
    }

    /// A decoder that records the first pixel of each frame it is given
    /// and finds what `found` says, read or not.
    struct Recording {
        firsts: Arc<Mutex<Vec<u8>>>,
        found: Vec<Detection>,
    }

    impl Decoder for Recording {
        fn detect(&mut self, frame: &libtextcode::Luma<'_>) -> Vec<Detection> {
            self.firsts.lock().unwrap().push(frame.at(0, 0));
            self.found.clone()
        }
    }

    fn recording(found: Vec<Detection>, compatibility: bool) -> (Scanner, Arc<Mutex<Vec<u8>>>) {
        let firsts = Arc::new(Mutex::new(Vec::new()));
        let decoder = Recording {
            firsts: firsts.clone(),
            found,
        };
        let scanner = Scanner::with_decoder(Box::new(decoder), options(compatibility));
        (scanner, firsts)
    }

    #[test]
    fn a_found_code_is_not_inverted_and_a_blank_frame_is_once() {
        let grey = packed(64, 48, vec![128; 64 * 48]);
        // Finds a code it cannot read, small enough for no 2 × 2 retry.
        let found = Detection::Found {
            corners: [(10.0, 10.0), (35.0, 10.0), (35.0, 35.0), (10.0, 35.0)],
            modules: 25,
        };
        let (mut scanner, firsts) = recording(vec![found], false);
        let scan = analyse_with(&mut scanner, &grey);
        assert!(matches!(scan.target, Target::Found(_)), "{:?}", scan.target);
        assert_eq!(*firsts.lock().unwrap(), [128]);

        // Nothing found: one normal pass and one inverted, no more.
        let (mut scanner, firsts) = recording(Vec::new(), true);
        let scan = analyse_with(&mut scanner, &grey);
        assert_eq!(scan.target, Target::Missed);
        assert_eq!(*firsts.lock().unwrap(), [128, 127]);
    }

    /// A Terminal.app window of a QR code drawn with half blocks, two
    /// modules per text row, as `flankr pair` draws it: libtextcode 0.1.0's
    /// `tests/fixtures/termcapture/menlo-11-lh11-light-plain-pairing.png`,
    /// copied as it is (Menlo 11 pt, line spacing 1.1, a light window, no
    /// calibration border; a pairing URL of test text).
    const TERMINAL_FIXTURE: &str = "tests/fixtures/menlo-11-lh11-light-plain-pairing.png";
    const TERMINAL_PAYLOAD: &str = "flankr://pair.example.invalid:443/pair#flankr13jbnd9HZHdJ94w7DgrkgvN5gzkvdpFSwFEX373hzLXyoEkHQLoFKz1rERzH5VKUr77KeB2TdZ5ccoUReG2QbVvTGvbcEjfrcPNfDMzPm7diQrySSs9vd7AucG2wvQ";

    fn read_png(path: &str) -> GreyFrame {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
        let file = std::fs::File::open(&path).unwrap();
        let mut reader = png::Decoder::new(std::io::BufReader::new(file))
            .read_info()
            .unwrap();
        let mut data = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut data).unwrap();
        assert_eq!(
            (info.color_type, info.bit_depth),
            (png::ColorType::Grayscale, png::BitDepth::Eight)
        );
        data.truncate(info.buffer_size());
        GreyFrame {
            width: info.width as usize,
            height: info.height as usize,
            stride: info.line_size,
            data,
        }
    }

    #[test]
    fn a_code_drawn_in_a_terminal_reads_through_the_straightener() {
        let grey = read_png(TERMINAL_FIXTURE);
        for compatibility in [false, true] {
            let scan = analyse(&grey, compatibility);
            assert_eq!(scan.codes.len(), 1, "{compatibility}: {:?}", scan.target);
            assert_eq!(scan.codes[0].bytes, TERMINAL_PAYLOAD.as_bytes());
            assert_eq!(scan.codes[0].version, 9);
            // Straightened, its grid from the code's timing patterns.
            assert_eq!(scan.codes[0].pass, Pass::Timing, "{compatibility}");
            assert!(matches!(scan.target, Target::Decoded(_)));
            // Without the straightener, nothing reads it.
            let mut without = Scanner::new(ScanOptions {
                straighten: false,
                ..options(compatibility)
            });
            assert!(analyse_with(&mut without, &grey).codes.is_empty());
        }
    }

    #[test]
    fn points_turn_with_the_frame() {
        assert_eq!(turn_point((0.0, 0.0), 0), (0.0, 0.0));
        // A clockwise quarter turn takes the top-left to the top-right.
        assert_eq!(turn_point((0.0, 0.0), 1), (1.0, 0.0));
        assert_eq!(turn_point((0.25, 0.0), 1), (1.0, 0.25));
        assert_eq!(turn_point((0.25, 0.0), 2), (0.75, 1.0));
        assert_eq!(turn_point((0.25, 0.0), 3), (0.0, 0.75));
        assert_eq!(turn_point((0.25, 0.0), 4), (0.25, 0.0));
    }
}
