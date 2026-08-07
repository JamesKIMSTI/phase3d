// ==========================================================
// [대상 경로] examples/verify_signature.rs
//
// FUNCTION NO : PHASE-EX-0001
// FUNCTION NAME : 실기 서명 CSV 진단 + 등록 + 인증 실행 프로그램
//
// 사용법:
//   cargo run --example verify_signature -- <CSV폴더경로>
//   예: cargo run --example verify_signature -- D:\phase3d\test_data
//
// 동작:
//   1) 진단 : enroll_1~5.csv, verify.csv 를 읽어 실제 데이터 특성 출력
//      (stroke 개수, 점 개수, 좌표/pressure/tilt 범위, MeasuredH 범위)
//   2) 등록 : enroll_1~5.csv 로 template 생성 + 획별 방향(CCW/CW) 패턴
//   3) 인증 : verify.csv 를 verify_full(역주행+tolerance+속도)로 판정
//
// 정직한 참고:
//   · 임계(P_CONTACT, H_SCALE, neutral_threshold)는 기본값 사용.
//     진단 출력을 보고 실제 데이터에 맞게 조정 가능.
//   · 캘리브레이션은 위조 표본이 없으므로 (B) 경로(본인 5개 기반).
// ==========================================================

use phase3d::measured_h::MeasuredHConfig;
use phase3d::rotation::{direction_pattern, RotationDir};
use phase3d::signature_io::read_raw_csv_by_stroke;
use phase3d::verification::{calibrate, verify_full};
use phase3d::{enroll, EnrollmentConfig, Phase3dEngine, TrajectoryPoint};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let dir = if args.len() >= 2 {
        args[1].clone()
    } else {
        eprintln!("사용법: cargo run --example verify_signature -- <CSV폴더경로>");
        std::process::exit(1);
    };

    println!("========================================================");
    println!(" Phase 3D Signature — 실기 서명 인증 실행");
    println!(" 데이터 폴더: {}", dir);
    println!("========================================================\n");

    let cfg = MeasuredHConfig::default();
    let engine = Phase3dEngine::default();
    // 실기 동그라미 데이터 |rotation| 분포(21~41) 기반. 100은 너무 높아
    // 모두 '직선' 처리됨 -> 10으로 낮춰 CCW/CW 감별 활성화(역주행 차단).
    let neutral_threshold = 10.0f32;

    // ---- 1) 등록 CSV 로드 + 진단 ----
    println!("[1] 등록 서명 로드 + 진단");
    println!("--------------------------------------------------------");

    let mut enroll_flats: Vec<Vec<TrajectoryPoint>> = Vec::new();
    let mut enroll_stroke_sets: Vec<Vec<Vec<TrajectoryPoint>>> = Vec::new();

    for i in 1..=5 {
        let path = format!("{}/enroll_{}.csv", dir, i);
        match read_raw_csv_by_stroke(&path, cfg) {
            Ok(res) => {
                diagnose(&format!("enroll_{}.csv", i), &res.flat, &res.strokes, res.max_hover_z, res.skipped_lines);
                enroll_flats.push(res.flat);
                enroll_stroke_sets.push(res.strokes);
            }
            Err(e) => {
                eprintln!("  [오류] {} 읽기 실패: {}", path, e);
                std::process::exit(1);
            }
        }
    }

    // ---- 2) 등록(template + 방향 패턴) ----
    println!("\n[2] 등록(enrollment)");
    println!("--------------------------------------------------------");

    let template = match enroll(&engine, &enroll_flats, EnrollmentConfig::default()) {
        Some(t) => t,
        None => {
            eprintln!("  [오류] 등록 실패 (점 부족/특징 추출 실패). 진단의 점 개수를 확인하세요.");
            std::process::exit(1);
        }
    };
    println!("  등록 완료: {}개 서명, feature_len={}", template.enrolled_count, template.feature_len);

    // 등록 방향 패턴 : 첫 등록 서명의 획별 CCW/CW
    let enrolled_dirs = direction_pattern(&enroll_stroke_sets[0], neutral_threshold);
    print!("  등록 획별 방향(threshold={:.0}): ", neutral_threshold);
    for (k, d) in enrolled_dirs.iter().enumerate() {
        print!("획{}={} ", k + 1, dir_name(d.dir));
    }
    println!();

    // threshold 진단 : 등록 서명들의 |rotation| 분포 -> 권장 threshold
    let mut all_rot: Vec<f32> = Vec::new();
    for strokes in &enroll_stroke_sets {
        for s in strokes {
            let rd = phase3d::rotation::stroke_direction(s, 0.0);
            all_rot.push(rd.rotation.abs());
        }
    }
    all_rot.sort_by(|a, b| a.partial_cmp(b).unwrap());
    if !all_rot.is_empty() {
        let min_rot = all_rot[0];
        let med_rot = all_rot[all_rot.len() / 2];
        let max_rot = all_rot[all_rot.len() - 1];
        println!("  [진단] 등록 획 |rotation| 분포: 최소={:.1} 중앙={:.1} 최대={:.1}",
            min_rot, med_rot, max_rot);
        // 권장 : 최소 회전량의 절반 정도(직선은 걸러내되 실제 회전은 잡게)
        let suggested = (min_rot * 0.5).max(1.0);
        println!("  [진단] 권장 neutral_threshold ≈ {:.1} (현재 {:.0})",
            suggested, neutral_threshold);
        if enrolled_dirs.iter().all(|d| d.dir == RotationDir::Neutral) {
            println!("  [!] 모든 획이 '직선'으로 판정됨 → threshold가 너무 높음. 위 권장값으로 낮추세요.");
        }
    }

    // ---- 3) 캘리브레이션 (B 경로: 본인 5개) ----
    let cal = calibrate(&engine, &template, &enroll_flats, &[], 2.0);
    match &cal {
        Some(c) => println!("  시그모이드 캘리브레이션: Θ={:.4}, k={:.4}", c.theta, c.k),
        None => println!("  [경고] 캘리브레이션 실패 — confidence 없이 점수만."),
    }

    // ---- 4) 인증 (verify.csv) ----
    println!("\n[3] 인증(verify.csv) — verify_full");
    println!("--------------------------------------------------------");

    let verify_path = format!("{}/verify.csv", dir);
    let vres = match read_raw_csv_by_stroke(&verify_path, cfg) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("  [오류] {} 읽기 실패: {}", verify_path, e);
            std::process::exit(1);
        }
    };
    diagnose("verify.csv", &vres.flat, &vres.strokes, vres.max_hover_z, vres.skipped_lines);

    // 역주행 판정 근거 : 등록 vs 인증 방향 패턴 나란히 표시
    let verify_dirs = direction_pattern(&vres.strokes, neutral_threshold);
    print!("  등록 방향(threshold={:.0}): ", neutral_threshold);
    for d in enrolled_dirs.iter() {
        print!("{} ", dir_name(d.dir));
    }
    println!();
    print!("  인증 방향(threshold={:.0}): ", neutral_threshold);
    for d in verify_dirs.iter() {
        print!("{} ", dir_name(d.dir));
    }
    println!();

    // 인증 레벨(중간=0.5)
    let accept_confidence = 0.5f32;

    let result = verify_full(
        &engine,
        &template,
        &vres.strokes,
        &vres.flat,
        &enrolled_dirs,
        cal,
        accept_confidence,
        neutral_threshold,
    );

    println!("\n[4] 인증 결과");
    println!("========================================================");
    if result.blocked_wrong_way {
        println!("  ⛔ 역주행 차단 (1층) — 획 방향이 등록과 반대");
        println!("     비교 획: {}, 일치: {}", result.wrong_way_compared, result.wrong_way_matched);
    } else {
        println!("  ✅ 역주행 통과 (방향 일치 {}/{})", result.wrong_way_matched, result.wrong_way_compared);
    }
    println!("  거리 점수(score): {:.4}", result.tolerance.score);
    match result.tolerance.confidence {
        Some(c) => println!("  확신도(confidence): {:.4} (통과기준 {:.2})", c, accept_confidence),
        None => println!("  확신도: 없음(캘리브레이션 실패)"),
    }
    println!("  속도 지표: speed평균={:.3}, v_approach평균={:.3}, approach_ratio평균={:.3}",
        result.velocity.mean_speed,
        result.velocity.mean_v_approach,
        result.velocity.mean_approach_ratio
    );
    let decision_str = match result.decision {
        phase3d::Decision::Genuine => "본인(GENUINE) ✅",
        phase3d::Decision::Impostor => "위조/거부(IMPOSTOR) ⛔",
        phase3d::Decision::FailureToAcquire => "획득 실패(점 부족)",
    };
    println!("  ------------------------------------------------------");
    println!("  최종 판정: {}", decision_str);
    println!("========================================================");
}

/// 데이터 진단 : 실제 특성 출력.
fn diagnose(
    name: &str,
    flat: &[TrajectoryPoint],
    strokes: &[Vec<TrajectoryPoint>],
    max_hover_z: f32,
    skipped: usize,
) {
    if flat.is_empty() {
        println!("  {} : (빈 파일)", name);
        return;
    }
    let (mut xmin, mut xmax) = (f32::MAX, f32::MIN);
    let (mut ymin, mut ymax) = (f32::MAX, f32::MIN);
    let (mut pmin, mut pmax) = (f32::MAX, f32::MIN);
    let (mut zmin, mut zmax) = (f32::MAX, f32::MIN);
    let mut contact = 0usize;
    let mut hover = 0usize;
    for p in flat {
        xmin = xmin.min(p.x); xmax = xmax.max(p.x);
        ymin = ymin.min(p.y); ymax = ymax.max(p.y);
        pmin = pmin.min(p.pressure); pmax = pmax.max(p.pressure);
        zmin = zmin.min(p.z); zmax = zmax.max(p.z);
        if p.z > 0.0 { hover += 1; } else { contact += 1; }
    }
    println!("  {} : 점 {}개, 획 {}개 (skip {})",
        name, flat.len(), strokes.len(), skipped);
    println!("      x[{:.1}~{:.1}] y[{:.1}~{:.1}] pressure[{:.3}~{:.3}]",
        xmin, xmax, ymin, ymax, pmin, pmax);
    println!("      z(MeasuredH)[{:.2}~{:.2}] 접촉 {} / 호버 {} (max_hover {:.2})",
        zmin, zmax, contact, hover, max_hover_z);
    // 획별 점 개수 + 실제 rotation 값(threshold 조정 근거)
    print!("      획별 점수: ");
    for (k, s) in strokes.iter().enumerate() {
        print!("s{}={} ", k + 1, s.len());
    }
    println!();
    print!("      획별 rotation(외적누적): ");
    for (k, s) in strokes.iter().enumerate() {
        let rd = phase3d::rotation::stroke_direction(s, 0.0); // threshold 0 -> 부호만
        print!("s{}={:.1}({}) ", k + 1, rd.rotation, dir_name(rd.dir));
    }
    println!();
}

fn dir_name(d: RotationDir) -> &'static str {
    match d {
        RotationDir::Ccw => "CCW",
        RotationDir::Cw => "CW",
        RotationDir::Neutral => "직선",
    }
}