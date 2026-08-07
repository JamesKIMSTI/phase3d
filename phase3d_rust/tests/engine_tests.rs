// ==========================================================
// [대상 경로] tests/engine_tests.rs
// phase3d Rust 검증 — cargo test (사용자 환경).
// 계산 코어 + 등록/인증(3특징) + 숙련위조 방어 + 시그모이드 확신도.
// ==========================================================
use phase3d::engine::Phase3dEngine;
use phase3d::enrollment::{enroll, EnrollmentConfig};
use phase3d::types::{Segment, TrajectoryPoint};
use phase3d::verification::{calibrate, verify, Decision};

use std::f32::consts::PI;

fn circle(radius: f32, count: usize) -> Vec<TrajectoryPoint> {
    (0..count).map(|i| {
        let a = 2.0 * PI * i as f32 / (count as f32 - 1.0);
        TrajectoryPoint::contact(radius * a.cos(), radius * a.sin(), i as i64 * 5, 0.5)
    }).collect()
}

fn helix(count: usize) -> Vec<TrajectoryPoint> {
    let (a, b) = (50.0f32, 20.0f32);
    (0..count).map(|i| {
        let t = 6.0 * PI * i as f32 / (count as f32 - 1.0);
        TrajectoryPoint::hover(a * t.cos(), a * t.sin(), i as i64 * 5, b * t, Segment::Approach)
    }).collect()
}

fn rng_next(state: &mut u64) -> f32 {
    *state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    ((*state >> 33) as f32 / (1u64 << 31) as f32) - 1.0
}

fn signature(seed: u64, wobble: f32, hover_style: f32) -> Vec<TrajectoryPoint> {
    let n = 100;
    let mut s = seed.wrapping_add(1);
    let mut v = Vec::with_capacity(n);
    for i in 0..n {
        let t = 2.0 * PI * i as f32 / (n as f32 - 1.0);
        let x = 100.0 * t.cos() + 20.0 * (3.0 * t).cos() + rng_next(&mut s) * wobble;
        let y = 60.0 * t.sin() + 15.0 * (2.0 * t).sin() + rng_next(&mut s) * wobble;
        let z = (15.0 * (t * 0.5).sin() * hover_style + rng_next(&mut s) * 0.3).max(0.0);
        let pr = (0.5 + 0.3 * (t * 2.0).sin() * hover_style + rng_next(&mut s) * 0.05).clamp(0.0, 1.0);
        if z > 0.5 {
            v.push(TrajectoryPoint::hover(x, y, i as i64 * 5, z, Segment::Approach));
        } else {
            v.push(TrajectoryPoint::contact(x, y, i as i64 * 5, pr));
        }
    }
    v
}

#[test]
fn circle_is_planar_zero_torsion() {
    let eng = Phase3dEngine::default();
    let r = eng.process(&circle(100.0, 65));
    let mid = r.geometry.len() / 2;
    let g = &r.geometry[mid];
    assert!((g.curvature_xy - 0.00996).abs() < 0.002, "κ_xy={}", g.curvature_xy);
    assert!(g.torsion.abs() < 1e-4, "평면 τ=0: {}", g.torsion);
}

#[test]
fn helix_has_nonzero_torsion() {
    let eng = Phase3dEngine::default();
    let r = eng.process(&helix(120));
    let mid = r.geometry.len() / 2;
    assert!(r.geometry[mid].torsion.abs() > 1e-3, "나선 τ≠0: {}", r.geometry[mid].torsion);
}

#[test]
fn enroll_and_verify_separates_genuine_from_impostor() {
    let eng = Phase3dEngine::default();
    let enroll_sigs: Vec<_> = (0..5).map(|i| signature(100 + i, 1.5, 1.0)).collect();
    let template = enroll(&eng, &enroll_sigs, EnrollmentConfig::default()).expect("등록");
    assert_eq!(template.enrolled_count, 5);

    let mut genuine = Vec::new();
    for i in 0..5 {
        // cal=None → 점수만
        genuine.push(verify(&eng, &template, &signature(200 + i, 1.5, 1.0), None, 0.5).score);
    }
    let g_mean: f32 = genuine.iter().sum::<f32>() / genuine.len() as f32;

    for i in 0..5 {
        let forge = signature(400 + i, 3.0, 2.0);
        let f_score = verify(&eng, &template, &forge, None, 0.5).score;
        assert!(f_score > g_mean, "위조({}) > 본인평균({})", f_score, g_mean);
    }
}

#[test]
fn defends_against_skilled_forgery_via_hover_and_pressure() {
    let eng = Phase3dEngine::default();
    let enroll_sigs: Vec<_> = (0..5).map(|i| signature(100 + i, 1.5, 1.0)).collect();
    let template = enroll(&eng, &enroll_sigs, EnrollmentConfig::default()).expect("등록");

    let mut g_max = 0.0f32;
    for i in 0..5 {
        let s = verify(&eng, &template, &signature(200 + i, 1.5, 1.0), None, 0.5).score;
        if s > g_max { g_max = s; }
    }
    for i in 0..5 {
        let skilled = signature(700 + i, 4.0, 1.6);
        let s_score = verify(&eng, &template, &skilled, None, 0.5).score;
        assert!(s_score > g_max, "숙련위조({}) > 본인최대({})", s_score, g_max);
    }
}

// ===== 시그모이드 확신도 =====

#[test]
fn sigmoid_confidence_separates_at_half() {
    let eng = Phase3dEngine::default();
    let enroll_sigs: Vec<_> = (0..5).map(|i| signature(100 + i, 1.5, 1.0)).collect();
    let template = enroll(&eng, &enroll_sigs, EnrollmentConfig::default()).expect("등록");

    // 위조 표본으로 (A) 캘리브레이션 — Θ,k 산출
    let genuine_cal: Vec<_> = (0..5).map(|i| signature(200 + i, 1.5, 1.0)).collect();
    let impostor_cal: Vec<_> = (0..5).map(|i| signature(400 + i, 3.0, 2.0)).collect();
    let cal = calibrate(&eng, &template, &genuine_cal, &impostor_cal, 3.0).expect("캘리브레이션");

    // 본인 → confidence 높음(>0.5), Genuine
    for i in 0..5 {
        let r = verify(&eng, &template, &signature(210 + i, 1.5, 1.0), Some(cal), 0.5);
        let c = r.confidence.expect("confidence 있어야");
        assert!(c > 0.5, "본인 confidence({})는 0.5 초과여야", c);
        assert_eq!(r.decision, Some(Decision::Genuine));
    }
    // 위조 → confidence 낮음(<0.5), Impostor
    for i in 0..5 {
        let r = verify(&eng, &template, &signature(410 + i, 3.0, 2.0), Some(cal), 0.5);
        let c = r.confidence.expect("confidence 있어야");
        assert!(c < 0.5, "위조 confidence({})는 0.5 미만이어야", c);
        assert_eq!(r.decision, Some(Decision::Impostor));
    }
}

#[test]
fn low_quality_input_is_failure_to_acquire() {
    let eng = Phase3dEngine::default();
    let enroll_sigs: Vec<_> = (0..5).map(|i| signature(100 + i, 1.5, 1.0)).collect();
    let template = enroll(&eng, &enroll_sigs, EnrollmentConfig::default()).unwrap();
    let tiny = vec![
        TrajectoryPoint::contact(0.0, 0.0, 0, 0.5),
        TrajectoryPoint::contact(1.0, 1.0, 5, 0.5),
        TrajectoryPoint::contact(2.0, 2.0, 10, 0.5),
    ];
    let r = verify(&eng, &template, &tiny, None, 0.5);
    assert_eq!(r.decision, Some(Decision::FailureToAcquire));
}

// ===== CSV I/O 왕복 (실기 서명 저장→로드) =====

#[test]
fn csv_roundtrip_preserves_data() {
    use phase3d::signature_io::{read_csv, write_csv};

    // 호버(measured_h=Some) + 접촉(measured_h=None) 섞인 궤적
    let original = vec![
        TrajectoryPoint::hover(10.0, 20.0, 100, 5.5, Segment::Approach),
        TrajectoryPoint::hover(11.0, 21.0, 105, 3.2, Segment::Approach),
        TrajectoryPoint::contact(12.0, 22.0, 110, 0.7),  // measured_h=None
        TrajectoryPoint::contact(13.0, 23.0, 115, 0.8),
        TrajectoryPoint::hover(14.0, 24.0, 120, 4.1, Segment::Depart),
    ];

    let tmp = std::env::temp_dir().join("phase3d_roundtrip_test.csv");
    write_csv(&tmp, &original).expect("저장 성공");
    let loaded = read_csv(&tmp).expect("로드 성공");

    assert_eq!(loaded.skipped_lines, 0, "손상 줄 없어야");
    assert_eq!(loaded.points.len(), original.len(), "점 개수 보존");

    for (o, l) in original.iter().zip(loaded.points.iter()) {
        assert!((o.x - l.x).abs() < 1e-4);
        assert!((o.y - l.y).abs() < 1e-4);
        assert!((o.z - l.z).abs() < 1e-4);
        assert_eq!(o.timestamp_ms, l.timestamp_ms, "시간 위상(원시 timestamp) 보존");
        assert!((o.pressure - l.pressure).abs() < 1e-4);
        assert_eq!(o.segment, l.segment, "구간 보존");
        // ★ Option<f32> 왕복 : None/Some 정확히 보존
        match (o.measured_h, l.measured_h) {
            (None, None) => {}
            (Some(a), Some(b)) => assert!((a - b).abs() < 1e-4, "measured_h 값 보존"),
            _ => panic!("measured_h None/Some 왕복 실패: {:?} vs {:?}", o.measured_h, l.measured_h),
        }
    }

    let _ = std::fs::remove_file(&tmp); // 정리
}

#[test]
fn csv_loaded_signature_works_in_engine() {
    use phase3d::signature_io::{read_csv, write_csv};

    // 실기 서명 흉내 → 저장 → 로드 → 엔진 처리까지 흐르는지
    let sig = signature(300, 1.5, 1.0);
    let tmp = std::env::temp_dir().join("phase3d_engine_io_test.csv");
    write_csv(&tmp, &sig).expect("저장");
    let loaded = read_csv(&tmp).expect("로드");
    assert_eq!(loaded.skipped_lines, 0);

    let eng = Phase3dEngine::default();
    let result = eng.process(&loaded.points);
    // 로드한 서명이 엔진에서 정상 처리되어 특징이 나와야
    assert!(!result.phases.is_empty(), "로드 서명이 엔진에서 처리되어야");
    assert!(result.valid_count() > 0, "유효 특징이 나와야");

    let _ = std::fs::remove_file(&tmp);
}

// ===== MeasuredH 계산 (Phase 3D 전용 z 역계산) =====

#[test]
fn measured_h_zero_on_contact_positive_on_hover() {
    use phase3d::measured_h::{compute_measured_h, MeasuredHConfig, RawStylusPoint};

    // 접근(호버)→접촉→이탈(호버) 구성
    let mut raw = Vec::new();
    // 접근 5점 : pressure=0, tilt 큼→작음
    for k in 0..5 {
        let tilt = 1.2 - 0.14 * k as f32;
        raw.push(RawStylusPoint { pressure: 0.0, tilt });
    }
    // 접촉 5점 : pressure>0, tilt 작음
    for _ in 0..5 {
        raw.push(RawStylusPoint { pressure: 0.5, tilt: 0.3 });
    }
    // 이탈 5점 : pressure=0, tilt 작음→큼
    for k in 0..5 {
        let tilt = 0.5 + 0.14 * k as f32;
        raw.push(RawStylusPoint { pressure: 0.0, tilt });
    }

    let z = compute_measured_h(&raw, MeasuredHConfig::default());

    // 접촉(5..10)은 z=0
    for i in 5..10 {
        assert!(z[i].abs() < 1e-6, "접촉 z=0이어야: idx {} = {}", i, z[i]);
    }
    // 호버(접근/이탈)는 z>0 존재
    let approach_max = z[0..5].iter().cloned().fold(0.0f32, f32::max);
    let depart_max = z[10..15].iter().cloned().fold(0.0f32, f32::max);
    assert!(approach_max > 0.0, "접근 호버 z>0이어야: {}", approach_max);
    assert!(depart_max > 0.0, "이탈 호버 z>0이어야: {}", depart_max);

    // 접근은 접촉 다가갈수록 하강(z[4] < z[0])
    assert!(z[4] < z[0], "접근은 하강이어야: z[0]={} z[4]={}", z[0], z[4]);
    // 이탈은 접촉에서 멀수록 상승(z[14] > z[10])
    assert!(z[14] > z[10], "이탈은 상승이어야: z[10]={} z[14]={}", z[10], z[14]);
}

#[test]
fn measured_h_produces_valid_phi_h_in_engine() {
    use phase3d::measured_h::{classify_segments, compute_measured_h, MeasuredHConfig, RawStylusPoint};

    // 원형 궤적 + 접근/접촉/이탈 pressure·tilt
    let n = 60;
    let cfg = MeasuredHConfig::default();
    let mut raw = Vec::with_capacity(n);
    for i in 0..n {
        let (pressure, tilt) = if i < 20 {
            (0.0, 1.2 - 0.03 * i as f32) // 접근 호버
        } else if i < 40 {
            (0.5, 0.3) // 접촉
        } else {
            (0.0, 0.3 + 0.03 * (i - 40) as f32) // 이탈 호버
        };
        raw.push(RawStylusPoint { pressure, tilt });
    }

    let z = compute_measured_h(&raw, cfg);
    let seg = classify_segments(&raw, cfg);

    // 궤적점 조립 (원형 xy + 계산된 z)
    let mut pts = Vec::with_capacity(n);
    for i in 0..n {
        let a = 2.0 * PI * i as f32 / (n as f32 - 1.0);
        let x = 100.0 * a.cos();
        let y = 60.0 * a.sin();
        let mh = if z[i] > 0.0 { Some(z[i]) } else { None };
        pts.push(TrajectoryPoint {
            x, y, z: z[i],
            timestamp_ms: i as i64 * 8,
            segment: seg[i],
            measured_h: mh,
            pressure: raw[i].pressure,
        });
    }

    let eng = Phase3dEngine::default();
    let result = eng.process(&pts);
    // φ_h 가 계산되고, 호버 구간에서 0이 아닌 값이 나와야
    let has_nonzero_phi_h = result.phases.iter().any(|p| p.valid && p.phi_h.abs() > 1e-3);
    assert!(has_nonzero_phi_h, "MeasuredH로부터 φ_h가 생성되어야");
}

// ===== (B) 방식 : 원시값 CSV → MeasuredH 계산 → 인증 =====

#[test]
fn raw_csv_computes_measured_h_and_verifies() {
    use phase3d::measured_h::MeasuredHConfig;
    use phase3d::signature_io::{read_raw_csv, write_raw_csv};

    // 실기 원시값 흉내: 접근(호버)→접촉→이탈(호버)
    // (strokeId, x, y, pressure, timestamp, azimuth, tilt)
    let mut rows: Vec<(i32, f32, f32, f32, i64, f32, f32)> = Vec::new();
    let n = 60;
    for i in 0..n {
        let a = 2.0 * PI * i as f32 / (n as f32 - 1.0);
        let x = 100.0 * a.cos();
        let y = 60.0 * a.sin();
        let (pressure, tilt) = if i < 20 {
            (0.0, 1.2 - 0.03 * i as f32) // 접근 호버
        } else if i < 40 {
            (0.5, 0.3) // 접촉
        } else {
            (0.0, 0.3 + 0.03 * (i - 40) as f32) // 이탈 호버
        };
        rows.push((1, x, y, pressure, i as i64 * 8, 0.0, tilt));
    }

    let tmp = std::env::temp_dir().join("phase3d_raw_b_test.csv");
    write_raw_csv(&tmp, &rows).expect("원시 CSV 저장");

    // (B): 읽으며 MeasuredH 계산
    let loaded = read_raw_csv(&tmp, MeasuredHConfig::default()).expect("원시 CSV 로드+z계산");
    assert_eq!(loaded.skipped_lines, 0);
    assert!(loaded.max_hover_z > 0.0, "호버 z가 계산되어야: {}", loaded.max_hover_z);

    // 계산된 궤적이 엔진에서 φ_h 생성하는지
    let eng = Phase3dEngine::default();
    let result = eng.process(&loaded.points);
    let has_phi_h = result.phases.iter().any(|p| p.valid && p.phi_h.abs() > 1e-3);
    assert!(has_phi_h, "원시 CSV→MeasuredH→φ_h 흐름이 동작해야");

    let _ = std::fs::remove_file(&tmp);
}

#[test]
fn raw_csv_enroll_and_verify_end_to_end() {
    use phase3d::measured_h::MeasuredHConfig;
    use phase3d::signature_io::{read_raw_csv, write_raw_csv};

    let cfg = MeasuredHConfig::default();

    // 원시 CSV 생성 헬퍼 (seed로 약간씩 변형)
    fn make_raw(seed: u64, wobble: f32) -> Vec<(i32, f32, f32, f32, i64, f32, f32)> {
        let mut s = seed.wrapping_add(1);
        let mut rand = || {
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1);
            ((s >> 33) as f32 / (1u64 << 31) as f32) - 1.0
        };
        let n = 80;
        let mut rows = Vec::new();
        for i in 0..n {
            let a = 2.0 * PI * i as f32 / (n as f32 - 1.0);
            let x = 100.0 * a.cos() + 20.0 * (3.0 * a).cos() + rand() * wobble;
            let y = 60.0 * a.sin() + 15.0 * (2.0 * a).sin() + rand() * wobble;
            let (pressure, tilt) = if i < 15 {
                (0.0, 1.2 - 0.04 * i as f32)
            } else if i < 65 {
                (0.5, 0.3)
            } else {
                (0.0, 0.3 + 0.04 * (i - 65) as f32)
            };
            rows.push((1, x, y, pressure, i as i64 * 8, 0.0, tilt));
        }
        rows
    }

    let eng = Phase3dEngine::default();
    let dir = std::env::temp_dir();

    // 본인 5회 등록 (원시 CSV → 로드 → 궤적)
    let mut enroll_sigs = Vec::new();
    for k in 0..5 {
        let p = dir.join(format!("phase3d_enroll_{}.csv", k));
        write_raw_csv(&p, &make_raw(100 + k, 1.5)).unwrap();
        let loaded = read_raw_csv(&p, cfg).unwrap();
        enroll_sigs.push(loaded.points);
        let _ = std::fs::remove_file(&p);
    }

    let template = enroll(&eng, &enroll_sigs, EnrollmentConfig::default()).expect("등록");
    assert_eq!(template.enrolled_count, 5);

    // 본인 인증 (낮은 점수)
    let gp = dir.join("phase3d_genuine.csv");
    write_raw_csv(&gp, &make_raw(200, 1.5)).unwrap();
    let genuine = read_raw_csv(&gp, cfg).unwrap();
    let g_score = verify(&eng, &template, &genuine.points, None, 0.5).score;
    let _ = std::fs::remove_file(&gp);

    // 위조 인증 (높은 점수) — 다른 형상
    let fp = dir.join("phase3d_forge.csv");
    write_raw_csv(&fp, &make_raw(900, 4.0)).unwrap();
    let forge = read_raw_csv(&fp, cfg).unwrap();
    let f_score = verify(&eng, &template, &forge.points, None, 0.5).score;
    let _ = std::fs::remove_file(&fp);

    assert!(g_score.is_finite() && f_score.is_finite(), "점수 유효");
    assert!(f_score > g_score, "위조({}) > 본인({})", f_score, g_score);
}

// ===== 3D 위상 속도 벡터 특징 (도플러 개념 재정의) =====

#[test]
fn velocity_features_detect_approach_contact_depart() {
    use phase3d::savitzky_golay::SavitzkyGolay;
    use phase3d::velocity::compute_velocity_features;

    // 접근(하강)→접촉(평면)→이탈(상승) 궤적
    let n = 60;
    let mut pts = Vec::with_capacity(n);
    for i in 0..n {
        let a = 2.0 * PI * i as f32 / (n as f32 - 1.0);
        let x = 100.0 * a.cos();
        let y = 60.0 * a.sin();
        // z : 접근 15->0, 접촉 0, 이탈 0->15
        let z = if i < 20 {
            15.0 - 15.0 * (i as f32 / 19.0)
        } else if i < 40 {
            0.0
        } else {
            15.0 * ((i - 40) as f32 / 19.0)
        };
        pts.push(TrajectoryPoint {
            x, y, z,
            timestamp_ms: i as i64 * 8,
            segment: Segment::Sign,
            measured_h: if z > 0.0 { Some(z) } else { None },
            pressure: 0.5,
        });
    }

    let sg = SavitzkyGolay::default();
    let feats = compute_velocity_features(&pts, &sg);
    assert_eq!(feats.len(), n);

    // 접근 구간 v_approach 음수(하강)
    let approach_mean: f32 =
        feats[2..18].iter().map(|f| f.v_approach).sum::<f32>() / 16.0;
    assert!(approach_mean < 0.0, "접근은 하강(v_approach<0)이어야: {}", approach_mean);

    // 이탈 구간 v_approach 양수(상승)
    let depart_mean: f32 =
        feats[42..58].iter().map(|f| f.v_approach).sum::<f32>() / 16.0;
    assert!(depart_mean > 0.0, "이탈은 상승(v_approach>0)이어야: {}", depart_mean);

    // approach_ratio 는 [0,1]
    for f in &feats {
        if f.valid {
            assert!(
                f.approach_ratio >= 0.0 && f.approach_ratio <= 1.0,
                "approach_ratio는 [0,1]: {}",
                f.approach_ratio
            );
        }
    }
}

#[test]
fn velocity_features_distinguish_speed_forgery() {
    use phase3d::savitzky_golay::SavitzkyGolay;
    use phase3d::velocity::{compute_velocity_features, summarize};

    // 같은 모양, 속도 2배 차이 -> speed/v_planar 로 구분되어야
    fn make(scale: f32) -> Vec<TrajectoryPoint> {
        let n = 60;
        let mut pts = Vec::with_capacity(n);
        for i in 0..n {
            let a = 2.0 * PI * i as f32 / (n as f32 - 1.0);
            // scale로 '빨리/천천히' = 같은 경로를 다른 점밀도로
            let x = 100.0 * (a * scale).cos();
            let y = 60.0 * (a * scale).sin();
            pts.push(TrajectoryPoint {
                x, y, z: 0.0,
                timestamp_ms: i as i64 * 8,
                segment: Segment::Sign,
                measured_h: None,
                pressure: 0.5,
            });
        }
        pts
    }

    let sg = SavitzkyGolay::default();
    let slow = summarize(&compute_velocity_features(&make(1.0), &sg));
    let fast = summarize(&compute_velocity_features(&make(2.0), &sg));

    // 속도 크기가 실제로 달라야(각도라면 같았을 것)
    assert!(
        (fast.mean_speed - slow.mean_speed).abs() > 1e-3,
        "속도 크기가 구분되어야: slow={} fast={}",
        slow.mean_speed,
        fast.mean_speed
    );
}

// ===== 역주행 차단 (CCW/CW 획별 감별) =====

// 원 궤적 생성 헬퍼 (ccw=true 반시계)
fn make_circle(cx: f32, cy: f32, ccw: bool, n: usize) -> Vec<TrajectoryPoint> {
    let mut pts = Vec::with_capacity(n);
    for i in 0..n {
        let a = 2.0 * PI * i as f32 / (n as f32 - 1.0);
        let ang = if ccw { a } else { -a };
        pts.push(TrajectoryPoint {
            x: cx + 50.0 * ang.cos(),
            y: cy + 50.0 * ang.sin(),
            z: 0.0,
            timestamp_ms: i as i64 * 8,
            segment: Segment::Sign,
            measured_h: None,
            pressure: 0.5,
        });
    }
    pts
}

#[test]
fn rotation_detects_ccw_vs_cw() {
    use phase3d::rotation::{stroke_direction, RotationDir};

    let ccw = make_circle(0.0, 0.0, true, 60);
    let cw = make_circle(0.0, 0.0, false, 60);

    let d_ccw = stroke_direction(&ccw, 100.0);
    let d_cw = stroke_direction(&cw, 100.0);

    assert_eq!(d_ccw.dir, RotationDir::Ccw, "반시계여야: rot={}", d_ccw.rotation);
    assert_eq!(d_cw.dir, RotationDir::Cw, "시계여야: rot={}", d_cw.rotation);
    // 부호 반대
    assert!(d_ccw.rotation * d_cw.rotation < 0.0, "회전 부호 반대여야");
}

#[test]
fn wrong_way_blocks_reversed_strokes() {
    use phase3d::rotation::{check_wrong_way, direction_pattern};

    // 본인: 획1 CCW, 획2 CW
    let genuine = vec![
        make_circle(-80.0, 0.0, true, 60),
        make_circle(80.0, 0.0, false, 60),
    ];
    // 위조: 방향 반대(역주행)
    let forge = vec![
        make_circle(-80.0, 0.0, false, 60),
        make_circle(80.0, 0.0, true, 60),
    ];

    let g_pat = direction_pattern(&genuine, 100.0);
    let f_pat = direction_pattern(&forge, 100.0);

    // 역주행 위조는 차단
    let forge_check = check_wrong_way(&g_pat, &f_pat);
    assert!(forge_check.is_wrong_way, "역주행 위조는 차단되어야");

    // 본인 재서명은 통과(오거부 방지)
    let genuine2 = vec![
        make_circle(-80.0, 0.0, true, 60),
        make_circle(80.0, 0.0, false, 60),
    ];
    let g2_pat = direction_pattern(&genuine2, 100.0);
    let genuine_check = check_wrong_way(&g_pat, &g2_pat);
    assert!(!genuine_check.is_wrong_way, "본인 재서명은 통과해야");
    assert_eq!(genuine_check.matched, 2, "두 획 방향 일치");
}

#[test]
fn wrong_way_ignores_neutral_straight_strokes() {
    use phase3d::rotation::{check_wrong_way, stroke_direction, RotationDir};

    // 직선 획 (회전 거의 없음 -> Neutral)
    let mut line = Vec::new();
    for i in 0..30 {
        line.push(TrajectoryPoint {
            x: i as f32 * 3.0,
            y: i as f32 * 2.0,
            z: 0.0,
            timestamp_ms: i as i64 * 8,
            segment: Segment::Sign,
            measured_h: None,
            pressure: 0.5,
        });
    }
    let d = stroke_direction(&line, 100.0);
    assert_eq!(d.dir, RotationDir::Neutral, "직선은 Neutral: rot={}", d.rotation);

    // Neutral 획은 방향 비교에서 제외 -> 역주행 아님
    let pat = vec![d];
    let result = check_wrong_way(&pat, &pat);
    assert!(!result.is_wrong_way);
    assert_eq!(result.compared, 0, "Neutral은 비교 제외");
}

// ===== 통합 인증 verify_full : 역주행 + tolerance + 속도 =====

#[test]
fn full_verify_blocks_wrong_way_before_tolerance() {
    use phase3d::rotation::direction_pattern;
    use phase3d::verification::verify_full;
    use phase3d::{enroll, EnrollmentConfig};

    let eng = Phase3dEngine::default();

    // 본인 등록 : 획1 CCW, 획2 CW (5회)
    fn genuine_strokes() -> Vec<Vec<TrajectoryPoint>> {
        vec![
            make_circle(-80.0, 0.0, true, 60),
            make_circle(80.0, 0.0, false, 60),
        ]
    }
    fn flatten(strokes: &[Vec<TrajectoryPoint>]) -> Vec<TrajectoryPoint> {
        strokes.iter().flatten().cloned().collect()
    }

    let enroll_sigs: Vec<Vec<TrajectoryPoint>> =
        (0..5).map(|_| flatten(&genuine_strokes())).collect();
    let template = enroll(&eng, &enroll_sigs, EnrollmentConfig::default()).expect("등록");

    // 등록 방향 패턴 저장
    let enrolled_dirs = direction_pattern(&genuine_strokes(), 100.0);

    // 역주행 위조 : 방향 반대
    let forge_strokes = vec![
        make_circle(-80.0, 0.0, false, 60), // CCW→CW 역주행
        make_circle(80.0, 0.0, true, 60),
    ];
    let forge_flat = flatten(&forge_strokes);

    let result = verify_full(
        &eng, &template, &forge_strokes, &forge_flat,
        &enrolled_dirs, None, 0.5, 100.0,
    );

    // 1층에서 역주행 차단
    assert!(result.blocked_wrong_way, "역주행 위조는 1층에서 차단되어야");
    assert_eq!(result.decision, Decision::Impostor);
}

#[test]
fn full_verify_passes_genuine_through_both_layers() {
    use phase3d::rotation::direction_pattern;
    use phase3d::verification::{verify_full, calibrate};
    use phase3d::{enroll, EnrollmentConfig};

    let eng = Phase3dEngine::default();

    fn make_sig(seed: u64, wobble: f32) -> Vec<Vec<TrajectoryPoint>> {
        // 약간의 변형이 있는 본인 서명(획1 CCW, 획2 CW)
        let mut s = seed.wrapping_add(1);
        let mut rand = || {
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1);
            ((s >> 33) as f32 / (1u64 << 31) as f32 - 1.0) * wobble
        };
        let mut mk = |cx: f32, ccw: bool| -> Vec<TrajectoryPoint> {
            let n = 60;
            let mut v = Vec::new();
            for i in 0..n {
                let a = 2.0 * PI * i as f32 / (n as f32 - 1.0);
                let ang = if ccw { a } else { -a };
                v.push(TrajectoryPoint {
                    x: cx + 50.0 * ang.cos() + rand(),
                    y: 50.0 * ang.sin() + rand(),
                    z: 0.0,
                    timestamp_ms: i as i64 * 8,
                    segment: Segment::Sign,
                    measured_h: None,
                    pressure: 0.5,
                });
            }
            v
        };
        vec![mk(-80.0, true), mk(80.0, false)]
    }
    fn flatten(strokes: &[Vec<TrajectoryPoint>]) -> Vec<TrajectoryPoint> {
        strokes.iter().flatten().cloned().collect()
    }

    let enroll_sigs: Vec<Vec<TrajectoryPoint>> =
        (0..5).map(|k| flatten(&make_sig(100 + k, 1.5))).collect();
    let template = enroll(&eng, &enroll_sigs, EnrollmentConfig::default()).expect("등록");
    let enrolled_dirs = direction_pattern(&make_sig(100, 1.5), 100.0);

    // 캘리브레이션(위조 표본 없음 - B 경로)
    // calibrate 는 서명(궤적) 리스트를 받아 내부에서 score 계산.
    let genuine_for_cal: Vec<Vec<TrajectoryPoint>> =
        (0..5).map(|k| flatten(&make_sig(100 + k, 1.5))).collect();
    let cal = calibrate(&eng, &template, &genuine_for_cal, &[], 2.0);

    // 본인 인증(같은 방향 CCW,CW)
    let query_strokes = make_sig(200, 1.5);
    let query_flat = flatten(&query_strokes);
    let result = verify_full(
        &eng, &template, &query_strokes, &query_flat,
        &enrolled_dirs, cal, 0.5, 100.0,
    );

    // 역주행 아님(방향 같음)
    assert!(!result.blocked_wrong_way, "본인은 역주행 아님");
    // 속도 보조 지표가 계산됨
    assert!(result.velocity.valid_count > 0, "속도 지표 계산되어야");
}
