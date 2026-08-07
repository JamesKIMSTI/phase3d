package com.phase3d.engine

/*
==========================================================
[대상 경로]
app/src/main/java/com/phase3d/engine/Phase3dTypes.kt

FUNCTION NO
PHASE-0001

FUNCTION NAME
Phase3d Common Types

ENGINEERING STAGE
☐ DRAFT
☑ IMPLEMENTED
☐ TESTED
☐ VALIDATED
☐ WHITEPAPER
☐ PATENT

DESCRIPTION
위상+안정미분 계산 엔진의 공통 타입.
Compose/Android UI에 의존하지 않는 순수 Kotlin(이식 대상).

용어(확정) — 3구간 :
  Approach : 시작 호버(StartHovering). 표면으로 접근하는 1차 행동.
  Sign     : 접촉 서명(PenDown→Writing→PenUp, 반복 가능). z=0 평면.
  Depart   : 완료 호버(EndHovering). 표면에서 이탈하는 2차 행동.

z축 물리 모델(확정) :
  z = 높이 단일 채널.
  Approach/Depart(호버) : z = MeasuredH (양수)
  Sign(접촉)            : z = 0 (내내 평평)
  압력은 z가 아니라 획 넓이(붓글씨) 독립 채널이며 본 엔진의 z에 넣지 않는다.
==========================================================
*/

/*
========================================================
FUNCTION NO : PHASE-0001-A
기능 설명 : ZSpace 3구간(개인 행동 위상).
========================================================
*/
enum class Phase3dSegment {
    Approach,   // 시작 호버 — 1차 행동
    Sign,       // 접촉 서명 — z=0
    Depart      // 완료 호버 — 2차 행동
}

/*
========================================================
FUNCTION NO : PHASE-0001-B
기능 설명 :
궤적 한 점. z는 높이 단일 채널(호버=MeasuredH, 접촉=0).
timestampMs는 시간축 특징(속도/리듬) 보존용.
pressure는 z가 아닌 별도 채널(넓이/붓글씨)이며 위상·곡률 계산의 z에 사용하지 않는다.
========================================================
*/
data class TrajectoryPoint(
    val x: Float,
    val y: Float,
    val z: Float,               // 높이 단일 채널
    val timestampMs: Long,
    val segment: Phase3dSegment = Phase3dSegment.Approach,
    val pressure: Float = 0f    // 참고용(넓이 채널). 위상/곡률 z에 미사용
)

/*
========================================================
FUNCTION NO : PHASE-0001-C
기능 설명 :
한 점에서의 위상 계산 결과.
 - phiXy : 평면 진행 방향 위상 atan2(y', x')
 - phiH  : 높이 진행 위상 atan2(z', sqrt(x'^2+y'^2)) — 접근/이탈 수직성
 (라디안. 유효하지 않으면 valid=false)
========================================================
*/
data class PhaseSample(
    val phiXy: Float,
    val phiH: Float,
    val valid: Boolean
)

/*
========================================================
FUNCTION NO : PHASE-0001-D
기능 설명 :
한 점에서의 기하 계산 결과.
 - curvatureXy : 평면 곡률 κ_xy (접촉/전체 공통)
 - curvature3d : 3D 곡률 |r'×r''|/|r'|^3 (호버 구간에서 의미)
 - torsion     : 비틀림 τ (호버 구간에서만 유효, 접촉 z=0이면 0)
========================================================
*/
data class GeometrySample(
    val curvatureXy: Float,
    val curvature3d: Float,
    val torsion: Float,
    val valid: Boolean
)