// ==========================================================
// [대상 경로] src/rotation.rs
//
// FUNCTION NO : PHASE-RS-2300
// FUNCTION NAME : Rotation Direction / Wrong-Way (역주행) Gate
//
// ENGINEERING STAGE
//   [x] IMPLEMENTED   [ ] TESTED(cargo test는 사용자 환경)
//
// DESCRIPTION
//   벡터만이 감별하는 획(stroke)별 회전방향(CCW/CW)과 진행방향.
//   '역주행 차단' : 위조자가 서명 모양을 완벽히 베껴도, 획을 반대
//   방향으로 그으면(CCW를 CW로) 즉시 거부. 자동차 역주행과 동일 원리 —
//   같은 도로(경로)라도 진행방향이 반대면 치명적 위반.
//
//   스칼라(형상)는 '같은 원'이라 통과시키지만, 벡터 외적은 방향을 잡는다.
//
// [계산]
//   회전방향 rotation = Σ (v1.x·v2.y − v1.y·v2.x)   외적 z성분 누적
//     > 0 → CCW(반시계),  < 0 → CW(시계)
//   진행방향 heading   = atan2(end.y−start.y, end.x−start.x)
//
// [인증 규칙 — hard gate]
//   등록 서명의 획별 CCW/CW 패턴 저장.
//   인증 시 획별 방향이 반대면 역주행 → 즉시 거부(tolerance 이전 단계).
//
// [검증(Python)]
//   같은 원 CCW +419.1 / CW -419.1 (부호 반대).
//   다중 stroke [CCW,CW] vs 역주행 [CW,CCW] → 0/2 일치 → 차단.
//   본인끼리 [CCW,CW] vs [CCW,CW] → 2/2 → 정상 통과(오거부 없음).
// ==========================================================

use crate::types::TrajectoryPoint;

/// FUNCTION NO : PHASE-RS-2300-DIR
/// 회전 방향.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RotationDir {
    /// 반시계(외적 누적 > 임계)
    Ccw,
    /// 시계(외적 누적 < -임계)
    Cw,
    /// 방향성 약함(직선/짧은 획) — 회전 판정 보류
    Neutral,
}

/// FUNCTION NO : PHASE-RS-2300-STROKE
/// 한 획의 방향 특징.
#[derive(Debug, Clone, Copy)]
pub struct StrokeDirection {
    /// 회전 외적 누적값(부호=방향, 크기=회전량).
    pub rotation: f32,
    pub dir: RotationDir,
    /// 진행 방향(라디안, 시작->끝).
    pub heading: f32,
    pub point_count: usize,
}

/// FUNCTION NO : PHASE-RS-2300-01
/// 한 획(점들) -> 방향 특징.
///  neutral_threshold : |rotation| 이 이 값 이하면 Neutral(직선 취급).
pub fn stroke_direction(points: &[TrajectoryPoint], neutral_threshold: f32) -> StrokeDirection {
    let n = points.len();
    if n < 3 {
        // 점 부족 -> 회전 판정 불가
        let heading = if n >= 2 {
            (points[n - 1].y - points[0].y).atan2(points[n - 1].x - points[0].x)
        } else {
            0.0
        };
        return StrokeDirection {
            rotation: 0.0,
            dir: RotationDir::Neutral,
            heading,
            point_count: n,
        };
    }

    // 외적 z성분 누적
    let mut acc = 0.0f32;
    for i in 1..n - 1 {
        let v1x = points[i].x - points[i - 1].x;
        let v1y = points[i].y - points[i - 1].y;
        let v2x = points[i + 1].x - points[i].x;
        let v2y = points[i + 1].y - points[i].y;
        acc += v1x * v2y - v1y * v2x;
    }

    let dir = if acc > neutral_threshold {
        RotationDir::Ccw
    } else if acc < -neutral_threshold {
        RotationDir::Cw
    } else {
        RotationDir::Neutral
    };

    let heading = (points[n - 1].y - points[0].y).atan2(points[n - 1].x - points[0].x);

    StrokeDirection {
        rotation: acc,
        dir,
        heading,
        point_count: n,
    }
}

/// FUNCTION NO : PHASE-RS-2300-02
/// 서명(획 리스트) -> 획별 방향 패턴.
pub fn direction_pattern(
    strokes: &[Vec<TrajectoryPoint>],
    neutral_threshold: f32,
) -> Vec<StrokeDirection> {
    strokes
        .iter()
        .map(|s| stroke_direction(s, neutral_threshold))
        .collect()
}

/// FUNCTION NO : PHASE-RS-2300-RESULT
/// 역주행 검사 결과.
#[derive(Debug, Clone)]
pub struct WrongWayResult {
    /// 역주행(방향 반대) 획이 하나라도 있으면 true -> 거부.
    pub is_wrong_way: bool,
    /// 비교 가능한 획 중 방향 일치 개수.
    pub matched: usize,
    /// 비교한 획 개수(둘 다 Neutral 아닌 획).
    pub compared: usize,
}

/// FUNCTION NO : PHASE-RS-2300-03
/// 역주행 차단 게이트. 등록 패턴 vs 인증 패턴 비교.
///  규칙: 둘 다 방향성이 뚜렷한(CCW/CW) 획에서 방향이 반대면 역주행.
///        하나라도 반대면 is_wrong_way=true (즉시 거부).
///  Neutral(직선) 획은 방향 비교에서 제외(오거부 방지).
///  획 수가 다르면 공통 최소 개수까지 비교.
pub fn check_wrong_way(
    enrolled: &[StrokeDirection],
    query: &[StrokeDirection],
) -> WrongWayResult {
    let m = enrolled.len().min(query.len());
    let mut matched = 0usize;
    let mut compared = 0usize;
    let mut wrong = false;

    for i in 0..m {
        let e = enrolled[i].dir;
        let q = query[i].dir;
        // 둘 다 방향성 뚜렷할 때만 비교
        if e != RotationDir::Neutral && q != RotationDir::Neutral {
            compared += 1;
            if e == q {
                matched += 1;
            } else {
                // CCW vs CW = 역주행
                wrong = true;
            }
        }
    }

    WrongWayResult {
        is_wrong_way: wrong,
        matched,
        compared,
    }
}
