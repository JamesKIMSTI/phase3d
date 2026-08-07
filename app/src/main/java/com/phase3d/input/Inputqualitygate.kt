package com.phase3d.input

import com.phase3d.engine.TrajectoryPoint

/*
==========================================================
[대상 경로]
app/src/main/java/com/phase3d/input/InputQualityGate.kt

FUNCTION NO
PHASE-IN-0002

FUNCTION NAME
Input Quality Gate

ENGINEERING STAGE
☐ DRAFT
☑ IMPLEMENTED
☐ TESTED
☐ VALIDATED
☐ WHITEPAPER
☐ PATENT

DESCRIPTION
실입력 궤적이 엔진 계산에 적합한지 검사한다. 합성 궤적과 달리 실제 입력은
표본 부족·시간 역전·정지(중복점)를 포함할 수 있으므로, 계산 전에 걸러낸다.

검사 항목 :
  1) 표본 수      : 최소 minPoints 이상 (SG 창·리샘플 요구)
  2) 시간 단조성  : timestamp가 역전되지 않음
  3) 유효 이동    : 전체 경로 길이가 minPathLength 이상 (정지/탭 배제)
반환 : QualityResult(ok, reason)
==========================================================
*/

/*
========================================================
FUNCTION NO : PHASE-IN-0002-CFG
기능 설명 : 품질 기준. 후보 튜닝값(실기 조정 대상).
========================================================
*/
data class QualityConfig(
    val minPoints: Int = 16,          // SG 창(11) + 여유
    val minPathLength: Float = 40f,   // px. 단순 탭·정지 배제
    val maxTimeGapMs: Long = 500L     // 이 이상 시간 점프는 결측 의심
)

/*
========================================================
FUNCTION NO : PHASE-IN-0002-R
기능 설명 : 검사 결과.
========================================================
*/
data class QualityResult(
    val ok: Boolean,
    val reason: String
)

object InputQualityGate {

    /*
    ========================================================
    FUNCTION NO : PHASE-IN-0002-01
    INPUT   : points, config
    OUTPUT  : QualityResult
    PURPOSE : 엔진 투입 전 유효성 검사. 부적합이면 이유를 명시한다(가짜 통과 금지).
    ========================================================
    */
    fun check(
        points: List<TrajectoryPoint>,
        config: QualityConfig = QualityConfig()
    ): QualityResult {
        /* 1) 표본 수 */
        if (points.size < config.minPoints) {
            return QualityResult(false, "표본 부족: ${points.size} < ${config.minPoints}")
        }

        /* 2) 시간 단조성 + 결측 점프 */
        for (i in 1 until points.size) {
            val dt = points[i].timestampMs - points[i - 1].timestampMs
            if (dt < 0) {
                return QualityResult(false, "시간 역전: index $i")
            }
            if (dt > config.maxTimeGapMs) {
                return QualityResult(false, "시간 점프(결측 의심): ${dt}ms at index $i")
            }
        }

        /* 3) 유효 이동 거리 */
        var pathLength = 0f
        for (i in 1 until points.size) {
            val dx = points[i].x - points[i - 1].x
            val dy = points[i].y - points[i - 1].y
            pathLength += kotlin.math.hypot(dx, dy)
        }
        if (pathLength < config.minPathLength) {
            return QualityResult(false, "이동 부족: ${"%.1f".format(pathLength)} < ${config.minPathLength}")
        }

        return QualityResult(true, "정상 (${points.size} points, path ${"%.1f".format(pathLength)}px)")
    }
}