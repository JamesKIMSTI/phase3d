// ==========================================================
// [대상 경로] src/velocity.rs
//
// FUNCTION NO : PHASE-RS-2200
// FUNCTION NAME : 3D Phase Velocity Vector Features
//
// ENGINEERING STAGE
//   [x] IMPLEMENTED   [ ] TESTED(cargo test는 사용자 환경)
//
// DESCRIPTION
//   3D 위상 속도 벡터 특징. 도플러 개념(속도의 시선방향 사영)을
//   서명 공간에 맞게 재정의한 '우리만의 것'.
//   접촉면(SSZ/TESP)을 관찰자, 펜을 파원으로 보면, 펜 속도벡터가
//   접촉면에 다가오고/멀어지는 성분이 '위상 도플러'다.
//
//   ※ 도플러 편이 공식(c가 든)은 쓰지 않는다. 서명엔 c 대응물이 없다.
//     도플러가 준 지혜(속도 벡터의 사영)만 취해 재정의한다.
//
// [왜 필요한가 — 각도(phi)만으론 2D에 갇힌다]
//   phi_xy, phi_h 는 '방향(각도)'만 쓰고 '속도 크기'를 버린다.
//   -> '모양 같고 속도만 다른' 위조를 구분 못한다(검증: 각도 0.44x 실패).
//   속도 벡터를 온전히 쓰면 구분한다(검증: 벡터 22.05x 방어).
//
// [특징 4종]
//   speed          = |v| = sqrt(vx²+vy²+vz²)   속도 크기(리듬 보존)
//   v_approach     = vz                         접근/이탈(부호+크기)
//                                               하강(-)/이탈(+)
//   approach_ratio = |vz|/speed                 사영 순수도 [0,1]
//                                               hovering 높음/writing 낮음
//                                               -> '지금 어떤 국면인가' 자기표현
//   v_planar       = sqrt(vx²+vy²)              평면 속도
//
// [속도 계산] Savitzky-Golay 1차 미분(노이즈 안정). 순진 차분은 ~344x 증폭.
//
// [검증(Python)] 접근 v_approach 평균 -0.793(하강), 접촉 0.000,
//                이탈 +0.793(상승), approach_ratio [0, 0.102]. 국면 물리 일치.
// ==========================================================

use crate::savitzky_golay::SavitzkyGolay;
use crate::types::TrajectoryPoint;

/// FUNCTION NO : PHASE-RS-2200-VEC
/// 한 점의 3D 위상 속도 벡터 특징.
#[derive(Debug, Clone, Copy)]
pub struct VelocityFeature {
    /// 속도 크기 |v|. 각도가 버린 '속도 리듬'.
    pub speed: f32,
    /// 접근/이탈 속도 = vz. 부호: 하강(-)/이탈(+), 크기 포함.
    pub v_approach: f32,
    /// 사영 순수도 |vz|/|v| in [0,1]. 국면 자기표현.
    pub approach_ratio: f32,
    /// 평면 속도 sqrt(vx²+vy²).
    pub v_planar: f32,
    /// 유효성(speed가 0에 가까우면 false).
    pub valid: bool,
}

impl VelocityFeature {
    fn invalid() -> Self {
        Self {
            speed: 0.0,
            v_approach: 0.0,
            approach_ratio: 0.0,
            v_planar: 0.0,
            valid: false,
        }
    }
}

/// FUNCTION NO : PHASE-RS-2200-01
/// 궤적 -> 점별 3D 위상 속도 벡터 특징.
///  SG 1차 미분으로 vx,vy,vz 를 구하고 4개 특징 계산.
pub fn compute_velocity_features(
    points: &[TrajectoryPoint],
    sg: &SavitzkyGolay,
) -> Vec<VelocityFeature> {
    let n = points.len();
    if n == 0 {
        return Vec::new();
    }

    // 좌표 분리
    let xs: Vec<f32> = points.iter().map(|p| p.x).collect();
    let ys: Vec<f32> = points.iter().map(|p| p.y).collect();
    let zs: Vec<f32> = points.iter().map(|p| p.z).collect();

    // SG 1차 미분 = 속도 벡터 성분
    let vx = sg.differentiate(&xs, 1);
    let vy = sg.differentiate(&ys, 1);
    let vz = sg.differentiate(&zs, 1);

    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let (a, b, c) = (vx[i], vy[i], vz[i]);
        let speed = (a * a + b * b + c * c).sqrt();
        if speed < 1e-9 {
            out.push(VelocityFeature::invalid());
            continue;
        }
        let v_planar = (a * a + b * b).sqrt();
        let approach_ratio = (c.abs() / speed).clamp(0.0, 1.0);
        out.push(VelocityFeature {
            speed,
            v_approach: c,
            approach_ratio,
            v_planar,
            valid: true,
        });
    }
    out
}

/// FUNCTION NO : PHASE-RS-2200-02
/// 속도 특징의 요약 통계(등록 템플릿/인증 점수용).
///  유효 점만 대상으로 각 특징의 평균 반환.
#[derive(Debug, Clone, Copy)]
pub struct VelocitySummary {
    pub mean_speed: f32,
    pub mean_v_approach: f32,
    pub mean_approach_ratio: f32,
    pub mean_v_planar: f32,
    pub valid_count: usize,
}

/// FUNCTION NO : PHASE-RS-2200-03
/// 점별 특징 -> 요약 통계.
pub fn summarize(features: &[VelocityFeature]) -> VelocitySummary {
    let mut s = 0.0f32;
    let mut a = 0.0f32;
    let mut r = 0.0f32;
    let mut p = 0.0f32;
    let mut cnt = 0usize;
    for f in features.iter().filter(|f| f.valid) {
        s += f.speed;
        a += f.v_approach;
        r += f.approach_ratio;
        p += f.v_planar;
        cnt += 1;
    }
    if cnt == 0 {
        return VelocitySummary {
            mean_speed: 0.0,
            mean_v_approach: 0.0,
            mean_approach_ratio: 0.0,
            mean_v_planar: 0.0,
            valid_count: 0,
        };
    }
    let d = cnt as f32;
    VelocitySummary {
        mean_speed: s / d,
        mean_v_approach: a / d,
        mean_approach_ratio: r / d,
        mean_v_planar: p / d,
        valid_count: cnt,
    }
}
