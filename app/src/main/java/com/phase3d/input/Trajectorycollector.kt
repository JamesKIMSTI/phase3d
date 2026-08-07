package com.phase3d.input

import android.view.MotionEvent
import com.phase3d.engine.Phase3dSegment
import com.phase3d.engine.TrajectoryPoint

/*
==========================================================
[대상 경로]
app/src/main/java/com/phase3d/input/TrajectoryCollector.kt

FUNCTION NO
PHASE-IN-0001

FUNCTION NAME
Trajectory Collector (MotionEvent -> TrajectoryPoint, state split)

ENGINEERING STAGE
☐ DRAFT
☑ IMPLEMENTED
☐ TESTED
☐ VALIDATED
☐ WHITEPAPER
☐ PATENT

DESCRIPTION
S-Pen 이벤트 스트림을 수집해 3구간(Approach/Sign/Depart)으로 분할하고
TrajectoryPoint 리스트로 변환한다.

상태 분할 규칙 :
  ACTION_HOVER_ENTER ~ 첫 ACTION_DOWN  → Approach (z = MeasuredH)
  ACTION_DOWN ~ ACTION_UP               → Sign     (z = 0, 접촉 평면)
  마지막 ACTION_UP ~ ACTION_HOVER_EXIT  → Depart   (z = MeasuredH)

z(높이) 출처 :
  호버 : MotionEvent.AXIS_DISTANCE (S-Pen과 화면 거리 = MeasuredH). 큰 값일수록 멀다.
  접촉 : z = 0 (내내 평평). 압력은 z가 아니라 pressure 필드(넓이 채널)에 별도 보관.

정직한 한계 :
  - AXIS_DISTANCE는 장치가 지원해야 유효(SM-S908N S-Pen 지원). 미지원 시 0.
  - 단위는 물리 mm 미보장(상대값). 계획서 z축 모델과 일치(절대 mm 미가정).
  - 접촉 z=0은 ApacheLCD2 펌웨어 TESP=0 모델과 일치.
==========================================================
*/
class TrajectoryCollector {

    private val points = ArrayList<TrajectoryPoint>()
    private var hasContacted = false      // Sign(접촉)이 시작되었는가
    private var sessionActive = false

    /* 수집된 점(읽기 전용 복사) */
    fun snapshot(): List<TrajectoryPoint> = ArrayList(points)

    fun pointCount(): Int = points.size

    /*
    ========================================================
    FUNCTION NO : PHASE-IN-0001-A
    기능 설명 : 새 세션 시작(버퍼 초기화).
    ========================================================
    */
    fun startSession() {
        points.clear()
        hasContacted = false
        sessionActive = true
    }

    /*
    ========================================================
    FUNCTION NO : PHASE-IN-0001-B
    INPUT   : MotionEvent (hover 또는 touch)
    OUTPUT  : 세션이 끝났으면 true(Depart 종료), 아니면 false
    PURPOSE : 이벤트를 받아 구간을 판정하고 점을 누적한다.
    LIMIT   : 화면 좌표(px)를 그대로 x,y로 쓴다. 정규화는 엔진 전처리(리샘플)가 처리.
    ========================================================
    */
    fun onMotionEvent(event: MotionEvent): Boolean {
        if (!sessionActive) startSession()

        val action = event.actionMasked
        val nowMs = event.eventTime

        when (action) {
            /* 호버 진입/이동 : 접촉 전이면 Approach, 접촉 후면 Depart */
            MotionEvent.ACTION_HOVER_ENTER,
            MotionEvent.ACTION_HOVER_MOVE -> {
                val segment = if (hasContacted) Phase3dSegment.Depart else Phase3dSegment.Approach
                addPoint(event, segment, contact = false, nowMs = nowMs)
            }

            /* 접촉 시작/이동 : Sign (z=0) */
            MotionEvent.ACTION_DOWN,
            MotionEvent.ACTION_MOVE -> {
                hasContacted = true
                addPoint(event, Phase3dSegment.Sign, contact = true, nowMs = nowMs)
            }

            /* 접촉 종료 : 마지막 접촉점 기록(Sign), 이후 호버는 Depart로 처리 */
            MotionEvent.ACTION_UP -> {
                addPoint(event, Phase3dSegment.Sign, contact = true, nowMs = nowMs)
            }

            /* 호버 이탈 : Depart 종료 = 세션 완료 */
            MotionEvent.ACTION_HOVER_EXIT -> {
                val segment = if (hasContacted) Phase3dSegment.Depart else Phase3dSegment.Approach
                addPoint(event, segment, contact = false, nowMs = nowMs)
                sessionActive = false
                return true
            }
        }
        return false
    }

    /*
    ========================================================
    FUNCTION NO : PHASE-IN-0001-C
    기능 설명 :
    한 이벤트를 TrajectoryPoint로 변환해 누적한다.
    z(높이) : 접촉이면 0, 호버면 AXIS_DISTANCE(MeasuredH).
    pressure : 접촉이면 MotionEvent.getPressure()(넓이 채널), 호버면 0.
    ========================================================
    */
    private fun addPoint(
        event: MotionEvent,
        segment: Phase3dSegment,
        contact: Boolean,
        nowMs: Long
    ) {
        val x = event.x
        val y = event.y

        val z: Float
        val pressure: Float
        if (contact) {
            z = 0f                                  // 접촉 = 평면(내내 평평)
            pressure = event.pressure               // 넓이 채널(z 아님)
        } else {
            z = readHoverHeight(event)              // 호버 = MeasuredH
            pressure = 0f
        }

        points.add(
            TrajectoryPoint(
                x = x,
                y = y,
                z = z,
                timestampMs = nowMs,
                segment = segment,
                pressure = pressure
            )
        )
    }

    /*
    ========================================================
    FUNCTION NO : PHASE-IN-0001-D
    기능 설명 :
    호버 높이(MeasuredH) 읽기. AXIS_DISTANCE를 사용한다.
    미지원 장치는 0을 반환(가짜값 금지).
    LIMIT : AXIS_DISTANCE는 '멀수록 큰 값'. 물리 mm 미보장(상대값).
    ========================================================
    */
    private fun readHoverHeight(event: MotionEvent): Float {
        return try {
            event.getAxisValue(MotionEvent.AXIS_DISTANCE)
        } catch (e: IllegalArgumentException) {
            0f /* 축 미지원 */
        }
    }
}