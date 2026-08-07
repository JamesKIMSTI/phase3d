#include "ArcLengthResampler.h"
#include <cmath>
namespace phase3d {
// PHASE-CPP-1100-02
float ArcLengthResampler::arcLength(const std::vector<TrajectoryPoint>& pts){
    float total=0.f;
    for(size_t i=1;i<pts.size();++i)
        total+=std::hypot(pts[i].x-pts[i-1].x, pts[i].y-pts[i-1].y);
    return total;
}
// PHASE-CPP-1100-01
std::vector<TrajectoryPoint> ArcLengthResampler::resample(const std::vector<TrajectoryPoint>& pts, int count){
    if((int)pts.size()<2 || count<2) return pts;
    float total=arcLength(pts);
    if(total<=0.f) return pts;
    float interval=total/(count-1);
    std::vector<TrajectoryPoint> out; out.reserve(count);
    out.push_back(pts.front());
    float acc=0.f; float cx=pts.front().x, cy=pts.front().y, cz=pts.front().z;
    size_t i=1;
    while(i<pts.size() && (int)out.size()<count){
        float nx=pts[i].x, ny=pts[i].y, nz=pts[i].z;
        float d=std::hypot(nx-cx, ny-cy);
        if(acc+d>=interval && d>0.f){
            float t=(interval-acc)/d;
            float ix=cx+t*(nx-cx), iy=cy+t*(ny-cy), iz=cz+t*(nz-cz);
            TrajectoryPoint p; p.x=ix;p.y=iy;p.z=iz;
            p.timestampMs=pts[i].timestampMs; p.segment=pts[i].segment; p.pressure=pts[i].pressure;
            out.push_back(p);
            cx=ix;cy=iy;cz=iz; acc=0.f;
        } else { acc+=d; cx=nx;cy=ny;cz=nz; ++i; }
    }
    while((int)out.size()<count) out.push_back(pts.back());
    return out;
}
}
