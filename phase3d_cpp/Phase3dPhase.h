#ifndef PHASE3D_PHASE_H
#define PHASE3D_PHASE_H
// FUNCTION NO : PHASE-CPP-2000 / 위상 (SG 미분 결합)
#include "Phase3dTypes.h"
#include "SavitzkyGolay.h"
#include <vector>
namespace phase3d {
class Phase3dPhase {
public:
    static std::vector<PhaseSample> computePhases(const std::vector<TrajectoryPoint>& pts, const SavitzkyGolay& sg);
    static float circularDifference(float phiQ, float phiR);
};
}
#endif
