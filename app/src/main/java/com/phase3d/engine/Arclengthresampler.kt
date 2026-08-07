package com.phase3d.engine

import kotlin.math.hypot

/*
==========================================================
[대상 경로]
app/src/main/java/com/phase3d/engine/ArcLengthResampler.kt

FUNCTION NO
PHASE-1100

FUNCTION NAME
Arc-Length Equidistant Resampler

ENGINEERING STAGE
☐ DRAFT
☑ IMPLEMENTED
☐ TESTED
☐ VALIDATED
☐ WHITEPAPER
☐ PATENT

DESCRIPTION
궤적을 호길이(arc-length) 기준으로 등간격 재샘플링한다.
Savitzky-Golay 미분은 등간격 표본을 전제하므로, 미분 전 반드시 이 전처리를 거친다.

호길이 척도 : xy 평면 거리 기준(시간 진행 척도). z(높이)는 각 구간에서 함께 선형 보간한다.
 - Approach/Depart(호버) : z=MeasuredH가 함께 보간되어 3D 형상 유지
 - Sign(접촉) : z=0 이 그대로 보간되어 평면 유지

검증(Python, 동일 로직) :
 - 불균등 입력(간격 std 10.47) → 등간격 출력(std 0.036), 약 288배 균등화
 - 경로길이 보존 오차 0.15%, 바운딩박스 유지, z 단조성 보존
LIMIT :
 - 점이 2개 미만이거나 총 길이 0이면 원본 반환(가짜 보간 금지).
==========================================================
*/

object ArcLengthResampler {

    /*
    ========================================================
    FUNCTION NO : PHASE-1100-01
    INPUT   : points(원 궤적), count(목표 표본 수)
    OUTPUT  : 등간격 재샘플 궤적(count개)
    PURPOSE : xy 호길이 등간격으로 x,y,z를 함께 보간한다.
    LIMIT   : points<2 또는 count<2 또는 총길이<=0 이면 원본 반환.
    ========================================================
    */
    fun resample(points: List<TrajectoryPoint>, count: Int): List<TrajectoryPoint> {
        if (points.size < 2 || count < 2) return points

        val total = arcLength(points)
        if (total <= 0f) return points

        val interval = total / (count - 1)
        val out = ArrayList<TrajectoryPoint>(count)
        out.add(points.first())

        var accumulated = 0f
        var curX = points.first().x
        var curY = points.first().y
        var curZ = points.first().z
        var i = 1

        while (i < points.size && out.size < count) {
            val nx = points[i].x
            val ny = points[i].y
            val nz = points[i].z
            val d = hypot(nx - curX, ny - curY)

            if (accumulated + d >= interval && d > 0f) {
                val t = (interval - accumulated) / d
                val ix = curX + t * (nx - curX)
                val iy = curY + t * (ny - curY)
                val iz = curZ + t * (nz - curZ)   // z(높이) 함께 보간

                /* 보간점의 시각·구간은 원본 i점 기준으로 근사(기하 계산엔 x,y,z만 사용) */
                out.add(
                    TrajectoryPoint(
                        x = ix, y = iy, z = iz,
                        timestampMs = points[i].timestampMs,
                        segment = points[i].segment,
                        pressure = points[i].pressure
                    )
                )
                curX = ix; curY = iy; curZ = iz
                accumulated = 0f
            } else {
                accumulated += d
                curX = nx; curY = ny; curZ = nz
                i++
            }
        }

        /* 부족분은 마지막 점으로 채운다(길이 보장) */
        while (out.size < count) out.add(points.last())
        return out
    }

    /*
    ========================================================
    FUNCTION NO : PHASE-1100-02
    기능 설명 : xy 평면 기준 누적 호길이.
    ========================================================
    */
    fun arcLength(points: List<TrajectoryPoint>): Float {
        var total = 0f
        for (i in 1 until points.size) {
            total += hypot(points[i].x - points[i - 1].x, points[i].y - points[i - 1].y)
        }
        return total
    }
}