// ==========================================================
// FUNCTION NO : PHASE-CPP-9000 / 검증 하니스
// Kotlin MainActivity와 동일한 3궤적. 같은 값이 나오는지 대조.
// ==========================================================
#include "Phase3dEngine.h"
#include <cstdio>
#include <cmath>
using namespace phase3d;

static float deg(float r){ return (float)(r*180.0/M_PI); }

static void report(const char* title, const Phase3dEngine& eng, const std::vector<TrajectoryPoint>& raw, const char* expect){
    auto res=eng.process(raw);
    printf("[%s]\n  기대: %s\n", title, expect);
    if(res.phases.empty()||res.geometry.empty()){ printf("  (표본 부족)\n\n"); return; }
    int mid=(int)res.phases.size()/2;
    auto&p=res.phases[mid]; auto&g=res.geometry[mid];
    printf("  phi_xy=%.1f  phi_h=%.1f\n", deg(p.phiXy), deg(p.phiH));
    printf("  tau =%.6f\n", g.torsion);
    printf("  k_xy=%.5f  k_3d=%.5f\n", g.curvatureXy, g.curvature3d);
    printf("  valid=%d/%d\n\n", res.validCount(), (int)res.phases.size());
}

int main(){
    Phase3dEngine eng;
    printf("=== C++ phase3d 검증 (Kotlin과 대조) ===\n\n");

    // 원 (Sign, z=0)
    std::vector<TrajectoryPoint> circle;
    for(int i=0;i<65;++i){ double a=2*M_PI*i/64; TrajectoryPoint p; p.x=(float)(100*cos(a)); p.y=(float)(100*sin(a)); p.z=0; p.timestampMs=i*5; p.segment=Segment::Sign; circle.push_back(p); }
    report("Circle (R=100, Plane)", eng, circle, "phi_h~0, k~0.010, tau~0");

    // 접근 (z 감소)
    std::vector<TrajectoryPoint> appr;
    for(int i=0;i<60;++i){ TrajectoryPoint p; p.x=i*3.f; p.y=i*1.f; p.z=100.f-i*1.5f; p.timestampMs=i*5; p.segment=Segment::Approach; appr.push_back(p); }
    report("Approach (z decrease)", eng, appr, "phi_h<0 (fall)");

    // 나선 (3D)
    std::vector<TrajectoryPoint> helix;
    for(int i=0;i<120;++i){ double t=6*M_PI*i/119; TrajectoryPoint p; p.x=(float)(50*cos(t)); p.y=(float)(50*sin(t)); p.z=(float)(20*t); p.timestampMs=i*5; p.segment=Segment::Approach; helix.push_back(p); }
    report("Helix (3D)", eng, helix, "tau!=0 (twist)");

    return 0;
}
