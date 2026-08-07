package com.phase3d.signature

import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.util.AttributeSet
import android.view.MotionEvent
import android.view.View

/*
==========================================================
[대상 경로]
app/src/main/java/com/phase3d/signature/SignaturePadView.kt

FUNCTION NO
SIG-0002

FUNCTION NAME
Signature Pad View (다중 stroke 수집)

ENGINEERING STAGE
☑ IMPLEMENTED
☐ TESTED (실기 SM-S908N 검증 필요)

DESCRIPTION
S-Pen 서명을 다중 stroke 로 수집하는 커스텀 View.
pen down~up 이 여러 번 반복돼도 각 stroke 를 순서대로 누적한다.
"입력 완료" 전까지 세션이 유지되므로, 펜을 떼도 서명이 사라지지 않는다.

[핵심 설계 — 참고: 사용자 Compose SignatureCanvas]
  1. 다중 stroke : ACTION_UP 시 완성된 stroke 를 completedStrokes 에 add(교체 X).
     -> "동그라미 2개 중 1개만" 버그 원천 차단.
  2. historical points : ACTION_MOVE 사이 놓친 점을 getHistorical*로 복원.
     -> 촘촘한 궤적(계산 정확도↑). 시간 위상도 getHistoricalEventTime 로 보존.
  3. 호버 무시 : hover 이벤트는 stroke 오염 방지 위해 화면 수집서 제외.
     (호버 z=MeasuredH 는 tilt 로부터 Rust 에서 계산. 화면 획엔 접촉만.)
  4. 명시적 세션 : clear()/getSignature() 를 화면 버튼이 제어. 펜 뗌으로 종료 안 함.

[좌표계]
  · View 픽셀 좌표 그대로 저장(x,y). 정규화는 하지 않음(Rust/후단에서 처리).
==========================================================
*/
class SignaturePadView @JvmOverloads constructor(
    context: Context,
    attrs: AttributeSet? = null,
    defStyleAttr: Int = 0
) : View(context, attrs, defStyleAttr) {

    /* 완성된 stroke 들(다중 stroke 누적). 입력 완료/지우기 전까지 유지 */
    private val completedStrokes = mutableListOf<PenStroke>()

    /* 현재 그리는 중인 stroke 의 점들 */
    private val activePoints = mutableListOf<StylusPoint>()

    /* 활성 포인터 id (S-Pen 추적) */
    private var activePointerId = MotionEvent.INVALID_POINTER_ID

    /* 그리기용 Path (완성 stroke 별 + 현재 stroke) */
    private val strokePaint = Paint().apply {
        color = Color.parseColor("#F5A623") // Sign 앰버
        style = Paint.Style.STROKE
        strokeWidth = 5f
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
        isAntiAlias = true
    }

    /* 세션 시작 시각(첫 stroke 시작 기준) */
    private var sessionStartTime = 0L

    /* 콜백 : 서명 변경 시(점 추가/stroke 완료) 알림. 화면이 상태 갱신에 사용 */
    var onSignatureChanged: ((SignatureData?) -> Unit)? = null

    /*
    ========================================================
    FUNCTION NO : SIG-0002-01
    기능 설명 : 터치 이벤트 처리. S-Pen 접촉만 수집(호버 제외).
     다중 stroke 를 위해 UP 에서 completedStrokes.add.
    ========================================================
    */
    override fun onTouchEvent(event: MotionEvent): Boolean {
        // 호버 이벤트 무시(stroke 오염 방지) — 방어적. onTouchEvent 는 보통 접촉만 옴.
        if (isHoverAction(event.actionMasked)) {
            return true
        }

        val pointerIndex = resolvePointerIndex(event)
        if (pointerIndex < 0 || pointerIndex >= event.pointerCount) {
            return false
        }

        // stylus(S-Pen)만 수집. 손가락 등은 무시.
        if (event.getToolType(pointerIndex) != MotionEvent.TOOL_TYPE_STYLUS) {
            return false
        }

        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                // 부모가 터치 가로채지 않게(스크롤뷰 안에서도 그리기 유지)
                parent?.requestDisallowInterceptTouchEvent(true)
                if (completedStrokes.isEmpty() && activePoints.isEmpty()) {
                    sessionStartTime = event.eventTime
                }
                activePointerId = event.getPointerId(pointerIndex)
                activePoints.clear()
                activePoints.add(buildPoint(event, pointerIndex))
                invalidate()
                return true
            }

            MotionEvent.ACTION_MOVE -> {
                parent?.requestDisallowInterceptTouchEvent(true)
                if (activePointerId == MotionEvent.INVALID_POINTER_ID) {
                    activePointerId = event.getPointerId(pointerIndex)
                }
                // historical points : 놓친 중간 점 복원(촘촘한 궤적 + 시간 보존)
                addHistoricalPoints(event, pointerIndex)
                // 현재 점
                activePoints.add(buildPoint(event, pointerIndex))
                invalidate()
                return true
            }

            MotionEvent.ACTION_UP -> {
                parent?.requestDisallowInterceptTouchEvent(false)
                if (activePoints.isNotEmpty()) {
                    // 마지막 점 보강
                    activePoints.add(buildPoint(event, pointerIndex))
                    // ★ 완성 stroke 를 리스트에 add (교체 아님) — 다중 stroke 보존
                    completedStrokes.add(
                        PenStroke(
                            strokeId = completedStrokes.size + 1,
                            points = activePoints.toList()
                        )
                    )
                    activePoints.clear()
                    notifyChanged()
                }
                activePointerId = MotionEvent.INVALID_POINTER_ID
                invalidate()
                return true
            }

            MotionEvent.ACTION_CANCEL -> {
                parent?.requestDisallowInterceptTouchEvent(false)
                activePoints.clear()
                activePointerId = MotionEvent.INVALID_POINTER_ID
                invalidate()
                return true
            }
        }
        return false
    }

    /*
    ========================================================
    FUNCTION NO : SIG-0002-02
    기능 설명 : historical points 복원. ACTION_MOVE 사이 놓친 점을
     getHistorical* 로 다 수집한다. 시간은 getHistoricalEventTime.
    ========================================================
    */
    private fun addHistoricalPoints(event: MotionEvent, pointerIndex: Int) {
        val historySize = event.historySize
        for (h in 0 until historySize) {
            activePoints.add(
                StylusPoint(
                    x = event.getHistoricalX(pointerIndex, h),
                    y = event.getHistoricalY(pointerIndex, h),
                    pressure = event.getHistoricalPressure(pointerIndex, h),
                    timestamp = event.getHistoricalEventTime(h),
                    azimuth = event.getHistoricalAxisValue(
                        MotionEvent.AXIS_ORIENTATION, pointerIndex, h
                    ),
                    tilt = event.getHistoricalAxisValue(
                        MotionEvent.AXIS_TILT, pointerIndex, h
                    )
                )
            )
        }
    }

    /*
    ========================================================
    FUNCTION NO : SIG-0002-03
    기능 설명 : 현재 이벤트에서 StylusPoint 생성.
    ========================================================
    */
    private fun buildPoint(event: MotionEvent, pointerIndex: Int): StylusPoint =
        StylusPoint(
            x = event.getX(pointerIndex),
            y = event.getY(pointerIndex),
            pressure = event.getPressure(pointerIndex),
            timestamp = event.eventTime,
            azimuth = event.getAxisValue(MotionEvent.AXIS_ORIENTATION, pointerIndex),
            tilt = event.getAxisValue(MotionEvent.AXIS_TILT, pointerIndex)
        )

    /*
    ========================================================
    FUNCTION NO : SIG-0002-04
    기능 설명 : 활성 포인터 index 해석. down 은 actionIndex,
     이후엔 활성 id 추적.
    ========================================================
    */
    private fun resolvePointerIndex(event: MotionEvent): Int {
        val actionIndex = event.actionIndex.coerceIn(0, maxOf(0, event.pointerCount - 1))
        return when {
            event.actionMasked == MotionEvent.ACTION_DOWN -> actionIndex
            activePointerId != MotionEvent.INVALID_POINTER_ID -> {
                val idx = event.findPointerIndex(activePointerId)
                if (idx >= 0) idx else actionIndex
            }
            else -> actionIndex
        }
    }

    /* FUNCTION NO : SIG-0002-05 / 호버 액션 판별 */
    private fun isHoverAction(action: Int): Boolean =
        action == MotionEvent.ACTION_HOVER_ENTER ||
            action == MotionEvent.ACTION_HOVER_MOVE ||
            action == MotionEvent.ACTION_HOVER_EXIT

    /*
    ========================================================
    FUNCTION NO : SIG-0002-06
    기능 설명 : 완성 stroke 들 + 현재 stroke 를 그린다.
     stroke 마다 별도 Path -> 획 간 가짜 연결선(ghost line) 없음.
    ========================================================
    */
    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas)
        completedStrokes.forEach { stroke ->
            drawStroke(canvas, stroke.points)
        }
        if (activePoints.isNotEmpty()) {
            drawStroke(canvas, activePoints)
        }
    }

    /*
    ========================================================
    FUNCTION NO : SIG-0002-07
    기능 설명 : 점들을 이어 하나의 stroke 를 그린다.
     화면 표시용으로 선분 연결(계산과 무관, 데이터 왜곡 없음).
    ========================================================
    */
    private fun drawStroke(canvas: Canvas, points: List<StylusPoint>) {
        if (points.size < 2) {
            // 점 1개면 작은 원
            if (points.size == 1) {
                canvas.drawCircle(points[0].x, points[0].y, 2.5f, strokePaint)
            }
            return
        }
        val path = Path()
        path.moveTo(points[0].x, points[0].y)
        for (i in 1 until points.size) {
            path.lineTo(points[i].x, points[i].y)
        }
        canvas.drawPath(path, strokePaint)
    }

    /*
    ========================================================
    FUNCTION NO : SIG-0002-08
    기능 설명 : 현재 서명 데이터 반환. 완성 stroke + (있으면) 현재 stroke.
     내용 없으면 null.
    ========================================================
    */
    fun getSignature(): SignatureData? {
        val all = completedStrokes.toMutableList()
        // 아직 UP 안 된 현재 stroke 도 포함(진행 중 저장 대비)
        if (activePoints.isNotEmpty()) {
            all.add(PenStroke(all.size + 1, activePoints.toList()))
        }
        val data = SignatureData(strokes = all, createdAt = sessionStartTime)
        return if (data.hasContent()) data else null
    }

    /*
    ========================================================
    FUNCTION NO : SIG-0002-09
    기능 설명 : 전체 초기화(지우기). 세션 리셋.
    ========================================================
    */
    fun clear() {
        completedStrokes.clear()
        activePoints.clear()
        activePointerId = MotionEvent.INVALID_POINTER_ID
        sessionStartTime = 0L
        invalidate()
        notifyChanged()
    }

    /* FUNCTION NO : SIG-0002-10 / 변경 콜백 통지 */
    private fun notifyChanged() {
        onSignatureChanged?.invoke(getSignature())
    }
}
