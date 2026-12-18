cmake_minimum_required(VERSION 3.22)
project(404ConnectDesktop VERSION 0.4.0 LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_AUTOMOC ON)

find_package(Qt6 REQUIRED COMPONENTS Core Gui Widgets DBus Test)

add_library(connect_desktop_lib STATIC
    src/DbusClient.h
    src/DbusClient.cpp
    src/MainWindow.h
    src/MainWindow.cpp
    src/TrayApp.h
    src/TrayApp.cpp
    src/PathValidator.h
    src/PathValidator.cpp
    src/QrCode.h
    src/QrCode.cpp
)

target_include_directories(connect_desktop_lib PUBLIC ${CMAKE_CURRENT_SOURCE_DIR}/src)
target_link_libraries(connect_desktop_lib PUBLIC
    Qt6::Core
    Qt6::Gui
    Qt6::Widgets
    Qt6::DBus
)

add_executable(404-connect-ui src/main.cpp)
target_link_libraries(404-connect-ui PRIVATE connect_desktop_lib)

add_executable(404-connect-tray src/tray_main.cpp)
target_link_libraries(404-connect-tray PRIVATE connect_desktop_lib)

add_executable(404-connect-send src/send_main.cpp)
target_link_libraries(404-connect-send PRIVATE connect_desktop_lib)

enable_testing()
add_executable(test_desktop_ui tests/test_desktop_ui.cpp)
target_link_libraries(test_desktop_ui PRIVATE connect_desktop_lib Qt6::Test)
add_test(NAME DesktopUiTests COMMAND test_desktop_ui)
