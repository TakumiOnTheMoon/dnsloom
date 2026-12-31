// 入口只做一件事：转交 lib::run，便于集成测试与多平台复用
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    dnsloom_lib::run()
}
