# FUNCTION NO : PHASE-CPP-BUILD / phase3d C++ 엔진 빌드
cmake_minimum_required(VERSION 3.14)
project(phase3d_engine LANGUAGES CXX)
set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

# 엔진 라이브러리(순수 C++17, 의존성 0)
add_library(phase3d
    SavitzkyGolay.cpp
    ArcLengthResampler.cpp
    Phase3dPhase.cpp
    Phase3dCurvature.cpp
    Phase3dEngine.cpp
)
target_include_directories(phase3d PUBLIC ${CMAKE_CURRENT_SOURCE_DIR})

# 검증 하니스 실행파일
add_executable(phase3d_test main.cpp)
target_link_libraries(phase3d_test PRIVATE phase3d)
