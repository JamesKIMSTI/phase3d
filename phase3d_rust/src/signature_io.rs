// ==========================================================
// [대상 경로] src/signature_io.rs
//
// FUNCTION NO : PHASE-RS-6000
// FUNCTION NAME : Signature CSV I/O (Rust)
//
// ENGINEERING STAGE
//   [x] IMPLEMENTED   [ ] TESTED(cargo test는 사용자 환경)
//
// DESCRIPTION
//   실기(SM-S908N)에서 수집한 서명 궤적을 CSV로 읽고 쓴다.
//   의존성 0 (std only) — 단순 CSV라 외부 파서 불필요.
//
//   CSV 형식 (헤더 1줄 + 데이터, 한 줄 = 한 점) :
//     x,y,z,timestamp,pressure,segment,measured_h
//     · timestamp  : 원시 밀리초(계산용). 시간 위상(속도·리듬) 보존.
//                    ※ 소수 변환은 위상·속도 계산 이후의 보안 단계에서 별도 수행.
//                      본 I/O 는 원시 timestamp 만 다룬다(계산 무결성).
//     · segment    : 0=Approach, 1=Sign, 2=Depart
//     · measured_h : 호버 높이. 접촉/미지원이면 빈칸("") -> None (Option<f32> 보존)
//
// 정직한 한계 :
//   - 단순 CSV 파서(쉼표 분할). 필드에 쉼표/따옴표가 없다고 가정(좌표·수치라 안전).
//   - 손상된 줄은 건너뛰되, 건너뛴 수를 보고한다(조용한 실패 금지).
// ==========================================================

use crate::types::{Segment, TrajectoryPoint};
use std::fs::File;
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::Path;

const CSV_HEADER: &str = "x,y,z,timestamp,pressure,segment,measured_h";

/// FUNCTION NO : PHASE-RS-6000-SEG / segment enum <-> 정수 코드
fn segment_to_code(s: Segment) -> u8 {
    match s {
        Segment::Approach => 0,
        Segment::Sign => 1,
        Segment::Depart => 2,
    }
}

fn code_to_segment(c: u8) -> Option<Segment> {
    match c {
        0 => Some(Segment::Approach),
        1 => Some(Segment::Sign),
        2 => Some(Segment::Depart),
        _ => None, // 알 수 없는 코드 -> 손상으로 간주(가짜 기본값 금지)
    }
}

/// FUNCTION NO : PHASE-RS-6000-W
/// 궤적을 CSV 파일로 저장. 원시 timestamp 그대로.
pub fn write_csv<P: AsRef<Path>>(path: P, points: &[TrajectoryPoint]) -> std::io::Result<()> {
    let file = File::create(path)?;
    let mut w = BufWriter::new(file);
    writeln!(w, "{}", CSV_HEADER)?;
    for p in points {
        // measured_h : None 이면 빈칸
        let mh = match p.measured_h {
            Some(h) => format!("{}", h),
            None => String::new(),
        };
        writeln!(
            w,
            "{},{},{},{},{},{},{}",
            p.x,
            p.y,
            p.z,
            p.timestamp_ms,
            p.pressure,
            segment_to_code(p.segment),
            mh
        )?;
    }
    w.flush()?;
    Ok(())
}

/// FUNCTION NO : PHASE-RS-6000-R-RESULT
/// 읽기 결과. 손상 줄 수를 함께 보고(조용한 실패 금지).
pub struct LoadResult {
    pub points: Vec<TrajectoryPoint>,
    pub skipped_lines: usize,
}

/// FUNCTION NO : PHASE-RS-6000-R
/// CSV 파일을 읽어 궤적으로. 헤더 1줄 건너뜀. 손상 줄은 skip 하고 카운트.
pub fn read_csv<P: AsRef<Path>>(path: P) -> std::io::Result<LoadResult> {
    let file = File::open(path)?;
    let reader = BufReader::new(file);

    let mut points = Vec::new();
    let mut skipped = 0usize;

    for (idx, line_res) in reader.lines().enumerate() {
        let line = line_res?;
        if idx == 0 {
            continue; // 헤더
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        match parse_line(trimmed) {
            Some(p) => points.push(p),
            None => skipped += 1,
        }
    }

    Ok(LoadResult {
        points,
        skipped_lines: skipped,
    })
}

/// FUNCTION NO : PHASE-RS-6000-P
/// 한 줄 파싱. 필드 7개. 실패 시 None(가짜 채움 금지).
fn parse_line(line: &str) -> Option<TrajectoryPoint> {
    let f: Vec<&str> = line.split(',').collect();
    if f.len() != 7 {
        return None;
    }
    let x: f32 = f[0].trim().parse().ok()?;
    let y: f32 = f[1].trim().parse().ok()?;
    let z: f32 = f[2].trim().parse().ok()?;
    let timestamp_ms: i64 = f[3].trim().parse().ok()?;
    let pressure: f32 = f[4].trim().parse().ok()?;
    let seg_code: u8 = f[5].trim().parse().ok()?;
    let segment = code_to_segment(seg_code)?;

    // measured_h : 빈칸이면 None, 값 있으면 Some
    let mh_str = f[6].trim();
    let measured_h: Option<f32> = if mh_str.is_empty() {
        None
    } else {
        Some(mh_str.parse().ok()?)
    };

    Some(TrajectoryPoint {
        x,
        y,
        z,
        timestamp_ms,
        segment,
        measured_h,
        pressure,
    })
}

// ==========================================================
// (B) 방식 : 실기 원시값 CSV -> MeasuredH 계산 -> 궤적
//
// FUNCTION NO : PHASE-RS-6000-B
// DESCRIPTION
//   삼성 앱(Compose)이 저장한 '원시값 CSV'를 읽는다. z 없음.
//   읽으면서 measured_h.rs 의 계산식으로 MeasuredH(z)를 계산해 채운다.
//
//   원시 CSV 형식 (헤더 1줄 + 데이터) :
//     strokeId,x,y,pressure,timestamp,azimuth,tilt
//     · strokeId : 획 번호(다중 stroke 순서 보존)
//     · azimuth, tilt : 라디안(펜 자세). MeasuredH 계산에 tilt 사용.
//     · z 는 CSV에 없음 -> Rust가 tilt로 계산(= (B) 방식 핵심).
//
//   segment 도 pressure 기반으로 Rust가 판정(classify_segments).
// ==========================================================

use crate::measured_h::{classify_segments, compute_measured_h, MeasuredHConfig, RawStylusPoint};

const RAW_CSV_HEADER: &str = "strokeId,x,y,pressure,timestamp,azimuth,tilt";

/// FUNCTION NO : PHASE-RS-6000-B-RESULT
pub struct RawLoadResult {
    pub points: Vec<TrajectoryPoint>,
    pub skipped_lines: usize,
    /// 계산된 MeasuredH 통계(검증용) : 호버 점 최대 z.
    pub max_hover_z: f32,
}

/// 원시 CSV 한 줄 파싱 결과(중간 표현).
struct RawRow {
    stroke_id: i32,
    x: f32,
    y: f32,
    pressure: f32,
    timestamp_ms: i64,
    #[allow(dead_code)]
    azimuth: f32,
    tilt: f32,
}

/// FUNCTION NO : PHASE-RS-6000-B-01
/// 원시값 CSV -> MeasuredH 계산 -> Vec<TrajectoryPoint>.
///  (B) 방식 : Kotlin은 원시값만 저장, z 계산은 여기(Rust) 한 곳.
pub fn read_raw_csv<P: AsRef<Path>>(
    path: P,
    cfg: MeasuredHConfig,
) -> std::io::Result<RawLoadResult> {
    let file = File::open(path)?;
    let reader = BufReader::new(file);

    let mut rows: Vec<RawRow> = Vec::new();
    let mut skipped = 0usize;

    for (idx, line_res) in reader.lines().enumerate() {
        let line = line_res?;
        if idx == 0 {
            continue; // 헤더
        }
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        match parse_raw_line(t) {
            Some(r) => rows.push(r),
            None => skipped += 1,
        }
    }

    // MeasuredH 계산용 입력(pressure, tilt)
    let raw_stylus: Vec<RawStylusPoint> = rows
        .iter()
        .map(|r| RawStylusPoint {
            pressure: r.pressure,
            tilt: r.tilt,
        })
        .collect();

    let z = compute_measured_h(&raw_stylus, cfg);
    let seg = classify_segments(&raw_stylus, cfg);

    // 궤적 조립 : 계산된 z, segment 결합
    let mut points = Vec::with_capacity(rows.len());
    let mut max_hover_z = 0.0f32;
    for (i, r) in rows.iter().enumerate() {
        let zi = z[i];
        if zi > max_hover_z {
            max_hover_z = zi;
        }
        // measured_h : 호버(z>0)면 Some, 접촉이면 None
        let mh = if zi > 0.0 { Some(zi) } else { None };
        points.push(TrajectoryPoint {
            x: r.x,
            y: r.y,
            z: zi,
            timestamp_ms: r.timestamp_ms,
            segment: seg[i],
            measured_h: mh,
            pressure: r.pressure,
        });
    }

    Ok(RawLoadResult {
        points,
        skipped_lines: skipped,
        max_hover_z,
    })
}

/// FUNCTION NO : PHASE-RS-6000-B-02
/// 원시 CSV 한 줄 파싱. 필드 7개(strokeId,x,y,pressure,timestamp,azimuth,tilt).
fn parse_raw_line(line: &str) -> Option<RawRow> {
    let f: Vec<&str> = line.split(',').collect();
    if f.len() != 7 {
        return None;
    }
    Some(RawRow {
        stroke_id: f[0].trim().parse().ok()?,
        x: f[1].trim().parse().ok()?,
        y: f[2].trim().parse().ok()?,
        pressure: f[3].trim().parse().ok()?,
        timestamp_ms: f[4].trim().parse().ok()?,
        azimuth: f[5].trim().parse().ok()?,
        tilt: f[6].trim().parse().ok()?,
    })
}

/// FUNCTION NO : PHASE-RS-6000-B-03
/// (테스트/도구용) 원시값 CSV 쓰기. 실제 저장은 Kotlin이 하지만,
/// Rust 왕복 테스트를 위해 동일 형식으로 기록할 수 있게 둔다.
pub fn write_raw_csv<P: AsRef<Path>>(
    path: P,
    rows: &[(i32, f32, f32, f32, i64, f32, f32)], // strokeId,x,y,pressure,ts,azimuth,tilt
) -> std::io::Result<()> {
    let file = File::create(path)?;
    let mut w = BufWriter::new(file);
    writeln!(w, "{}", RAW_CSV_HEADER)?;
    for (sid, x, y, pr, ts, az, tl) in rows {
        writeln!(w, "{},{},{},{},{},{},{}", sid, x, y, pr, ts, az, tl)?;
    }
    w.flush()?;
    Ok(())
}

// ==========================================================
// (B) 방식 + 획 분리 : strokeId 로 획을 나눈다 (역주행 계산용)
//
// FUNCTION NO : PHASE-RS-6000-B-STROKE
// DESCRIPTION
//   원시 CSV 를 읽되 strokeId 로 획(stroke)을 분리해 반환한다.
//   역주행 차단(rotation.rs)은 획별 계산이 필요하므로, 여기서
//   stroke_id 를 실제로 사용한다(이전 dead_code 해결).
// ==========================================================

/// FUNCTION NO : PHASE-RS-6000-B-STROKE-RESULT
pub struct RawStrokeLoadResult {
    /// 획별 궤적(각 Vec 이 한 stroke). MeasuredH 계산 포함.
    pub strokes: Vec<Vec<TrajectoryPoint>>,
    /// 전체 평탄화 궤적(기존 파이프라인 호환).
    pub flat: Vec<TrajectoryPoint>,
    pub skipped_lines: usize,
    pub max_hover_z: f32,
}

/// FUNCTION NO : PHASE-RS-6000-B-STROKE-01
/// 원시 CSV -> strokeId 로 획 분리 + MeasuredH 계산.
///  같은 strokeId 점들을 한 획으로 묶는다(입력 순서 유지).
pub fn read_raw_csv_by_stroke<P: AsRef<Path>>(
    path: P,
    cfg: MeasuredHConfig,
) -> std::io::Result<RawStrokeLoadResult> {
    let file = File::open(path)?;
    let reader = BufReader::new(file);

    let mut rows: Vec<RawRow> = Vec::new();
    let mut skipped = 0usize;
    for (idx, line_res) in reader.lines().enumerate() {
        let line = line_res?;
        if idx == 0 {
            continue;
        }
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        match parse_raw_line(t) {
            Some(r) => rows.push(r),
            None => skipped += 1,
        }
    }

    // MeasuredH 계산(전체 기준 — 접근/이탈 구간 판정 일관성)
    let raw_stylus: Vec<RawStylusPoint> = rows
        .iter()
        .map(|r| RawStylusPoint {
            pressure: r.pressure,
            tilt: r.tilt,
        })
        .collect();
    let z = compute_measured_h(&raw_stylus, cfg);
    let seg = classify_segments(&raw_stylus, cfg);

    // 전체 궤적 조립
    let mut flat = Vec::with_capacity(rows.len());
    let mut max_hover_z = 0.0f32;
    for (i, r) in rows.iter().enumerate() {
        let zi = z[i];
        if zi > max_hover_z {
            max_hover_z = zi;
        }
        flat.push(TrajectoryPoint {
            x: r.x,
            y: r.y,
            z: zi,
            timestamp_ms: r.timestamp_ms,
            segment: seg[i],
            measured_h: if zi > 0.0 { Some(zi) } else { None },
            pressure: r.pressure,
        });
    }

    // strokeId 로 획 분리 (연속된 같은 id 를 한 획으로; id 바뀌면 새 획)
    let mut strokes: Vec<Vec<TrajectoryPoint>> = Vec::new();
    let mut cur_id: Option<i32> = None;
    for (i, r) in rows.iter().enumerate() {
        if Some(r.stroke_id) != cur_id {
            strokes.push(Vec::new());
            cur_id = Some(r.stroke_id);
        }
        strokes.last_mut().unwrap().push(flat[i]);
    }

    Ok(RawStrokeLoadResult {
        strokes,
        flat,
        skipped_lines: skipped,
        max_hover_z,
    })
}
