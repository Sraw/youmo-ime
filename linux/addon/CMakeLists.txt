cmake_minimum_required(VERSION 3.22)
project(youmo-ime-fcitx5 LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_POSITION_INDEPENDENT_CODE ON)
include(GNUInstallDirs)
# the parts of the addon's ABI it was compiled with: older ones do not load it, newer ones do
find_package(Fcitx5Core 5.0.21 REQUIRED)

set(YOUMO_DOOR "" CACHE FILEPATH "libyoumo_door.a, which `cargo build --release -p youmo-door` in linux/ makes")
if(NOT YOUMO_DOOR)
  message(FATAL_ERROR "YOUMO_DOOR=<libyoumo_door.a>")
endif()

add_library(youmo MODULE src/youmo.cpp)
target_compile_options(youmo PRIVATE -Wall -Wextra -Werror=return-type -fvisibility=hidden)
target_link_libraries(youmo PRIVATE Fcitx5::Core Fcitx5::Utils "${YOUMO_DOOR}" m ${CMAKE_DL_LIBS})
target_link_options(youmo PRIVATE -Wl,--no-undefined -Wl,--exclude-libs,ALL -Wl,--gc-sections)
# the door's threads may outlive the addon
target_link_options(youmo PRIVATE -Wl,-z,nodelete)
set_target_properties(youmo PROPERTIES PREFIX "")

install(TARGETS youmo DESTINATION "${CMAKE_INSTALL_LIBDIR}/fcitx5")
install(FILES data/addon.conf DESTINATION "${CMAKE_INSTALL_DATADIR}/fcitx5/addon" RENAME youmo.conf)
install(DIRECTORY data/icons/ DESTINATION "${CMAKE_INSTALL_DATADIR}/icons/hicolor/scalable/apps")
install(FILES data/inputmethod.conf DESTINATION "${CMAKE_INSTALL_DATADIR}/fcitx5/inputmethod" RENAME youmo.conf)
