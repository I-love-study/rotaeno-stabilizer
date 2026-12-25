//! Offline square tracking. Angles are clockwise correction degrees in image coordinates.
const W: usize = 192;
pub(crate) const SIZE: usize = W * W;
const N: usize = 16;
const K: usize = 5;

fn pixel(x: f32, y: f32) -> usize {
    (96. + x) as usize + W * ((96. + y) as usize)
}
fn wrap(a: f32) -> f32 {
    (a + 180.).rem_euclid(360.) - 180.
}

struct Template {
    // Adjacent entries correspond to the same point on four quarter-turns.
    samples: [[[u16; 2]; 4]; N],
}
fn basis(a: f32) -> (f32, f32) {
    (45. - a).to_radians().sin_cos()
}
fn tangent(i: usize, r: f32) -> f32 {
    (i as f32 * 2. / (N - 1) as f32 - 1.) * 0.91 * r
}
impl Template {
    fn new(a: f32, r: f32) -> Self {
        let (s, c) = basis(a);
        let samples = std::array::from_fn(|i| {
            let t = tangent(i, r);
            let mut p = [[0; 2]; 4];
            for (pair, (x, y)) in p.iter_mut().zip([(c, s), (-s, c), (-c, -s), (s, -c)]) {
                let at = |d| pixel(x * d - y * t, y * d + x * t) as u16;
                pair[0] = at(r);
                pair[1] = at(r - 2.);
            }
            p
        });
        Self { samples }
    }
    fn score(&self, f: &[u8]) -> f32 {
        let mut total = 0;
        for p in &self.samples {
            // The middle two values are the larger pair minimum and the
            // smaller pair maximum, in either order. Clamp only those two.
            let [a, b, c, d] =
                p.map(|[edge, inner]| f[edge as usize] as i32 - f[inner as usize] as i32);
            total += a.min(b).max(c.min(d)).clamp(-12, 48) + a.max(b).min(c.max(d)).clamp(-12, 48);
        }
        total as f32 / (2 * N) as f32
    }
}

// Fit normal displacement = radius change + tangent * correction (radians).
fn refine(f: &[u8], a: f32, r: f32) -> f32 {
    let (s, c) = basis(a);
    let mut points = [(0., 0., 0.); 4 * N];
    for (side, (x, y)) in [(c, s), (-s, c), (-c, -s), (s, -c)].into_iter().enumerate() {
        for i in 0..N {
            let t = tangent(i, r);
            let at = |d| f[pixel(x * d - y * t, y * d + x * t)] as f32;
            let mut peak = 0;
            let mut edge = [0.; 7];
            for j in 0..7 {
                let d = r + j as f32 - 3.;
                edge[j] = (at(d) - at(d - 2.)).clamp(0., 64.);
                if edge[j] > edge[peak] {
                    peak = j;
                }
            }
            let mut val = 0.;
            let mut sum = 0.;
            for (j, &v) in edge.iter().enumerate() {
                if j.abs_diff(peak) <= 1 {
                    val += v * (j as f32 - 3.);
                    sum += v;
                }
            }
            points[side * N + i] = (t, val / sum.max(1.), edge[peak].min(25.));
        }
    }
    let (mut intercept, mut slope) = (0., 0.);
    for _ in 0..3 {
        let (mut sw, mut sx, mut sy, mut xx, mut xy) = (0., 0., 0., 0., 0.);
        for &(x, y, w) in &points {
            let k = w / (y - intercept - slope * x).abs().max(0.8);
            sw += k;
            sx += k * x;
            sy += k * y;
            xx += k * x * x;
            xy += k * x * y;
        }
        let det = sw * xx - sx * sx;
        if det <= 1. {
            break;
        }
        slope = (sw * xy - sx * sy) / det;
        intercept = (sy - slope * sx) / sw;
    }
    a + slope.to_degrees().clamp(-3., 3.)
}

// Fine horizontal strokes below the digits can anchor both COMBO and TARGET.
fn labels(f: &[u8], a: f32, r: f32) -> [f32; 4] {
    let axes: [_; 4] = std::array::from_fn(|q| (a + 90. * q as f32).to_radians().sin_cos());
    let mut scores = [0.; 4];
    let xs: [_; 49] = std::array::from_fn(|i| {
        let x = (i as f32 / 24. - 1.) * 0.59 * r;
        axes.map(|(s, c)| (c * x, s * x))
    });
    for j in 0..25 {
        let weight = match j {
            7..=17 => 1. / 11.,
            0..=5 | 19..=24 => -1. / 12.,
            _ => continue,
        };
        let y = (0.31 + 0.58 * j as f32 / 24.) * r;
        let ys = axes.map(|(s, c)| (s * y, c * y));
        let mut prev = [0; 4];
        for (i, &x) in xs.iter().enumerate() {
            for q in 0..4 {
                let (sy, cy) = ys[q];
                let v = f[pixel(x[q].0 + sy, cy - x[q].1)] as i32;
                if i > 0 {
                    scores[q] += weight * (v - prev[q]).abs().min(25) as f32;
                }
                prev[q] = v;
            }
        }
    }
    scores.map(|score| (score / 48. - 5.).clamp(0., 6.))
}
#[derive(Clone, Copy, Default)]
pub(crate) struct Candidate {
    angle: f32,
    score: f32,
    labels: [f32; 4],
}
pub(crate) type Observation = [Candidate; K];
pub(crate) struct Detector {
    bank: Vec<Template>,
}
impl Detector {
    pub(crate) fn new() -> Self {
        // 28% effective height crop puts the expected half-side near 50 px.
        let bank = (0..180)
            .flat_map(|i| (0..21).map(move |j| Template::new(i as f32 * 0.5, 45. + j as f32 * 0.5)))
            .collect();
        Self { bank }
    }
    pub(crate) fn observe(&self, f: &[u8]) -> Observation {
        let score = |a: usize, r: usize| self.bank[(a % 180) * 21 + r].score(f);
        let mut coarse = [(f32::NEG_INFINITY, 0); 30];
        for (i, best) in coarse.iter_mut().enumerate() {
            for r in (2..=18).step_by(4) {
                let v = score(i * 6, r);
                if v > best.0 {
                    *best = (v, r);
                }
            }
        }
        std::array::from_fn(|_| {
            let (i, &(_, r)) = coarse
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.0.total_cmp(&b.1.0))
                .unwrap();
            for j in i + 28..=i + 32 {
                coarse[j % 30].0 = f32::NEG_INFINITY;
            }
            let mut best = (f32::NEG_INFINITY, 0., 0.);
            for j in i * 6 + 176..=i * 6 + 184 {
                for k in r - 2..=r + 2 {
                    let v = score(j, k);
                    if v > best.0 {
                        best = (v, (j % 180) as f32 * 0.5, 45. + k as f32 * 0.5);
                    }
                }
            }
            let (score, a, r) = best;
            let angle = refine(f, a, r);
            Candidate {
                angle,
                score,
                labels: labels(f, angle, r),
            }
        })
    }
}
const STATES: usize = K * 4;
fn angle(obs: &Observation, i: usize) -> f32 {
    obs[i / 4].angle + 90. * (i % 4) as f32
}
fn visible(row: &Observation) -> bool {
    let best = row
        .iter()
        .map(|c| c.score)
        .fold(f32::NEG_INFINITY, f32::max);
    best >= 8. && best - row.iter().map(|c| c.score).sum::<f32>() / K as f32 >= 3.
}

pub(crate) fn track(obs: &[Observation], out: &mut [(f64, f64)]) -> bool {
    // Keep non-gameplay frames neutral. Bridge short losses using the actual PTS.
    let valid: Vec<_> = obs
        .iter()
        .enumerate()
        .filter_map(|(i, row)| visible(row).then_some(i))
        .collect();
    let mut detected = false;
    let mut start = 0;
    for end in 1..=valid.len() {
        if end < valid.len() && out[valid[end]].0 - out[valid[end - 1]].0 <= 0.25 {
            continue;
        }
        let ids = &valid[start..end];
        if ids.len() >= 3 || ids.len() == obs.len() {
            solve(ids, obs, out);
            detected = true;
        }
        start = end;
    }
    detected
}
// A sudden real turn can exceed 45 degrees per frame. Relax the motion
// prior only when both endpoints independently support a unique orientation.
fn anchor(c: &Candidate, q: usize) -> bool {
    c.score >= 18. && c.labels[q] >= 3. && c.labels.iter().sum::<f32>() - c.labels[q] < 1.
}
fn solve(ids: &[usize], obs: &[Observation], out: &mut [(f64, f64)]) {
    // Viterbi over five separated geometric peaks and four possible quadrants.
    // Approximate second-order motion by retaining the winning incoming speed per state.
    let mut costs = [0.; STATES];
    let mut velocity = [0f32; STATES];
    let mut history = Vec::with_capacity(ids.len());
    for (idx, &n) in ids.iter().enumerate() {
        let row = &obs[n];
        let mut speed = [0.; STATES];
        let mut back = [0u8; STATES];
        let mut next = [0.; STATES];
        for i in 0..STATES {
            let mut best = 0.;
            if idx > 0 {
                let prev = ids[idx - 1];
                best = f32::INFINITY;
                let dt = (out[n].0 - out[prev].0) as f32;
                // Velocity in degrees per nominal 60 Hz frame. Limit sensitivity to timestamp jitter.
                let scale = (dt * 60.).clamp(0.8, 4.);
                for (j, &cost) in costs.iter().enumerate() {
                    let delta = wrap(angle(row, i) - angle(&obs[prev], j));
                    let d = delta / scale;
                    let accel = (d - velocity[j]).abs();
                    let motion = 0.005 * d.powi(2).min(8100.) + 0.16 * accel.min(60.);
                    let trusted = anchor(&row[i / 4], i % 4) && anchor(&obs[prev][j / 4], j % 4);
                    let v = cost + if trusted { motion.min(8.) } else { motion };
                    if v < best {
                        best = v;
                        back[i] = j as u8;
                        speed[i] = d;
                    }
                }
            }
            next[i] = best - row[i / 4].score - row[i / 4].labels[i % 4];
        }
        let min = next.iter().copied().fold(f32::INFINITY, f32::min);
        costs = next.map(|x| x - min);
        velocity = speed;
        history.push(back);
    }
    let mut state = costs.iter().position(|&x| x == 0.).unwrap();
    for (&n, back) in ids.iter().zip(history).rev() {
        out[n].1 = wrap(angle(&obs[n], state)) as f64;
        state = back[state] as usize;
    }

    for pair in ids.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let dy = wrap((out[b].1 - out[a].1) as f32) as f64;
        for n in a + 1..b {
            out[n].1 = out[a].1 + dy * (out[n].0 - out[a].0) / (out[b].0 - out[a].0);
        }
    }
}
// Standalone RGB API has no history. Use a single-frame estimate only.
pub(crate) fn single_frame(rgb: &[u8], w: usize, h: usize) -> f64 {
    static DETECTOR: std::sync::OnceLock<Detector> = std::sync::OnceLock::new();
    if w == 0 || h == 0 {
        return 0.;
    }
    let side = 0.28 * (h as f32).min(w as f32 * 9. / 16.);
    let at =
        |i: usize, n: usize| (n as f32 * 0.5 + ((i as f32 + 0.5) / W as f32 - 0.5) * side) as usize;
    let mut gray = vec![0; SIZE];
    for (i, p) in gray.iter_mut().enumerate() {
        let j = 3 * (at(i / W, h) * w + at(i % W, w));
        *p = ((77 * rgb[j] as u32 + 150 * rgb[j + 1] as u32 + 29 * rgb[j + 2] as u32) >> 8) as u8;
    }
    let mut out = [(0., 0.)];
    track(
        &[DETECTOR.get_or_init(Detector::new).observe(&gray)],
        &mut out,
    );
    out[0].1
}

#[cfg(test)]
mod tests {
    use super::*;
    fn frame(a: f32) -> Vec<u8> {
        let (s, c) = basis(a);
        (0..SIZE)
            .map(|i| {
                let x = (i % W) as f32 - 95.5;
                let y = (i / W) as f32 - 95.5;
                let r = (x * c + y * s).abs().max((y * c - x * s).abs());
                if r < 49. {
                    20
                } else if r < 50. {
                    130
                } else {
                    70
                }
            })
            .collect()
    }
    #[test]
    fn continuity_can_override_an_isolated_stronger_peak() {
        let mut row = [Candidate::default(); K];
        row[0] = Candidate {
            angle: 12.,
            score: 32.,
            labels: [0., 6., 0., 0.],
        };
        let mut rows = [row; 5];
        rows[2][1] = Candidate {
            angle: 50.,
            score: 34.,
            labels: [0., 6., 0., 0.],
        };
        let mut output = std::array::from_fn::<_, 5, _>(|n| (n as f64 / 60., 0.));
        assert!(track(&rows, &mut output));
        assert_eq!(output.map(|x| x.1), [102.; 5]);
    }
    #[test]
    fn strong_labels_resolve_a_fast_turn() {
        let rows = [-20., -20., 48., 50., 0., 0.].map(|angle| {
            let mut row = [Candidate::default(); K];
            row[0] = Candidate {
                angle,
                score: 28.,
                labels: [5., 0., 0., 0.],
            };
            row
        });
        let mut output = std::array::from_fn::<_, 6, _>(|n| (n as f64 / 60., 0.));
        assert!(track(&rows, &mut output));
        assert_eq!(output.map(|x| x.1), [-20., -20., 48., 50., 0., 0.]);
    }
    #[test]
    fn detects_rotated_squares_without_text() {
        let detector = Detector::new();
        for a in [-44., -16., 0., 19., 44.] {
            let row = detector.observe(&frame(a));
            assert!(visible(&row));
            let best = row
                .iter()
                .max_by(|x, y| x.score.total_cmp(&y.score))
                .unwrap();
            assert!(((best.angle - a + 45.).rem_euclid(90.) - 45.).abs() < 1.);
        }
    }
    #[test]
    fn interpolates_using_pts_across_wrap_and_ignores_blank_frames() {
        let missing = Detector::new().observe(&vec![0; SIZE]);
        let row = |a| {
            let mut x = [Candidate::default(); K];
            x[0] = Candidate {
                angle: a,
                score: 30.,
                labels: [6., 0., 0., 0.],
            };
            x
        };
        let mut out = [
            (0., 0.),
            (0.02, 0.),
            (0.03, 0.),
            (0.06, 0.),
            (0.09, 0.),
            (1., 0.),
        ];
        assert!(!track(&[missing; 6], &mut out));
        assert!(track(
            &[missing, row(358.), missing, row(2.), row(5.), missing],
            &mut out
        ));
        assert_eq!(out.map(|x| x.1), [0., -2., -1., 2., 5., 0.]);
    }
}
