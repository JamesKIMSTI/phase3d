#include "Phase3dEngine.h"
namespace phase3d {
// PHASE-CPP-3000-01
Phase3dResult Phase3dEngine::process(const std::vector<TrajectoryPoint>& raw) const {
    Phase3dResult r;
    if((int)raw.size()<5){ r.resampled=raw; return r; }
    r.resampled=ArcLengthResampler::resample(raw, cfg_.resampleCount);
    r.phases=Phase3dPhase::computePhases(r.resampled, sg_);
    r.geometry=Phase3dCurvature::compute(r.resampled, sg_);
    return r;
}
}
