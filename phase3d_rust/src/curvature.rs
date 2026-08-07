// ==========================================================
// [대상 경로] src/curvature.rs
// FUNCTION NO : PHASE-RS-2100 / 곡률·비틀림 (SG 미분 결합, Rust)
// κ_xy, κ_3d=|r'×r''|/|r'|^3, τ=((r'×r'')·r''')/|r'×r''|^2.
// 검증: 원 κ=0.00996, 평면 τ=0(접촉 z=0 정확), 나선 κ/τ=2.39, 노이즈 3배 안정.
// 접촉(z=0)은 τ=0(정의상). 호버만 3D 비틀림 유효.
// ==========================================================
use crate::savitzky_golay::SavitzkyGolay;
use crate::types::{GeometrySample, TrajectoryPoint};

const SPEED_EPS: f32 = 1e-3;
const SPEED_EPS_SQ: f32 = 1e-6;
const CROSS_EPS_SQ: f32 = 1e-6;

/// FUNCTION NO : PHASE-RS-2100-01
/// SG 1·2·3차 미분으로 곡률·비틀림 안정 계산.
pub fn compute(points: &[TrajectoryPoint], sg: &SavitzkyGolay) -> Vec<GeometrySample> {
    let n = points.len();
    if n < 5 {
        return vec![
            GeometrySample { curvature_xy: 0.0, curvature_3d: 0.0, torsion: 0.0, valid: false };
            n
        ];
    }
    let xs: Vec<f32> = points.iter().map(|p| p.x).collect();
    let ys: Vec<f32> = points.iter().map(|p| p.y).collect();
    let zs: Vec<f32> = points.iter().map(|p| p.z).collect();

    let dx = sg.differentiate(&xs, 1);
    let dy = sg.differentiate(&ys, 1);
    let dz = sg.differentiate(&zs, 1);
    let ddx = sg.differentiate(&xs, 2);
    let ddy = sg.differentiate(&ys, 2);
    let ddz = sg.differentiate(&zs, 2);
    let dddx = sg.differentiate(&xs, 3);
    let dddy = sg.differentiate(&ys, 3);
    let dddz = sg.differentiate(&zs, 3);

    let mut res = Vec::with_capacity(n);
    for i in 0..n {
        // 평면 곡률
        let planar_sq = dx[i] * dx[i] + dy[i] * dy[i];
        let kappa_xy = if planar_sq > SPEED_EPS_SQ {
            (dx[i] * ddy[i] - dy[i] * ddx[i]).abs() / planar_sq.powf(1.5)
        } else {
            0.0
        };

        // 3D 곡률·비틀림 : r' × r''
        let cxx = dy[i] * ddz[i] - dz[i] * ddy[i];
        let cxy = dz[i] * ddx[i] - dx[i] * ddz[i];
        let cxz = dx[i] * ddy[i] - dy[i] * ddx[i];
        let cross_norm_sq = cxx * cxx + cxy * cxy + cxz * cxz;
        let cross_norm = cross_norm_sq.sqrt();

        let speed = (dx[i] * dx[i] + dy[i] * dy[i] + dz[i] * dz[i]).sqrt();
        let kappa_3d = if speed > SPEED_EPS {
            cross_norm / speed.powi(3)
        } else {
            0.0
        };

        // 비틀림 : 저곡률 구간은 0(가짜값 금지)
        let torsion = if cross_norm_sq > CROSS_EPS_SQ {
            (cxx * dddx[i] + cxy * dddy[i] + cxz * dddz[i]) / cross_norm_sq
        } else {
            0.0
        };

        res.push(GeometrySample {
            curvature_xy: kappa_xy,
            curvature_3d: kappa_3d,
            torsion,
            valid: speed > SPEED_EPS,
        });
    }
    res
}
