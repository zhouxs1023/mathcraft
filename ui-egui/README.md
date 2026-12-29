# Mathcraft Worksheet (egui)

使用 `egui/eframe` 实现的 **2D WYSIWYG 公式编辑 + Maple 求值 + 公式 SVG 渲染** 桌面工作表。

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

### 第一阶段：线性 Maple 工作表

- Windows 原生窗口程序，非 WebView / 非 JS 前端
- Maple / Jupyter 风格工作表单元：Math Input / Text
- `Enter` 计算；Linear 模式下 `Shift+Enter` 换行
- `Run All`、`Clear Outputs`、`Reset Session`
- 单元增删、上下移动
- 左侧 Palette 快速插入常用公式模板
- 右侧 Help 面板显示语法示例
- 会话变量与 `Digits := n`
- 支持分号多语句：`a := 3; b := 4; a^2+b^2`
- 支持末尾冒号抑制输出：`a := 5:`

### 第二阶段：公式渲染

输出链路：**Maple 语法 → `mathcraft::symbolic` 求值 → LaTeX → SVG → egui 纹理**

- `src/latex.rs` 将符号表达式 / 精确数值结构化为 LaTeX（分数、根号、幂、函数、求和、积分、极限等），并对浮点/大数输出做文本转换兜底
- `latex-rust`（内置 STIX Two Math 字体，TeX 精确盒模型）生成自包含 path-only SVG；与 ReX 同样属于纯 Rust LaTeX→SVG 排版链路
- `resvg` 将 SVG 光栅化后由 egui 缓存为纹理显示，无外部字体、无 TeX 安装、无 WebView
- 顶部可切换 `SVG` / `LaTeX` / `Plain` 输出视图
- 每个单元下方支持 `TeX`（展开 LaTeX 源码）、`Copy TeX`、`Copy SVG`
- 鼠标悬停公式可查看原始 Maple 文本；过宽公式自动按宽度缩放

### 第三阶段：2D WYSIWYG 公式编辑

- 自研 `egui` 公式编辑控件（`src/mathdoc.rs` + `src/mathedit.rs`），无 WebView/JS
- 结构化节点：分式 `Frac`、根号 `Rad`、上标 `Sup`、下标 `Sub`、上下标 `SubSup`、括号、函数调用、阶乘
- 输入快捷：`/` 生成分式，`^` 上标，`_` 下标，`sqrt` 根号，`(` 括号，`Space` 跳出脚本/分式槽
- 方向键在结构中移动光标；Backspace/Delete 可回退/删除结构
- 2D 文档可序列化为 Maple 源并直接交给现有 `Session::eval_lines` 求值
- 单元可在 `2D` / `Linear` 模式间切换；底部显示当前 Maple 源码预览

## 示例

```text
2+3*4
1/3 + 1/6          （2D 输入可直接键入 1/3）
a := 5
a^2 + 2*a + 1      （^ 生成上标）
sqrt(2) + 1        （输入 sqrt 后自动变为根号结构）
expand((x+1)^2)
diff(x*sin(x), x)
sum(k, k=1..n)
solve(x^2 - 4 = 0, x)
```

## 目录

- `src/main.rs`：`eframe` 启动入口
- `src/app.rs`：工作表 UI 与单元模型
- `src/mathdoc.rs`：2D 公式文档模型与 Maple 序列化/解析
- `src/mathedit.rs`：2D WYSIWYG 公式编辑控件（egui 绘制与输入）
- `src/latex.rs`：Maple / 符号项 → LaTeX 转换
- `src/render.rs`：LaTeX → SVG → egui 纹理缓存
- `src/session.rs`：会话状态，调用本仓库 `mathcraft::symbolic`

## 说明

已实现线性输入、纯 Rust LaTeX→SVG 公式渲染，以及自研 2D WYSIWYG 公式编辑控件。
后续可以在此结构上继续接入：

1. 更完整的 2D 光标/选区与矩阵/积分模板
2. `Typst / MiTeX`（`mitex` 将 LaTeX 转 Typst math，`typst` 排版导出 SVG）作为可选的高质量渲染后端
3. 帮助文件中可执行示例块
4. 2D/3D 绘图面板
5. WASM 浏览器版本
