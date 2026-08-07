// ==========================================================
// [대상 경로] src/lib.rs
// phase3d 계산 엔진 크레이트 루트. 모듈 공개.
// 순수 std, 의존성 0, unsafe 없음.
//
// 구성 :
//   types        PHASE-RS-0001  타입(Option<f32> measured_h)
//   savitzky_golay PHASE-RS-1000 안정 미분
//   resampler    PHASE-RS-1100  호길이 리샘플
//   phase        PHASE-RS-2000  위상 φ_xy, φ_h, circular diff
//   curvature    PHASE-RS-2100  곡률 κ, 비틀림 τ
//   engine       PHASE-RS-3000  통합 파이프라인
//   enrollment   PHASE-RS-4000  서명 등록(μ,σ 템플릿)
//   verification PHASE-RS-5000  서명 인증(거리 점수, Θ 캘리브레이션)
// ==========================================================

pub mod types;
pub mod savitzky_golay;
pub mod resampler;
pub mod phase;
pub mod curvature;
pub mod velocity;
pub mod rotation;
pub mod engine;
pub mod enrollment;
pub mod verification;
pub mod signature_io;
pub mod measured_h;

// 편의 재수출
pub use engine::{Phase3dEngine, Phase3dConfig, Phase3dResult};
pub use enrollment::{enroll, EnrollmentConfig, SignatureTemplate};
pub use types::{Segment, TrajectoryPoint, PhaseSample, GeometrySample};
pub use verification::{verify, calibrate, sigmoid_confidence, Decision, VerificationResult, SigmoidCalibration};
pub use signature_io::{read_csv, write_csv, LoadResult, read_raw_csv, write_raw_csv, RawLoadResult};
pub use signature_io::{read_raw_csv_by_stroke, RawStrokeLoadResult};
pub use measured_h::{compute_measured_h, classify_segments, MeasuredHConfig, RawStylusPoint};
pub use velocity::{compute_velocity_features, summarize, VelocityFeature, VelocitySummary};
pub use rotation::{stroke_direction, direction_pattern, check_wrong_way, RotationDir, StrokeDirection, WrongWayResult};
pub use verification::{verify_full, FullVerificationResult};
