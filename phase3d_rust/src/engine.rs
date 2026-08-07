// ==========================================================
// [대상 경로] src/engine.rs
// FUNCTION NO : PHASE-RS-3000 / 통합 파이프라인 (Rust)
// 리샘플 → SG 위상 → SG 곡률·비틀림. 계산 코어(파라미터·장치변환 미포함).
// ==========================================================
use crate::curvature;
use crate::phase;
use crate::resampler;
use crate::savitzky_golay::{SavitzkyGolay, SavitzkyGolayConfig};
use crate::types::{GeometrySample, PhaseSample, TrajectoryPoint};

/// FUNCTION NO : PHASE-RS-3000-CFG
#[derive(Debug, Clone, Copy)]
pub struct Phase3dConfig {
    pub resample_count: usize,
    pub sg: SavitzkyGolayConfig,
}

impl Default for Phase3dConfig {
    fn default() -> Self {
        Self {
            resample_count: 128,
            sg: SavitzkyGolayConfig::default(),
        }
    }
}

/// FUNCTION NO : PHASE-RS-3000-RESULT
pub struct Phase3dResult {
    pub resampled: Vec<TrajectoryPoint>,
    pub phases: Vec<PhaseSample>,
    pub geometry: Vec<GeometrySample>,
}

impl Phase3dResult {
    /// 유효 표본 수(품질 지표). Kotlin val validCount 대응.
    pub fn valid_count(&self) -> usize {
        self.phases.iter().filter(|p| p.valid).count()
    }
}

/// FUNCTION NO : PHASE-RS-3000 / 통합 엔진
pub struct Phase3dEngine {
    cfg: Phase3dConfig,
    sg: SavitzkyGolay,
}

impl Default for Phase3dEngine {
    fn default() -> Self {
        Self::new(Phase3dConfig::default())
    }
}

impl Phase3dEngine {
    pub fn new(cfg: Phase3dConfig) -> Self {
        let sg = SavitzkyGolay::new(cfg.sg);
        Self { cfg, sg }
    }

    /// FUNCTION NO : PHASE-RS-3000-SG
    /// 내부 Savitzky-Golay 접근자(velocity 등 외부 계산 재사용).
    pub fn savitzky_golay(&self) -> &SavitzkyGolay {
        &self.sg
    }

    /// FUNCTION NO : PHASE-RS-3000-01
    /// 전체 파이프라인 1회. 점 부족(<5)이면 빈 특징.
    pub fn process(&self, raw: &[TrajectoryPoint]) -> Phase3dResult {
        if raw.len() < 5 {
            return Phase3dResult {
                resampled: raw.to_vec(),
                phases: Vec::new(),
                geometry: Vec::new(),
            };
        }
        let resampled = resampler::resample(raw, self.cfg.resample_count);
        let phases = phase::compute_phases(&resampled, &self.sg);
        let geometry = curvature::compute(&resampled, &self.sg);
        Phase3dResult {
            resampled,
            phases,
            geometry,
        }
    }

    /// FUNCTION NO : PHASE-RS-3000-02
    /// 두 서명 위상차 프로파일(비교 기초).
    pub fn compare_phase(
        &self,
        query_raw: &[TrajectoryPoint],
        ref_raw: &[TrajectoryPoint],
    ) -> Vec<f32> {
        let q = self.process(query_raw);
        let r = self.process(ref_raw);
        phase::phase_difference_profile(&q.phases, &r.phases)
    }
}
