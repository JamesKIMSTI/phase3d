package com.phase3d.io

import android.content.Context
import com.phase3d.signature.SignatureData
import java.io.File

/*
==========================================================
[대상 경로]
app/src/main/java/com/phase3d/io/RawSignatureCsvWriter.kt

FUNCTION NO
PHASE-IO-B-0001

FUNCTION NAME
Raw Signature CSV Writer (B 방식)

ENGINEERING STAGE
☑ IMPLEMENTED
☐ TESTED

DESCRIPTION
SignatureData(다중 stroke)를 '원시값 CSV'로 저장한다.
(B) 방식 : Kotlin은 실측 원시값만 저장. MeasuredH(z) 계산은 Rust에서.

원시 CSV 형식 (헤더 1줄 + 데이터, 한 줄 = 한 점) :
  strokeId,x,y,pressure,timestamp,azimuth,tilt
    · strokeId  : 다중 stroke 순서 보존
    · timestamp : 원시 밀리초(시간 위상). 소수 변환은 계산 후 보안 단계.
    · tilt      : Rust가 MeasuredH 계산에 사용

저장 위치 : getExternalFilesDir(null)/signatures/  (권한 불필요)
==========================================================
*/
object RawSignatureCsvWriter {

    private const val RAW_CSV_HEADER = "strokeId,x,y,pressure,timestamp,azimuth,tilt"
    private const val SIGNATURE_DIR = "signatures"

    /*
    ========================================================
    FUNCTION NO : PHASE-IO-B-0001-01
    INPUT   : context, signature(SignatureData), fileName
    OUTPUT  : 저장된 File
    PURPOSE : 다중 stroke 를 순서대로 원시 CSV 로 저장.
    ========================================================
    */
    fun write(context: Context, signature: SignatureData, fileName: String): File {
        val dir = File(context.getExternalFilesDir(null), SIGNATURE_DIR)
        if (!dir.exists()) dir.mkdirs()

        val file = File(dir, fileName)
        file.bufferedWriter().use { w ->
            w.write(RAW_CSV_HEADER)
            w.newLine()
            for (stroke in signature.strokes) {
                for (p in stroke.points) {
                    w.write(
                        "${stroke.strokeId}," +
                            "${p.x}," +
                            "${p.y}," +
                            "${p.normalizedPressure()}," +
                            "${p.timestamp}," +
                            "${p.azimuth}," +
                            "${p.tilt}"
                    )
                    w.newLine()
                }
            }
        }
        return file
    }

    /* FUNCTION NO : PHASE-IO-B-0001-02 / 등록 회차 파일명 */
    fun enrollFileName(step: Int): String = "enroll_%d.csv".format(step)

    /* FUNCTION NO : PHASE-IO-B-0001-03 / 인증 시도 파일명 */
    fun verifyFileName(): String = "verify.csv"

    /* FUNCTION NO : PHASE-IO-B-0001-04 / signatures 폴더 경로(안내용) */
    fun signatureDirPath(context: Context): String =
        File(context.getExternalFilesDir(null), SIGNATURE_DIR).absolutePath
}
