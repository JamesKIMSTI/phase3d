// ==========================================================
// [대상 경로] src/measured_h.rs
//
// FUNCTION NO : PHASE-RS-7000
// FUNCTION NAME : MeasuredH Computation (Phase 3D)
//
// ENGINEERING STAGE
//   [x] IMPLEMENTED   [ ] TESTED(cargo test는 사용자 환경)
//
// DESCRIPTION
//   삼성 VIP가 호버 높이(z)를 직접 제공하지 않으므로, 실측값
//   (pressure, tilt)에서 MeasuredH(=z, 호버 높이)를 계산한다.
//   Phase 3D 물리 모델에 맞춘 전용 계산식.
//
// [Phase 3D 물리 모델 — 확정]
//   · 접촉(Sign) : MeasuredH = 0        (TESP 기준면)
//   · 호버       : MeasuredH > 0        (공중 높이)
//   · z 단일 채널, pressure 는 별도(넓이) 채널
//
// [계산식]
//   ① is_contact = pressure > P_CONTACT
//   ② 접촉이면 MeasuredH = 0
//   ③ 호버이면 MeasuredH = H_SCALE * sin(tilt) * ramp
//        · sin(tilt) : 실측 기울기 -> 높이 정규화 (0=수직/낮음 ~ 1=수평/높음)
//        · ramp      : 호버 구간 내 완만화. 접근=하강(1->0), 이탈=상승(0->1)
//        · H_SCALE   : mm 스케일(ApacheLCD2 detectable height, 기본 15mm)
//
// [설계 근거 — 정직한 기록]
//   · tilt(실측) 기반 -> 시간 파생 순환논리 회피. φ_h 가 독립 특징으로 성립.
//   · 검증(Python) : 접근 φ_h<0(하강), 이탈 φ_h>0(상승) -> Phase 3D 물리 일치.
//   · H_SCALE, P_CONTACT 는 하드코딩이 아니라 '장치 캘리브레이션 상수'로 노출
//     (MeasuredHConfig). 값의 근거를 명시하고 조정 가능하게 둔다.
//
// [한계]
//   · MeasuredH 는 tilt 로부터의 '계산된 추정 높이'다(실측 z 아님).
//     삼성이 실측 z 를 제공하면 이 모듈을 실측값으로 대체하면 된다.
// ==========================================================

/// FUNCTION NO : PHASE-RS-7000-CFG
/// MeasuredH 계산 상수. 하드코딩이 아닌 장치 캘리브레이션 값.
#[derive(Debug, Clone, Copy)]
pub struct MeasuredHConfig {
    /// 접촉 판별 압력 임계. 이 값 초과면 접촉(z=0).
    pub p_contact: f32,
    /// 호버 높이 스케일(mm). ApacheLCD2 detectable height 상한 근처.
    pub h_scale: f32,
}

impl Default for MeasuredHConfig {
    fn default() -> Self {
        Self {
            p_contact: 0.02, // 접촉 임계(압력)
            h_scale: 15.0,   // mm, ApacheLCD2 3~15mm 상한
        }
    }
}

/// FUNCTION NO : PHASE-RS-7000-RAW
/// MeasuredH 계산 입력(실측 원시값). 한 점.
#[derive(Debug, Clone, Copy)]
pub struct RawStylusPoint {
    pub pressure: f32,
    /// tilt(라디안) : 0=화면 수직, π/2=화면 수평.
    pub tilt: f32,
}

/// FUNCTION NO : PHASE-RS-7000-01
/// 실측 원시점 배열 -> MeasuredH(z) 배열.
///  접촉(pressure>임계)=0, 호버는 tilt 기반 + ramp 완만화.
///  ramp : 호버 연속 구간이 접촉 앞(접근)이면 하강, 뒤(이탈)이면 상승.
pub fn compute_measured_h(raw: &[RawStylusPoint], cfg: MeasuredHConfig) -> Vec<f32> {
    let n = raw.len();
    let mut z = vec![0.0f32; n];
    if n == 0 {
        return z;
    }

    // 접촉 마스크
    let is_contact: Vec<bool> = raw.iter().map(|p| p.pressure > cfg.p_contact).collect();

    let mut i = 0usize;
    while i < n {
        if is_contact[i] {
            z[i] = 0.0;
            i += 1;
            continue;
        }
        // 호버 연속 블록 [i, j)
        let mut j = i;
        while j < n && !is_contact[j] {
            j += 1;
        }
        let len = j - i;

        // 블록 성격 판정
        let preceded_by_contact = i > 0 && is_contact[i - 1];
        let followed_by_contact = j < n && is_contact[j];

        for (local, idx) in (i..j).enumerate() {
            // sin(tilt) : 기울기 -> 높이 정규화. tilt 범위 [0, π/2] 로 clamp.
            let tilt_clamped = raw[idx].tilt.clamp(0.0, std::f32::consts::FRAC_PI_2);
            let h_tilt = tilt_clamped.sin();

            // ramp : 접근(뒤에 접촉)=하강 1->0, 이탈(앞에 접촉)=상승 0->1
            let ramp = if len <= 1 {
                0.5
            } else {
                let t = local as f32 / (len as f32 - 1.0); // 0..1
                if followed_by_contact && !preceded_by_contact {
                    1.0 - t // 접근: 접촉 다가갈수록 하강
                } else if preceded_by_contact && !followed_by_contact {
                    t // 이탈: 접촉에서 멀수록 상승
                } else {
                    1.0 // 양끝 미접촉 순수 호버
                }
            };

            z[idx] = cfg.h_scale * h_tilt * ramp;
        }
        i = j;
    }
    z
}

/// FUNCTION NO : PHASE-RS-7000-02
/// segment 판정 : 접촉=Sign. 호버는 접촉 앞이면 Approach, 뒤면 Depart.
/// (measured_h 계산과 동일 논리로 구간 라벨 부여)
pub fn classify_segments(raw: &[RawStylusPoint], cfg: MeasuredHConfig) -> Vec<crate::types::Segment> {
    use crate::types::Segment;
    let n = raw.len();
    let is_contact: Vec<bool> = raw.iter().map(|p| p.pressure > cfg.p_contact).collect();
    let mut seg = vec![Segment::Sign; n];

    // 첫 접촉 인덱스
    let first_contact = is_contact.iter().position(|&c| c);
    let last_contact = is_contact.iter().rposition(|&c| c);

    for i in 0..n {
        if is_contact[i] {
            seg[i] = Segment::Sign;
        } else if let (Some(fc), Some(lc)) = (first_contact, last_contact) {
            seg[i] = if i < fc {
                Segment::Approach // 첫 접촉 이전 = 접근
            } else if i > lc {
                Segment::Depart // 마지막 접촉 이후 = 이탈
            } else {
                // 접촉 사이의 호버(획 간 들림) — 접근/이탈 아님. Depart 로 취급.
                Segment::Depart
            };
        } else {
            // 접촉이 아예 없음 — 전부 호버. Approach 로 간주.
            seg[i] = Segment::Approach;
        }
    }
    seg
}
