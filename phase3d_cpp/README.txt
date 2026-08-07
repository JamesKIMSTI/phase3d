==========================================================
phase3d C++ 엔진 (순수 C++17, 의존성 0)
위상 + 안정미분 결합 계산식 — Kotlin 엔진과 동일 값 검증 완료
==========================================================

[폴더 구조]
phase3d_cpp/
├── Phase3dTypes.h            타입 + Approach/Sign/Depart, z축 모델
├── SavitzkyGolay.h/.cpp      안정 미분 (1·2·3차)
├── ArcLengthResampler.h/.cpp 호길이 등간격 리샘플
├── Phase3dPhase.h/.cpp       위상 φ_xy, φ_h, circular difference
├── Phase3dCurvature.h/.cpp   곡률 κ, 비틀림 τ
├── Phase3dEngine.h/.cpp      통합 진입점
├── main.cpp                  검증 하니스
├── CMakeLists.txt            빌드 스크립트
└── README.txt               (이 파일)

[빌드 방법 1 — g++ 한 줄]
  g++ -std=c++17 -O2 main.cpp SavitzkyGolay.cpp ArcLengthResampler.cpp \
      Phase3dPhase.cpp Phase3dCurvature.cpp Phase3dEngine.cpp -o phase3d_test
  ./phase3d_test

[빌드 방법 2 — CMake]
  cmake -B build && cmake --build build
  ./build/phase3d_test

[기대 출력 — Kotlin 안드로이드 실기와 동일]
  원  : phi_h=0.0, k_xy=0.00996, tau=0.000000
  접근: phi_h=-25.4, k=0.00000
  나선: tau=0.007062, k_xy=0.01927, k_3d=0.01661

[라이브러리로 사용]
  CMake가 libphase3d 를 생성. Visual Studio C++ 호스트나
  Android NDK에 링크해 동일 계산 코어를 재사용할 수 있다.

[용어·모델]
  Approach(시작호버) / Sign(접촉) / Depart(완료호버)
  z = 높이 단일 채널 (호버=MeasuredH, 접촉=0)
  압력은 z가 아닌 넓이 채널이며 본 엔진의 z에 넣지 않는다.
==========================================================
