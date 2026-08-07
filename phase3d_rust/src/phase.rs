// ==========================================================
// [대상 경로] src/phase.rs
// FUNCTION NO : PHASE-RS-2000 / 위상 (SG 미분 결합, Rust)
// φ_xy=atan2(y',x'), φ_h=atan2(z',hypot(x',y')). circular diff로 2π 문제 제거.
// 검증: circular 179°↔-179°=2°, φ_h(z=0)=0, 하강 φ_h<0, 노이즈 3.1배 안정.
// 경계 h점은 편측창(누적회전 총량엔 별도 보정 필요) — 점별 위상값은 유효.
// ==========================================================
use crate::savitzky_golay::SavitzkyGolay;
use crate::types::{PhaseSample, TrajectoryPoint};

const SPEED_EPS: f32 = 1e-3;

/// FUNCTION NO : PHASE-RS-2000-01
/// SG 1차 미분으로 x',y',z' → 방향 위상. 속도 미소점은 valid=false.
pub fn compute_phases(points: &[TrajectoryPoint], sg: &SavitzkyGolay) -> Vec<PhaseSample> {
    let n = points.len();
    if n < 3 {
        return vec![
            PhaseSample { phi_xy: 0.0, phi_h: 0.0, valid: false };
            n
        ];
    }
    let xs: Vec<f32> = points.iter().map(|p| p.x).collect();
    let ys: Vec<f32> = points.iter().map(|p| p.y).collect();
    let zs: Vec<f32> = points.iter().map(|p| p.z).collect();

    let dx = sg.differentiate(&xs, 1);
    let dy = sg.differentiate(&ys, 1);
    let dz = sg.differentiate(&zs, 1);

    let mut res = Vec::with_capacity(n);
    for i in 0..n {
        let planar = dx[i].hypot(dy[i]);
        let speed = planar.hypot(dz[i]);
        let valid = speed > SPEED_EPS;
        res.push(PhaseSample {
            phi_xy: if valid { dy[i].atan2(dx[i]) } else { 0.0 },
            phi_h: if valid { dz[i].atan2(planar) } else { 0.0 },
            valid,
        });
    }
    res
}

/// FUNCTION NO : PHASE-RS-2000-02
/// circular phase difference ∈ (-π, π]. 2π 불연속 제거.
pub fn circular_difference(phi_q: f32, phi_r: f32) -> f32 {
    let d = phi_q - phi_r;
    d.sin().atan2(d.cos())
}

/// FUNCTION NO : PHASE-RS-2000-03
/// 위치별 φ_xy 방향차 프로파일(라디안 절대값). 무효 위치는 -1.
/// 두 열은 사전에 같은 위치로 정렬(리샘플)되어 있어야 한다.
pub fn phase_difference_profile(query: &[PhaseSample], reference: &[PhaseSample]) -> Vec<f32> {
    let n = query.len().min(reference.len());
    let mut out = vec![0.0f32; n];
    for i in 0..n {
        out[i] = if query[i].valid && reference[i].valid {
            circular_difference(query[i].phi_xy, reference[i].phi_xy).abs()
        } else {
            -1.0
        };
    }
    out
}
