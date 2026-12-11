# Builds ExternalProject sub-projects under <build>/ep instead of beside the
# subdirectory that declares them, which keeps MSVC within MAX_PATH.
set_property(DIRECTORY PROPERTY EP_BASE "${CMAKE_BINARY_DIR}/ep")
