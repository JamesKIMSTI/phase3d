package com.phase3d.input

import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.util.AttributeSet
import android.view.MotionEvent
import android.view.View
import com.phase3d.engine.Phase3dSegment
import com.phase3d.engine.TrajectoryPoint

/*
==========================================================
[대상 경로]
app/src/main/java/com/phase3d/input/PenInputView.kt

FUNCTION NO
PHASE-IN-0003

FUNCTION NAME
Pen Input View (S-Pen hover + contact capture)

ENGINEERING STAGE
☐ DRAFT
☑ IMPLEMENTED
☐ TESTED
☐ VALIDATED
☐ WHITEPAPER
☐ PATENT

DESCRIPTION
S-Pen 호버·접촉을 수집해 궤적을 그리고, 세션 완료(Depart 종료) 시
수집된 TrajectoryPoint 리스트를 콜백으로 전달한다.

호버 이벤트를 받으려면 onHoverEvent / onGenericMotionEvent를 함께 처리해야 한다.
색상 구분 : Approach(파랑) / Sign(빨강, 접촉) / Depart(초록).
==========================================================
*/
class PenInputView @JvmOverloads constructor(
    context: Context,
    attrs: AttributeSet? = null,
    defStyle: Int = 0
) : View(context, attrs, defStyle) {

    /* 세션 완료 시 호출 : 수집된 궤적 전달 */
    var onSessionComplete: ((List<TrajectoryPoint>) -> Unit)? = null

    private val collector = TrajectoryCollector()

    private val approachPaint = strokePaint(Color.rgb(0x1E, 0x88, 0xE5))  // 파랑
    private val signPaint = strokePaint(Color.rgb(0xE5, 0x39, 0x35))      // 빨강
    private val departPaint = strokePaint(Color.rgb(0x43, 0xA0, 0x47))    // 초록
    private val dotRadius = 4f

    private fun strokePaint(color: Int): Paint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        this.color = color
        style = Paint.Style.FILL
    }

    /*
    ========================================================
    FUNCTION NO : PHASE-IN-0003-A
    기능 설명 : 접촉 이벤트 처리(ACTION_DOWN/MOVE/UP).
    ========================================================
    */
    override fun onTouchEvent(event: MotionEvent): Boolean {
        val completed = collector.onMotionEvent(event)
        invalidate()
        if (completed) emitSession()
        return true
    }

    /*
    ========================================================
    FUNCTION NO : PHASE-IN-0003-B
    기능 설명 : 호버 이벤트 처리(ACTION_HOVER_ENTER/MOVE/EXIT).
    S-Pen 호버는 onHoverEvent로 전달된다.
    ========================================================
    */
    override fun onHoverEvent(event: MotionEvent): Boolean {
        val completed = collector.onMotionEvent(event)
        invalidate()
        if (completed) emitSession()
        return true
    }

    /*
    ========================================================
    FUNCTION NO : PHASE-IN-0003-C
    기능 설명 : 세션 완료 시 궤적 전달 후 다음 세션 준비.
    ========================================================
    */
    private fun emitSession() {
        val pts = collector.snapshot()
        onSessionComplete?.invoke(pts)
        /* 다음 세션은 다음 이벤트에서 collector가 자동 startSession */
    }

    /*
    ========================================================
    FUNCTION NO : PHASE-IN-0003-D
    기능 설명 : 수동 초기화(화면 지우기).
    ========================================================
    */
    fun clearCanvas() {
        collector.startSession()
        invalidate()
    }

    /*
    ========================================================
    FUNCTION NO : PHASE-IN-0003-E
    기능 설명 : 궤적을 구간 색상으로 그린다.
    ========================================================
    */
    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas)
        val pts = collector.snapshot()
        for (p in pts) {
            val paint = when (p.segment) {
                Phase3dSegment.Approach -> approachPaint
                Phase3dSegment.Sign -> signPaint
                Phase3dSegment.Depart -> departPaint
            }
            canvas.drawCircle(p.x, p.y, dotRadius, paint)
        }
    }
}