package com.phase3d.input

import android.content.Context
import com.phase3d.engine.Phase3dSegment
import com.phase3d.engine.TrajectoryPoint
import java.io.File

/*
==========================================================
[대상 경로]
app/src/main/java/com/phase3d/input/SignatureWriter.kt

FUNCTION NO
PHASE-IN-0004

FUNCTION NAME
Signature CSV Writer (Kotlin)

ENGINEERING STAGE
☐ DRAFT
☑ IMPLEMENTED
☐ TESTED
☐ VALIDATED

DESCRIPTION
SM-S908N에서 수집한 서명 궤적을 CSV로 저장한다.
Rust signature_io.rs(PHASE-RS-6000)와 동일 형식이라 그대로 읽힌다.

CSV 형식 (헤더 1줄 + 데이터, 한 줄 = 한 점) :
  x,y,z,timestamp,pressure,segment,measured_h
    · timestamp  : 원시 밀리초(계산용). 시간 위상 보존.
                   ※ 소수 변환은 위상·속도 계산 이후 보안 단계에서 별도 수행.
                     본 저장기는 원시 timestamp 만 기록(계산 무결성).
    · segment    : 0=Approach, 1=Sign, 2=Depart
    · measured_h : 호버 높이. 접촉/미지원이면 빈칸 -> Rust에서 None

저장 위치 : 앱 외부 파일 디렉터리(getExternalFilesDir)/signatures/
  · 권한 불필요(앱 전용 외부 저장소). SM-S908N에서 파일 탐색기로 접근 가능.
==========================================================
*/
object SignatureWriter {

    private const val CSV_HEADER = "x,y,z,timestamp,pressure,segment,measured_h"

    /*
    ========================================================
    FUNCTION NO : PHASE-IN-0004-01
    INPUT   : context, points(수집 궤적), fileName(예: "sig_001.csv")
    OUTPUT  : 저장된 File
    PURPOSE : 궤적을 CSV로 저장. 원시 timestamp 그대로.
    LIMIT   : points 비었으면 헤더만 있는 파일 생성(빈 서명 방지는 호출측 책임).
    ========================================================
    */
    fun write(
        context: Context,
        points: List<TrajectoryPoint>,
        fileName: String
    ): File {
        val dir = File(context.getExternalFilesDir(null), "signatures")
        if (!dir.exists()) dir.mkdirs()

        val file = File(dir, fileName)
        file.bufferedWriter().use { w ->
            w.write(CSV_HEADER)
            w.newLine()
            for (p in points) {
                val segCode = segmentToCode(p.segment)
                // measured_h : 호버면 값, 접촉이면 빈칸(Rust에서 None)
                val mh = if (isHover(p)) p.z.toString() else ""
                w.write("${p.x},${p.y},${p.z},${p.timestampMs},${p.pressure},$segCode,$mh")
                w.newLine()
            }
        }
        return file
    }

    /*
    ========================================================
    FUNCTION NO : PHASE-IN-0004-02
    기능 설명 : 다음 순번 파일명 생성(sig_001.csv, sig_002.csv...).
    이미 있는 최대 번호 +1. 실기에서 여러 서명 수집 시 덮어쓰기 방지.
    ========================================================
    */
    fun nextFileName(context: Context, prefix: String = "sig"): String {
        val dir = File(context.getExternalFilesDir(null), "signatures")
        if (!dir.exists()) return "${prefix}_001.csv"

        var maxNum = 0
        dir.listFiles()?.forEach { f ->
            val name = f.nameWithoutExtension
            if (name.startsWith("${prefix}_")) {
                name.removePrefix("${prefix}_").toIntOrNull()?.let {
                    if (it > maxNum) maxNum = it
                }
            }
        }
        return "%s_%03d.csv".format(prefix, maxNum + 1)
    }

    /* FUNCTION NO : PHASE-IN-0004-03 / segment -> 코드 (Rust와 일치) */
    private fun segmentToCode(s: Phase3dSegment): Int = when (s) {
        Phase3dSegment.Approach -> 0
        Phase3dSegment.Sign -> 1
        Phase3dSegment.Depart -> 2
    }

    /* FUNCTION NO : PHASE-IN-0004-04 / 호버 여부(측정 높이 유무 판정) */
    private fun isHover(p: TrajectoryPoint): Boolean =
        p.segment != Phase3dSegment.Sign
}
