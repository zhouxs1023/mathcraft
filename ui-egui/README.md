# Mathcraft Worksheet (egui)

第一阶段：使用 `egui/eframe` 实现的 **线性 Maple 语法输入** 桌面工作表。

## 运行

```bash
cd ui-egui
cargo run
```

发布版：

```bash
cargo run --release
```

## 功能

- Windows 原生窗口程序，非 WebView / 非 JS 前端
- Maple / Jupyter 风格工作表单元：Math Input / Text
- 在线性输入中按 `Enter` 计算，按 `Shift+Enter` 换行
- `Run All`、`Clear Outputs`、`Reset Session`
- 单元增删、上下移动
- 左侧 Palette 快速插入常用公式模板
- 右侧 Help 面板显示线性 Maple 语法示例
- 会话变量与 `Digits := n`
- 支持分号多语句：`a := 3; b := 4; a^2+b^2`
- 支持末尾冒号抑制输出：`a := 5:`

## 示例

```text
2+3*4
1/3 + 1/6
a := 5
a^2 + 2*a + 1
expand((x+1)^2)
diff(x*sin(x), x)
solve(x^2 - 4 = 0, x)
```

## 目录

- `src/main.rs`：`eframe` 启动入口
- `src/app.rs`：工作表 UI 与单元模型
- `src/session.rs`：会话状态，调用本仓库 `mathcraft::symbolic`

## 说明

这是第一阶段实现：线性公式输入与文本输出。  
后续可以在此结构上继续接入：

1. 帮助文件中可执行示例块
2. `ReX` / `Typst` 公式渲染输出
3. 2D/3D 绘图面板
4. WASM 浏览器版本
