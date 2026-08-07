#ifndef PHASE3D_ENGINE_H
#define PHASE3D_ENGINE_H
// FUNCTION NO : PHASE-CPP-3000 / 통합 파이프라인
#include "Phase3dTypes.h"
#include "SavitzkyGolay.h"
#include "ArcLengthResampler.h"
#include "Phase3dPhase.h"
#include "Phase3dCurvature.h"
#include <vector>
namespace phase3d {
struct Phase3dConfig { int resampleCount=128; SavitzkyGolayConfig sg; };
struct Phase3dResult {
    std::vector<TrajectoryPoint> resampled;
    std::vector<PhaseSample> phases;
    std::vector<GeometrySample> geometry;
    int validCount() const { int c=0; for(auto&p:phases) if(p.valid) ++c; return c; }
};
class Phase3dEngine {
public:
    explicit Phase3dEngine(const Phase3dConfig& cfg=Phase3dConfig()) : cfg_(cfg), sg_(cfg.sg) {}
    Phase3dResult process(const std::vector<TrajectoryPoint>& raw) const;
private:
    Phase3dConfig cfg_;
    SavitzkyGolay sg_;
};
}
#endif
