==========================================================
phase3d — Rust 이식 (순수 라이브러리, 의존성 0, unsafe 없음)
위상+안정미분 계산 엔진 + 서명 등록/인증
==========================================================

[크레이트 구조]
phase3d_rust/
├── Cargo.toml
├── src/
│   ├── lib.rs           크레이트 루트(모듈 공개)
│   ├── types.rs         PHASE-RS-0001  타입. measured_h: Option<f32> (Kotlin Float? 1:1)
│   ├── savitzky_golay.rs PHASE-RS-1000 안정 미분(1·2·3차)
│   ├── resampler.rs     PHASE-RS-1100  호길이 등간격 리샘플
│   ├── phase.rs         PHASE-RS-2000  위상 φ_xy·φ_h·circular diff
│   ├── curvature.rs     PHASE-RS-2100  곡률 κ·비틀림 τ
│   ├── engine.rs        PHASE-RS-3000  통합 파이프라인
│   ├── enrollment.rs    PHASE-RS-4000  서명 등록(μ,σ 템플릿, 5회 적응)
│   └── verification.rs  PHASE-RS-5000  서명 인증(거리 점수, Θ 캘리브레이션)
└── tests/
    └── engine_tests.rs  검증(C++값 대조 + 등록→인증 시나리오)

[빌드·테스트] ← 이 검증은 사용자 환경에서 하셔야 합니다(제 환경엔 rustc 없음)
  cd phase3d_rust
  cargo build          # 컴파일
  cargo test           # 전체 테스트 실행

[테스트가 확인하는 것]
  1) circle_is_planar_zero_torsion : 원 κ≈0.00996, 평면 τ≈0 (C++/Kotlin 동일)
  2) helix_has_nonzero_torsion     : 나선 τ≠0 (C++ 검증값 ≈0.007062)
  3) enroll_and_verify_...          : 본인 5회 등록 → 본인 낮은 점수 / 위조 높은 점수
                                      (Python 검증: 본인 2.13 vs 위조 16.52, 7.76배 분리)
  4) low_quality_..._failure        : 짧은 입력 → FailureToAcquire

[Rust 이식의 이점 — C++ 타협 제거]
  - measured_h: Option<f32>  → Kotlin Float? 와 1:1. C++ bool 플래그 우회 제거.
  - Segment enum + match 강제 → Approach/Sign/Depart 누락이 컴파일 타임에 잡힘.
  - 인덱스 접근 안전(clamp/슬라이스), unsafe 0, 의존성 0.

[★ 정직한 범위 — 임계값은 하드코딩하지 않음]
  - verify()는 '거리 점수'를 돌려준다. Genuine/Impostor 판정은 Θ가 있어야 한다.
  - Θ는 실제 서명(genuine/impostor) 데이터로 정해야 하는 값이다.
  - calibrate_threshold()가 등록 서명으로부터 Θ '후보'(genuine 평균+k·σ)를 제안하나,
    이는 잠정값이다. impostor 데이터로 FMR/FNMR을 확정해야 운영 Θ가 된다.
  - 즉 "계산 기계는 완성, 통과 임계값은 데이터로 채우는 자리"로 비워두었다.

[사용 예 — 등록→인증]
  use phase3d::{Phase3dEngine, enroll, EnrollmentConfig, verify, calibrate_threshold};
  let eng = Phase3dEngine::default();
  let template = enroll(&eng, &five_signatures, EnrollmentConfig::default()).unwrap();
  let theta = calibrate_threshold(&eng, &template, &five_signatures, 3.0).unwrap();
  let result = verify(&eng, &template, &query, Some(theta));
  // result.score(점수), result.decision(Genuine/Impostor/FTA)

[정직한 한계]
  - 제(Claude) 환경에 rustc/cargo가 없어 컴파일 검증을 못 했습니다.
    알고리즘은 Python으로 재검증했고(값 일치 확인), Kotlin/C++와 1:1 대응시켰으나,
    Rust 문법 오류 가능성은 cargo build/test 로 확인하셔야 합니다.
  - 특징은 축소판([phi_xy, curvature_xy] 2차원)입니다. 전체 특징(φ_h, τ, 압력,
    전이 특징 등)과 완전 공분산·계단식 조기기각은 데이터·튜닝 단계에서 확장합니다.
==========================================================
