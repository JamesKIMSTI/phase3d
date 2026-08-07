// ==========================================================
// [대상 경로] src/types.rs
//
// FUNCTION NO : PHASE-RS-0001
// FUNCTION NAME : Phase3d Common Types (Rust)
//
// ENGINEERING STAGE
//   [ ] DRAFT
//   [x] IMPLEMENTED
//   [ ] TESTED        <- cargo test 는 사용자 환경에서
//   [ ] VALIDATED
//
// DESCRIPTION
//   위상+안정미분 계산 엔진의 공통 타입. Kotlin/C++ 엔진과 1:1 대응.
//   순수 std, unsafe 없음.
//
//   용어(확정) : Approach(시작호버) / Sign(접촉) / Depart(완료호버)
//   z축(확정)  : 호버 z=MeasuredH, 접촉 z=0. 압력은 z가 아닌 넓이 채널.
//
// RUST 이식의 이점 (C++ 타협 제거) :
//   - measured_h 를 Option<f32> 로 표현 -> Kotlin Float? 와 정확히 1:1.
//     C++판은 null이 없어 hasMeasuredH: bool 플래그로 우회했으나, 여기선 불필요.
//     "호버 높이 없음(접촉/미지원)" = None, "호버 높이 있음" = Some(h).
//   - 상태 enum 은 match 강제 -> Approach/Sign/Depart 누락이 컴파일 타임에 잡힘.
// ==========================================================

/// FUNCTION NO : PHASE-RS-0001-A
/// ZSpace 3구간(개인 행동 위상).
/// match 에서 셋 중 하나라도 빠지면 컴파일 에러 -> 상태 누락 원천 차단.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Segment {
    Approach, // 시작 호버 — 1차 행동
    Sign,     // 접촉 서명 — z=0
    Depart,   // 완료 호버 — 2차 행동
}

/// FUNCTION NO : PHASE-RS-0001-B
/// 궤적 한 점.
///  - z          : 높이 단일 채널(호버=MeasuredH, 접촉=0). 계산에 쓰는 최종 z.
///  - measured_h : 원시 호버 높이. 접촉이거나 장치 미지원이면 None.
///                 Kotlin Float? 와 1:1. z 계산의 출처를 왜곡 없이 보존한다.
///  - pressure   : 넓이(붓글씨) 채널. 위상/곡률 z에 미사용.
#[derive(Debug, Clone, Copy)]
pub struct TrajectoryPoint {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub timestamp_ms: i64,
    pub segment: Segment,
    pub measured_h: Option<f32>, // 호버 높이(없으면 None) — C++ bool 플래그 우회 제거
    pub pressure: f32,
}

impl TrajectoryPoint {
    /// FUNCTION NO : PHASE-RS-0001-B1
    /// 접촉점 생성 : z=0(평면), measured_h=None(호버 아님), 압력은 넓이 채널.
    pub fn contact(x: f32, y: f32, timestamp_ms: i64, pressure: f32) -> Self {
        Self {
            x,
            y,
            z: 0.0,
            timestamp_ms,
            segment: Segment::Sign,
            measured_h: None,
            pressure,
        }
    }

    /// FUNCTION NO : PHASE-RS-0001-B2
    /// 호버점 생성 : z=측정 높이, measured_h=Some(h).
    /// segment 는 접촉 전이면 Approach, 접촉 후면 Depart 로 호출측이 지정.
    pub fn hover(x: f32, y: f32, timestamp_ms: i64, height: f32, segment: Segment) -> Self {
        Self {
            x,
            y,
            z: height,
            timestamp_ms,
            segment,
            measured_h: Some(height),
            pressure: 0.0,
        }
    }
}

/// FUNCTION NO : PHASE-RS-0001-C
/// 한 점에서의 위상 계산 결과.
///  - phi_xy : 평면 진행 방향 atan2(y', x')
///  - phi_h  : 높이 진행 위상 atan2(z', sqrt(x'^2+y'^2))
#[derive(Debug, Clone, Copy)]
pub struct PhaseSample {
    pub phi_xy: f32,
    pub phi_h: f32,
    pub valid: bool,
}

/// FUNCTION NO : PHASE-RS-0001-D
/// 한 점에서의 기하 계산 결과.
///  - curvature_xy : 평면 곡률 (접촉/전체 공통)
///  - curvature_3d : 3D 곡률 |r'×r''|/|r'|^3 (호버에서 의미)
///  - torsion      : 비틀림 τ (호버에서만 유효, 접촉 z=0이면 0)
#[derive(Debug, Clone, Copy)]
pub struct GeometrySample {
    pub curvature_xy: f32,
    pub curvature_3d: f32,
    pub torsion: f32,
    pub valid: bool,
}
