// ==========================================================
// [대상 경로] src/verification.rs
//
// FUNCTION NO : PHASE-RS-5000
// FUNCTION NAME : Signature Verification (Rust) — 확장특징 + 시그모이드 확신도
//
// ENGINEERING STAGE
//   [x] IMPLEMENTED   [ ] TESTED(cargo test는 사용자 환경)
//
// DESCRIPTION
//   입력 서명을 등록 템플릿(μ,σ)과 대조해 거리 점수를 계산하고,
//   시그모이드로 0~1 확신도(confidence)로 변환한다.
//
//   특징(3종) : phi_xy, phi_h, pressure (호버·압력으로 숙련위조 방어).
//   거리 : 위치별 정규화 차이의 평균.
//
//   ★ 시그모이드 확신도 (가) :
//     confidence = 1 / (1 + exp( k · (score − Θ) ))
//       · score ≪ Θ → confidence ≈ 1 (확실히 본인)
//       · score = Θ  → confidence = 0.5 (경계)
//       · score ≫ Θ  → confidence ≈ 0 (확실히 위조)
//     Θ : 중심점(0.5 지점). k : 기울기(경계 날카로움).
//
//   ★ 검증(Python) — k 튜닝이 핵심 :
//     k 를 본인 분포폭으로 잡으면 폭발(k=55 → 전부 0). 잘못.
//     k 는 '본인-위조 간격'으로 잡아야 함 : k = logit(0.9)/gap_half ≈ 2.197/gap_half.
//     올바른 튜닝 시 — 본인 0.90~0.95, 숙련위조 0.01~0.10 (0.5 경계 완전분리).
//
// ★ 정직한 핵심 — Θ, k 는 하드코딩하지 않는다 :
//   calibrate() 가 등록 서명(+선택적 위조 표본)으로부터 Θ, k 후보를 제안한다.
//   위조 표본이 없으면 Θ는 genuine 평균+margin 으로만 정하는 잠정값이며,
//   실제 impostor 데이터로 FMR/FNMR 확정이 필요하다.
// ==========================================================

use crate::engine::Phase3dEngine;
use crate::enrollment::SignatureTemplate;
use crate::phase::circular_difference;
use crate::types::TrajectoryPoint;

/// FUNCTION NO : PHASE-RS-5000-CAL
/// 시그모이드 파라미터. Θ(중심), k(기울기).
#[derive(Debug, Clone, Copy)]
pub struct SigmoidCalibration {
    pub theta: f32,
    pub k: f32,
}

/// FUNCTION NO : PHASE-RS-5000-RESULT
#[derive(Debug, Clone, Copy)]
pub struct VerificationResult {
    /// 거리 점수(낮을수록 본인).
    pub score: f32,
    /// 시그모이드 확신도 0~1(높을수록 본인). 캘리브레이션 있을 때만 Some.
    pub confidence: Option<f32>,
    pub valid_positions: usize,
    pub decision: Option<Decision>,
}

/// FUNCTION NO : PHASE-RS-5000-DEC
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Genuine,
    Impostor,
    FailureToAcquire,
}

/// FUNCTION NO : PHASE-RS-5000-SIG
/// 시그모이드 : score → confidence(0~1). 낮은 score가 높은 confidence.
pub fn sigmoid_confidence(score: f32, cal: SigmoidCalibration) -> f32 {
    1.0 / (1.0 + (cal.k * (score - cal.theta)).exp())
}

/// FUNCTION NO : PHASE-RS-5000-01
/// 거리 점수 계산(3특징). cal 이 있으면 confidence·판정까지.
///  - cal: Option<SigmoidCalibration>  ← 미확정이면 None (점수만)
///  - accept_confidence : 통과 최소 확신도(예: 0.5). cal 있을 때만 사용.
pub fn verify(
    engine: &Phase3dEngine,
    template: &SignatureTemplate,
    query_raw: &[TrajectoryPoint],
    cal: Option<SigmoidCalibration>,
    accept_confidence: f32,
) -> VerificationResult {
    let len = template.feature_len;
    let result = engine.process(query_raw);

    if result.phases.len() < len
        || result.geometry.len() < len
        || result.resampled.len() < len
    {
        return VerificationResult {
            score: f32::INFINITY,
            confidence: cal.map(|_| 0.0),
            valid_positions: 0,
            decision: Some(Decision::FailureToAcquire),
        };
    }

    let mut acc = 0.0f32;
    let mut valid = 0usize;
    for u in 0..len {
        if !result.phases[u].valid {
            continue;
        }
        let phi_xy_q = result.phases[u].phi_xy;
        let phi_h_q = result.phases[u].phi_h;
        let pressure_q = result.resampled[u].pressure;

        let d_xy = circular_difference(phi_xy_q, template.mu_phi_xy[u]).abs();
        let d_h = circular_difference(phi_h_q, template.mu_phi_h[u]).abs();
        let d_pr = (pressure_q - template.mu_pressure[u]).abs();

        let z_xy = d_xy / template.sigma_phi_xy[u];
        let z_h = d_h / template.sigma_phi_h[u];
        let z_pr = d_pr / template.sigma_pressure[u];

        acc += (z_xy + z_h + z_pr) / 3.0;
        valid += 1;
    }

    if valid == 0 {
        return VerificationResult {
            score: f32::INFINITY,
            confidence: cal.map(|_| 0.0),
            valid_positions: 0,
            decision: Some(Decision::FailureToAcquire),
        };
    }

    let score = acc / valid as f32;

    // 시그모이드 확신도 + 판정(캘리브레이션이 있을 때만)
    let (confidence, decision) = match cal {
        Some(c) => {
            let conf = sigmoid_confidence(score, c);
            let dec = if conf >= accept_confidence {
                Decision::Genuine
            } else {
                Decision::Impostor
            };
            (Some(conf), Some(dec))
        }
        None => (None, None),
    };

    VerificationResult {
        score,
        confidence,
        valid_positions: valid,
        decision,
    }
}

/// FUNCTION NO : PHASE-RS-5000-02
/// 시그모이드 캘리브레이션 — Θ, k 후보 제안.
///
/// 두 경우 :
///  (A) 위조 표본이 있으면(권장) : Θ = (본인최대 + 위조최소)/2,
///      k = logit(0.9)/gap_half. 본인/위조를 0.9/0.1 로 부드럽게 가름.
///  (B) 위조 표본이 없으면(잠정) : Θ = 본인평균 + margin_k·본인표준편차,
///      k = logit(0.9)/(Θ − 본인평균). impostor 데이터로 확정 필요.
///
/// impostor_signatures 가 비어 있으면 (B), 있으면 (A).
pub fn calibrate(
    engine: &Phase3dEngine,
    template: &SignatureTemplate,
    genuine_signatures: &[Vec<TrajectoryPoint>],
    impostor_signatures: &[Vec<TrajectoryPoint>],
    margin_k: f32,
) -> Option<SigmoidCalibration> {
    // genuine self-score
    let mut g: Vec<f32> = Vec::new();
    for sig in genuine_signatures {
        let r = verify(engine, template, sig, None, 0.5);
        if r.score.is_finite() {
            g.push(r.score);
        }
    }
    if g.is_empty() {
        return None;
    }

    let logit_09 = 2.1972246_f32; // ln(0.9/0.1)

    if !impostor_signatures.is_empty() {
        // (A) 위조 표본 있음
        let mut im: Vec<f32> = Vec::new();
        for sig in impostor_signatures {
            let r = verify(engine, template, sig, None, 0.5);
            if r.score.is_finite() {
                im.push(r.score);
            }
        }
        if !im.is_empty() {
            let g_max = g.iter().cloned().fold(f32::MIN, f32::max);
            let i_min = im.iter().cloned().fold(f32::MAX, f32::min);
            let theta = (g_max + i_min) / 2.0;
            let gap_half = ((i_min - g_max) / 2.0).abs().max(1e-3);
            let k = logit_09 / gap_half;
            return Some(SigmoidCalibration { theta, k });
        }
    }

    // (B) 위조 표본 없음 — 잠정
    let n = g.len() as f32;
    let mean = g.iter().sum::<f32>() / n;
    let var = g.iter().map(|s| (s - mean) * (s - mean)).sum::<f32>() / n;
    let std = var.sqrt();
    let theta = mean + margin_k * std;
    let k = logit_09 / (theta - mean).abs().max(1e-3);
    Some(SigmoidCalibration { theta, k })
}

// ==========================================================
// (가) 통합 인증 : 역주행(1층) + tolerance(2층) + 시그모이드(3층)
//
// FUNCTION NO : PHASE-RS-5100
// FUNCTION NAME : Full Verification (2-layer)
//
// ENGINEERING STAGE
//   [x] IMPLEMENTED   [ ] TESTED(cargo test는 사용자 환경)
//
// DESCRIPTION
//   우리가 설계한 통합 인증. 기존 verify()는 건드리지 않고 새로 추가.
//
//   [1층] 역주행 차단 (hard gate) — rotation.rs
//     획별 CCW/CW 가 등록과 반대면 즉시 거부(교통 위반).
//     tolerance 계산 이전에 차단. 위조자가 모양을 베껴도 방향이 다르면 탈락.
//
//   [2층] Tolerance (soft judge) — 기존 verify() 로직 재사용
//     phi_xy, phi_h, pressure 의 μ,σ 거리 점수 → 시그모이드 confidence.
//
//   [정직한 범위] 속도 벡터 특징(velocity.rs)은 '점수 결합' 대신
//     별도 리포트로 제공한다. 이유: 속도 크기는 세션 변동이 커서
//     tolerance 점수에 바로 합치면 FRR 를 흔들 수 있다. 세션 정규화
//     확정 전까지는 velocity 를 '보조 지표'로 노출(설명가능성 유지).
//     approach_ratio(0~1 비율)는 변동에 강하므로 우선 리포트한다.
// ==========================================================

use crate::rotation::{check_wrong_way, direction_pattern, StrokeDirection};
use crate::velocity::{compute_velocity_features, summarize, VelocitySummary};

/// FUNCTION NO : PHASE-RS-5100-RESULT
#[derive(Debug, Clone)]
pub struct FullVerificationResult {
    /// 최종 판정.
    pub decision: Decision,
    /// 역주행으로 차단됐는가(1층).
    pub blocked_wrong_way: bool,
    /// 2층 tolerance 결과(역주행 차단 시 score=INF).
    pub tolerance: VerificationResult,
    /// 속도 벡터 보조 지표(설명가능성).
    pub velocity: VelocitySummary,
    /// 역주행 비교 상세.
    pub wrong_way_compared: usize,
    pub wrong_way_matched: usize,
}

/// FUNCTION NO : PHASE-RS-5100-01
/// 통합 인증. 획 리스트(strokes) + 평탄 궤적(flat) 을 받는다.
///  strokes : 역주행(획별) 계산용. read_raw_csv_by_stroke 의 strokes.
///  flat    : tolerance/velocity 계산용. 같은 소스의 flat.
///  enrolled_dirs : 등록 서명의 획별 방향 패턴(등록 시 저장).
pub fn verify_full(
    engine: &Phase3dEngine,
    template: &SignatureTemplate,
    strokes: &[Vec<TrajectoryPoint>],
    flat: &[TrajectoryPoint],
    enrolled_dirs: &[StrokeDirection],
    cal: Option<SigmoidCalibration>,
    accept_confidence: f32,
    neutral_threshold: f32,
) -> FullVerificationResult {
    // ---- 1층 : 역주행 차단 ----
    let query_dirs = direction_pattern(strokes, neutral_threshold);
    let ww = check_wrong_way(enrolled_dirs, &query_dirs);

    // 속도 보조 지표(항상 계산 — 설명용)
    let sg = engine.savitzky_golay();
    let vel = summarize(&compute_velocity_features(flat, sg));

    if ww.is_wrong_way {
        // 역주행 → 즉시 거부. tolerance 계산 안 함.
        return FullVerificationResult {
            decision: Decision::Impostor,
            blocked_wrong_way: true,
            tolerance: VerificationResult {
                score: f32::INFINITY,
                confidence: cal.map(|_| 0.0),
                valid_positions: 0,
                decision: Some(Decision::Impostor),
            },
            velocity: vel,
            wrong_way_compared: ww.compared,
            wrong_way_matched: ww.matched,
        };
    }

    // ---- 2층 : tolerance(기존 verify 재사용) ----
    let tol = verify(engine, template, flat, cal, accept_confidence);

    let decision = tol.decision.unwrap_or(Decision::Impostor);

    FullVerificationResult {
        decision,
        blocked_wrong_way: false,
        tolerance: tol,
        velocity: vel,
        wrong_way_compared: ww.compared,
        wrong_way_matched: ww.matched,
    }
}
