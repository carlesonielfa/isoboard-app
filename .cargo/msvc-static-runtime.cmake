# Selects the static MSVC runtime (/MT) for CMake-built native code.
# CMake 3.15 and later ignore /MT in the compiler flags without this.
set(CMAKE_MSVC_RUNTIME_LIBRARY "MultiThreaded$<$<CONFIG:Debug>:Debug>")
