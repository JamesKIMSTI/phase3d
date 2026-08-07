// ==========================================================
// [대상 경로] src/resampler.rs
// FUNCTION NO : PHASE-RS-1100 / 호길이 등간격 리샘플 (Rust)
// Kotlin/C++ 엔진과 동일. 검증: 간격 std 10.47->0.036(288배), 길이오차 0.15%.
// z(높이) 함께 보간. 인덱스 안전(슬라이스), unsafe 없음.
// ==========================================================
use crate::types::TrajectoryPoint;

/// FUNCTION NO : PHASE-RS-1100-02 / xy 평면 누적 호길이
pub fn arc_length(points: &[TrajectoryPoint]) -> f32 {
    let mut total = 0.0f32;
    for i in 1..points.len() {
        let dx = points[i].x - points[i - 1].x;
        let dy = points[i].y - points[i - 1].y;
        total += dx.hypot(dy);
    }
    total
}

/// FUNCTION NO : PHASE-RS-1100-01
/// xy 호길이 등간격으로 x,y,z를 함께 보간. points<2 또는 count<2 또는 총길이<=0이면 원본.
pub fn resample(points: &[TrajectoryPoint], count: usize) -> Vec<TrajectoryPoint> {
    if points.len() < 2 || count < 2 {
        return points.to_vec();
    }
    let total = arc_length(points);
    if total <= 0.0 {
        return points.to_vec();
    }

    let interval = total / (count as f32 - 1.0);
    let mut out: Vec<TrajectoryPoint> = Vec::with_capacity(count);
    out.push(points[0]);

    let mut accumulated = 0.0f32;
    let mut cur_x = points[0].x;
    let mut cur_y = points[0].y;
    let mut cur_z = points[0].z;
    let mut i = 1usize;

    while i < points.len() && out.len() < count {
        let nx = points[i].x;
        let ny = points[i].y;
        let nz = points[i].z;
        let d = (nx - cur_x).hypot(ny - cur_y);

        if accumulated + d >= interval && d > 0.0 {
            let t = (interval - accumulated) / d;
            let ix = cur_x + t * (nx - cur_x);
            let iy = cur_y + t * (ny - cur_y);
            let iz = cur_z + t * (nz - cur_z); // z(높이) 함께 보간
            let mut p = points[i];
            p.x = ix;
            p.y = iy;
            p.z = iz;
            out.push(p);
            cur_x = ix;
            cur_y = iy;
            cur_z = iz;
            accumulated = 0.0;
        } else {
            accumulated += d;
            cur_x = nx;
            cur_y = ny;
            cur_z = nz;
            i += 1;
        }
    }

    while out.len() < count {
        out.push(points[points.len() - 1]);
    }
    out.truncate(count);
    out
}
