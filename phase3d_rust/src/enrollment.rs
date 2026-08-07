// ==========================================================
// [대상 경로] src/enrollment.rs
//
// FUNCTION NO : PHASE-RS-4000
// FUNCTION NAME : Signature Enrollment (Rust) — 확장 특징판 (가)
//
// ENGINEERING STAGE
//   [x] IMPLEMENTED   [ ] TESTED(cargo test는 사용자 환경)
//
// DESCRIPTION
//   여러 번(기본 5회) 받은 서명에서 위치별 특징의 평균 μ(u)와 표준편차 σ(u)를
//   계산해 인증 템플릿을 만든다.
//
//   특징(위치별, 확장판 (가)) : [phi_xy, phi_h, pressure]
//     - phi_xy : 평면 진행 방향(원형량). 접촉 형상.
//     - phi_h  : 호버 수직 위상(원형량). 접근/이탈 리듬 — 위조 흉내 어려움.
//     - pressure : 압력(넓이 채널). 위조 흉내 어려움.
//
//   ★ 특징 선별 근거 (Python 검증) :
//     개별 판별력(d-prime) — phi_h 16.30, phi_xy 15.93, pressure 13.92,
//                            kappa 5.22, tau 1.48.
//     kappa/tau 는 약해 제외. 강한 3개만 선별 -> (가).
//     숙련된 위조자(형상 흉내) 방어 여유 : 축소판 5.6σ vs (가) 13.5σ (2.4배).
//     호버(phi_h)·압력은 위조자가 관측·복제하기 어려워 숙련위조 방어에 핵심.
//
//   phi_xy, phi_h 는 원형량 -> 원형 평균/원형 차이로 μ,σ 계산.
//   pressure 는 일반 평균/표준편차. σ 에 분산 바닥값 적용(0분산 방지).
//
// 정직한 범위 :
//   등록은 템플릿(μ,σ)만 만든다. 통과 임계값 Θ 는 calibration 으로 정하는 자리.
// ==========================================================

use crate::engine::Phase3dEngine;
use crate::types::TrajectoryPoint;

/// 특징 차원 : [phi_xy, phi_h, pressure]
pub const FEATURE_DIM: usize = 3;

/// FUNCTION NO : PHASE-RS-4000-CFG
#[derive(Debug, Clone, Copy)]
pub struct EnrollmentConfig {
    pub recommended_count: usize,
    pub feature_len: usize,
    pub sigma_floor: f32,
}

impl Default for EnrollmentConfig {
    fn default() -> Self {
        Self {
            recommended_count: 5,
            feature_len: 64,
            sigma_floor: 1e-3,
        }
    }
}

/// FUNCTION NO : PHASE-RS-4000-TPL
/// 등록 템플릿. 위치별 μ,σ 를 특징 3종마다 보관.
#[derive(Debug, Clone)]
pub struct SignatureTemplate {
    pub feature_len: usize,
    pub enrolled_count: usize,
    // phi_xy (원형)
    pub mu_phi_xy: Vec<f32>,
    pub sigma_phi_xy: Vec<f32>,
    // phi_h (원형)
    pub mu_phi_h: Vec<f32>,
    pub sigma_phi_h: Vec<f32>,
    // pressure (선형)
    pub mu_pressure: Vec<f32>,
    pub sigma_pressure: Vec<f32>,
    pub under_recommended: bool,
}

/// 위치별 특징(phi_xy, phi_h, pressure) 추출 결과.
struct FeatureSeq {
    phi_xy: Vec<f32>,
    phi_h: Vec<f32>,
    pressure: Vec<f32>,
}

/// FUNCTION NO : PHASE-RS-4000-01
/// 한 서명 → 위치별 특징열. 길이 feature_len 로 정렬.
/// pressure 는 리샘플된 궤적점의 pressure 필드에서 취한다.
fn extract_features(
    engine: &Phase3dEngine,
    raw: &[TrajectoryPoint],
    feature_len: usize,
) -> Option<FeatureSeq> {
    let result = engine.process(raw);
    if result.phases.len() < feature_len
        || result.geometry.len() < feature_len
        || result.resampled.len() < feature_len
    {
        return None; // 표본 부족 — 가짜 채움 금지
    }
    let mut phi_xy = Vec::with_capacity(feature_len);
    let mut phi_h = Vec::with_capacity(feature_len);
    let mut pressure = Vec::with_capacity(feature_len);
    for i in 0..feature_len {
        phi_xy.push(result.phases[i].phi_xy);
        phi_h.push(result.phases[i].phi_h);
        pressure.push(result.resampled[i].pressure);
    }
    Some(FeatureSeq {
        phi_xy,
        phi_h,
        pressure,
    })
}

/// 원형 평균 : atan2(mean sin, mean cos)
fn circular_mean(vals: &[f32]) -> f32 {
    let mut s = 0.0f32;
    let mut c = 0.0f32;
    for &v in vals {
        s += v.sin();
        c += v.cos();
    }
    s.atan2(c)
}

/// FUNCTION NO : PHASE-RS-4000-02
/// 여러 서명으로 템플릿(μ,σ) 생성. 유효 서명 2개 미만이면 None.
pub fn enroll(
    engine: &Phase3dEngine,
    signatures: &[Vec<TrajectoryPoint>],
    cfg: EnrollmentConfig,
) -> Option<SignatureTemplate> {
    let len = cfg.feature_len;

    let mut seqs: Vec<FeatureSeq> = Vec::new();
    for sig in signatures {
        if let Some(f) = extract_features(engine, sig, len) {
            seqs.push(f);
        }
    }
    let m = seqs.len();
    if m < 2 {
        return None;
    }

    let mut mu_phi_xy = vec![0.0f32; len];
    let mut mu_phi_h = vec![0.0f32; len];
    let mut mu_pressure = vec![0.0f32; len];
    let mut sigma_phi_xy = vec![0.0f32; len];
    let mut sigma_phi_h = vec![0.0f32; len];
    let mut sigma_pressure = vec![0.0f32; len];

    let denom = (m - 1) as f32; // 표본 표준편차. m>=2 보장.

    for u in 0..len {
        // 위치 u 의 각 특징 값 모음
        let xy: Vec<f32> = seqs.iter().map(|s| s.phi_xy[u]).collect();
        let h: Vec<f32> = seqs.iter().map(|s| s.phi_h[u]).collect();
        let pr: Vec<f32> = seqs.iter().map(|s| s.pressure[u]).collect();

        // μ : 원형 평균(phi) / 산술 평균(pressure)
        mu_phi_xy[u] = circular_mean(&xy);
        mu_phi_h[u] = circular_mean(&h);
        mu_pressure[u] = pr.iter().sum::<f32>() / m as f32;

        // σ : 원형 차이 기반(phi) / 일반(pressure). 분산 바닥값 적용.
        let mut var_xy = 0.0f32;
        let mut var_h = 0.0f32;
        let mut var_pr = 0.0f32;
        for i in 0..m {
            let dxy = {
                let d = xy[i] - mu_phi_xy[u];
                d.sin().atan2(d.cos())
            };
            let dh = {
                let d = h[i] - mu_phi_h[u];
                d.sin().atan2(d.cos())
            };
            let dpr = pr[i] - mu_pressure[u];
            var_xy += dxy * dxy;
            var_h += dh * dh;
            var_pr += dpr * dpr;
        }
        sigma_phi_xy[u] = (var_xy / denom).sqrt().max(cfg.sigma_floor);
        sigma_phi_h[u] = (var_h / denom).sqrt().max(cfg.sigma_floor);
        sigma_pressure[u] = (var_pr / denom).sqrt().max(cfg.sigma_floor);
    }

    Some(SignatureTemplate {
        feature_len: len,
        enrolled_count: m,
        mu_phi_xy,
        sigma_phi_xy,
        mu_phi_h,
        sigma_phi_h,
        mu_pressure,
        sigma_pressure,
        under_recommended: m < cfg.recommended_count,
    })
}
