# LUMEN-8

**一台完全住在 WebAssembly 里的 8 位幻想游戏机 —— 连同它的汇编器、IDE 和帮助手册。**

在线体验：**https://tiramission.github.io/lumen-8/**

![LUMEN-8 IDE](docs/web-ide.png)

---

## 这是什么

LUMEN-8 是一个自选的「以 WebAssembly 为主」的网站项目：整个网站只有 **两个文件**

```
web/index.html    ← 一个 <canvas>、约 110 行 CSS、约 310 行 JS 胶水（键鼠 + 触屏层）
web/lumen8.wasm   ← 约 218 KB，其余的一切都在这里面
```

CPU、显存、内存、音频寄存器、两遍汇编器、编辑器、语法高亮、弹窗、滚动条、点阵字体、开机动画、6 个写死在汇编里的游戏卡带，**全部是零依赖的 Rust 代码编译出来的同一个 wasm 模块**。

网页本身不渲染任何界面元素：768×480 软件帧缓冲的每一个像素都在 Rust 里算好，JS 每帧只做三件事——把时间喂给 `l8_frame()`、把 `l8_fb()` 指向的 RGBA 内存 `putImageData` 一次、把它拉伸贴合窗口。没有框架，没有 DOM 面板，没有 `wasm-bindgen`，没有胶水 CLI，甚至没有一张外部图片或字体文件（favicon 都是内联 SVG）。

整个 wasm 只有 **2 个 import**（发声、复制到剪贴板）和 **12 个 export**（含给触屏工具栏用的 `l8_cmd` / `l8_running`）。

---

## 截图

| 开机 | 编辑器 + 运行中的 HELLO |
| --- | --- |
| ![boot](docs/boot.png) | ![ide](docs/ide.png) |

| 卡带架（缩略图由真实运行生成） | 现场手册（指令表由 ISA 自动生成） |
| --- | --- |
| ![shelf](docs/shelf.png) | ![manual](docs/manual.png) |

浏览器里的卡带架：

![web carts](docs/web-carts.png)

手机 / 平板上的触屏界面（底部工具栏、卡带运行时自动出现的虚拟手柄、双指缩放）：

| 竖屏（390×844，SNAKE 运行中） | 横屏（844×390） |
| --- | --- |
| <img src="docs/web-touch.png" width="300" alt="touch portrait"> | <img src="docs/web-touch-land.png" width="600" alt="touch landscape"> |

---

## 怎么玩

打开页面 → 看 1.7 秒开机动画（任意键跳过）→ 自动载入并运行 `HELLO` 卡带 → 左边就是它的源码。

| 按键 | 作用 |
| --- | --- |
| `F5` | 汇编并运行当前编辑器里的代码（运行中也可以按，热重载） |
| `F8` | 停止 CPU |
| `F1` | 打开 / 关闭 FIELD MANUAL（完整 ISA 手册） |
| `F2` | 打开 / 关闭 CARTRIDGE SHELF（卡带架） |
| `Esc` | 关弹窗 / 清除选区 |
| `Ctrl+Z` / `Ctrl+A` / `Ctrl+C` / `Ctrl+V` | 撤销 / 全选 / 复制 / 粘贴 |
| `Shift+方向键`、鼠标拖拽 | 在编辑器里选择文本 |
| 滚轮 | 滚动编辑器或手册 |
| 方向键、`Z` 或 `空格`、`X`、`Enter`、`Shift` | 虚拟手柄：十字键、A、B、START、SELECT |

玩法建议：在 `HELLO` 里改改 `SIZE`、`bx`、`by`、颜色计算那一行，按 `F5`；然后 `F2` 换张卡带看看别人的写法。

---

## 触屏（手机 / 平板）

页面自己判断触屏环境（`(pointer: coarse)`，或收到第一次真实触摸事件），桌面端保持原样、不显示任何额外控件；调试时可用 `?touch` 强制开启。

| 控件 | 作用 |
| --- | --- |
| 底部工具栏 `KB` | 唤起系统软键盘往编辑器里打字：字符、退格、删除、回车经一个隐藏的 textarea 代理转成 `l8_char` / `l8_key`；再点一次或点画布收起 |
| `RUN` `STOP` `CARTS` `HELP` `SND` | 直接调 wasm 导出 `l8_cmd(1..5)`，与顶栏按钮共用 `App::command`（不靠合成鼠标点击） |
| 虚拟手柄 | 只在卡带运行时出现（JS 每帧轮询 `l8_running()`）：十字键 + SELECT/START + B/A 圆钮走 `l8_key`，支持多指同时按住；按 STOP 后收起，把屏幕让回编辑器 |
| 双指捏合 / 拖动 | 在画布上缩放 1–4× 并平移；右侧 `+` `−` `FIT` 按钮等效。进入捏合时会先给 wasm 补一个 `l8_mouse_up`，避免粘键或误画 |
| 不显眼的细节 | `100dvh` + 安全区 padding 贴住刘海/底条；软键盘弹出时用 `visualViewport` 收缩界面（并声明 `interactive-widget=resizes-content`）；`touch-action` 与 `user-scalable=no` 一起关掉双击缩放和下拉刷新 |

实现上依然是「一个 canvas + 薄胶水」：Rust 侧只新增 `l8_cmd`、`l8_running` 两个导出和手册里的 3 行触屏说明，渲染管线一行没动。

---

## 六张内置卡带

每张卡带都是手写的 LUMEN-8 汇编源码（在 `carts/*.asm`，用 `include_str!` 编进 wasm），卡带架里的缩略图是 IDE 现场把每张卡带**真实跑 40 帧**截出来的画面。

| 卡带 | 源码 | 玩法 | 大小 |
| --- | --- | --- | --- |
| **HELLO** | 216 行 | 弹跳方块 + 循环配色，每次撞墙按位置发一声哔；按 A 变调 | 516 B |
| **SNAKE** | 393 行 | 16×16 环形回绕贪吃蛇，随长度加速 | 1156 B |
| **BREAKOUT** | 461 行 | 8×5 砖墙打砖块，鼠标或 ←→ 控制挡板，逐轴反弹 | 1364 B |
| **PLASMA** | 78 行 | 64×64 正弦表放大到 128×128 的纯数学 demoscene 等离子体 | 260 B |
| **PAINT** | 189 行 | 鼠标拖动画 3×3 色块，A/B 切换 16 色，Enter 清屏 | 540 B |
| **LIFE** | 291 行 | 64×64 环面康威生命游戏，A 重新随机播种 | 844 B |

| BREAKOUT | PLASMA | LIFE |
| --- | --- | --- |
| ![breakout](docs/carts/BREAKOUT.png) | ![plasma](docs/carts/PLASMA.png) | ![life](docs/carts/LIFE.png) |

---

## LUMEN-8 机器规格

### CPU

- 8 位 `A`、`X`、`Y`，16 位 `PC`，8 位栈指针 `SP`（从 `$FF` 往下长），标志位 `N Z C`。
- **每条指令固定 4 字节**：`[op, mode, lo, hi]`。定长让汇编器和 VM 都极简且不易写错。
- 51 条指令：`LDA LDX LDY STA STX STY`、`TAX TXA TAY TYA TSX TXS`、`PHA PLA PHP PLP`、`ADD ADC SUB AND ORA EOR CMP CPX CPY`、`INC DEC INX DEX INY DEY`、`ASL LSR ROL ROR MUL`、`JMP JSR RTS BEQ BNE BCS BCC BMI BPL BRA CLC SEC NOP HLT VSYNC`。
- `MUL` 是 8×8→低 8 位；`VSYNC` 让出当前帧（主循环用它对齐 60 Hz）；每帧最多执行 900,000 步，超出就礼貌地把 CPU 挂起到下一帧。
- 分支指令的操作数是 **绝对地址**（不是相对偏移），`JMP (addr)` 为间接跳转。

### 内存地图（64 KB）

| 地址 | 用途 |
| --- | --- |
| `$0000-$00FF` | 零页：变量与间接指针 |
| `$0100-$01FF` | 栈 |
| `$0200-$7FFF` | 程序与数据（入口 `$0200`） |
| `$8000-$BFFF` | 显存 VRAM：128×128 像素，1 字节/像素，值取低 4 位作调色板索引 |
| `$C000-$EFFF` | 通用 RAM（12 KB） |
| `$F000-$F014` | I/O 寄存器 |

### I/O 寄存器

| 地址 | 名称 | 说明 |
| --- | --- | --- |
| `$F000` | `RAND` | 读：xorshift 随机字节 |
| `$F001/$F002` | `FRAME` | 读：帧计数低 / 高字节 |
| `$F003` | `KEYS` | 读：当前按住的按键位掩码 |
| `$F004` | `KEYP` | 读：本帧刚按下的键（读完自动清） |
| `$F005/$F006` | `MX/MY` | 读：指针在虚拟屏幕内的坐标（0..127） |
| `$F007/$F008` | `MB/MP` | 读：鼠标按住 / 本帧按下 |
| `$F010/$F011` | `SF0/SF1` | 写：音符频率低 / 高字节（Hz） |
| `$F012` | `SDUR` | 写：时长（帧） |
| `$F013` | `SWAVE` | 写：波形（0 方波 / 1 锯齿 / 2 三角 / 3 噪声），**写入即触发发声** |
| `$F014` | `SVOL` | 写：音量（0..15，默认 8） |

按键位：`K_LEFT=1 RIGHT=2 UP=4 DOWN=8 A=16 B=32 ENTER=64 SHIFT=128`（A = `Z` 或空格，B = `X`）。

### 调色板

| # | 色 | # | 色 | # | 色 | # | 色 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 0 | `#0b0e17` 墨黑 | 4 | `#e0505d` 红 | 8 | `#4cc38a` 绿 | 12 | `#6c6fe8` 蓝紫 |
| 1 | `#1b2338` 暮蓝 | 5 | `#f08a3c` 橙 | 9 | `#28a99c` 青绿 | 13 | `#b7c3d8` 银 |
| 2 | `#3c3a72` 靛 | 6 | `#f6c445` 琥珀 | 10 | `#3ec7d9` 青 | 14 | `#7b88a3` 石板 |
| 3 | `#8f3f74` 梅紫 | 7 | `#b9e05a` 黄绿 | 11 | `#4a9be8` 天蓝 | 15 | `#f4f1e8` 奶油白 |

---

## 汇编语言速查

```asm
; ---- 零页变量 -------------------------------------------------
bx  = $10          ; 常量（<= $FF 的常量在纯地址操作数里自动选零页）
ptr = $20          ; 16 位屏幕指针：$20 低字节 / $21 高字节
SIZE = 8

start:
  LDA #60
  STA bx
  JMP main

main:
  LDA bx
  ADD #SIZE
  CMP #121
  BCC bx_ok
  LDA #0
  SUB vx
  STA vx
bx_ok:
  LDA #<660        ; #< 取低字节，#> 取高字节
  STA SF0
  LDA #1
  STA SDUR
  LDA #0
  STA SWAVE        ; 触发方波
  VSYNC            ; 等下一帧
  JMP main
```

| 语法 | 说明 |
| --- | --- |
| `name:` | 标签（大小写不敏感，重复报错） |
| `NAME = expr` | 常量，必须先定义后使用 |
| `.org $0300` / `.byte 1,"HI",'!'` / `.word label` / `.res 16` | 伪指令 |
| `$FF` `%1010` `0xFF` `42` `'A'` | 数字与字符字面量 |
| `+ - * / ( )`、一元 `+/-` | 表达式 |
| `;` | 注释；\`name:\` 同行后面可以直接跟指令 |

寻址模式：`#n`、`$nn`、`$nn,X`、`$nn,Y`、`$nnnn`、`$nnnn,X`、`$nnnn,Y`、`($nn),Y`、JMP 的 `(nnnn)`。
普通地址操作数：纯字面量 ≤ `$FF` 或 ≤ `$FF` 的常量走零页，标签/大数值走绝对寻址；`<expr` 强制零页，`>expr` 强制绝对；`LSR A` 这种累加器写法也被接受。

预定义符号：`VRAM RAM IO RAND FRAME KEYS KEYP MX MY MB MP SF0 SF1 SDUR SWAVE SVOL K_LEFT … K_SHIFT`。

汇编器是两遍的：第一遍定地址收标签/常量，第二遍真正编码；错误会带行号显示在状态栏并把出错行标红（例如 `LINE 8: STA needs an operand`、`unknown instruction: FOO`、`undefined symbol NOPE`）。

---

## 架构

```
lumen-8/
├─ src/
│  ├─ cpu.rs      VM：51 条指令、内存与 I/O 寄存器、每帧步数预算          (613 行)
│  ├─ asm.rs      两遍汇编器：表达式求值、寻址模式选择、英文错误信息      (790 行)
│  ├─ app.rs      应用状态机：编辑器/撤销/选区、输入路由、弹窗、卡带运行  (1129 行)
│  ├─ render.rs   全部界面绘制：开机、顶栏、编辑器、屏幕、CPU 面板、弹窗  (547 行)
│  ├─ gfx.rs      768×480 u32 软件帧缓冲 + 混合 + 裁剪                     (189 行)
│  ├─ font.rs     95 个 5×7 ASCII 点阵字形                                (132 行)
│  ├─ help.rs     FIELD MANUAL 内容，指令表由 ISA 表自动生成               (116 行)
│  ├─ carts.rs    六张卡带的元数据（源码 include_str! 嵌入）                (48 行)
│  ├─ sound.rs    host_sound / host_copy 两个 wasm import 的薄封装          (31 行)
│  ├─ lib.rs      wasm 导出（l8_*），把逻辑像素转成 Canvas 的 RGBA 字节序    (125 行)
│  └─ bin/shot.rs 原生工具：自测 + 驱动 IDE 截图 + 自写的无依赖 PNG 编码器   (320 行)
├─ carts/*.asm    六张卡带的手写汇编源码
├─ web/index.html 唯一的网页：canvas + CSS + JS 胶水
├─ scripts/       smoke.mjs（Node 里实例化 wasm 冒烟）、serve.mjs（本地静态服务）
├─ docs/          截图
└─ .github/workflows/pages.yml    CI：自测 → 编译 wasm → 冒烟 → 部署 Pages
```

### 每帧的数据流

```
requestAnimationFrame(now)
   └─ ex.l8_frame(now)                ← wasm
        ├─ tick(now)   输入事件 → 编辑器 / 模态框 / 手柄位；累计 60 Hz 步进 VM
        └─ render()    用 gfx 在 768×480 的 u32 缓冲里逐像素画完整个界面
             └─ 把 0x00RRGGBB 逻辑像素转成 Canvas 要的 [R,G,B,A] 字节
   └─ new ImageData(memory[fb..]) → putImageData → drawImage 缩放贴合窗口
```

### wasm 接口（全部）

| export | 作用 |
| --- | --- |
| `l8_fb() -> ptr` | 768×480 RGBA 帧缓冲在 wasm 线性内存里的地址 |
| `l8_frame(now_ms: f64)` | 推进一帧并重绘 |
| `l8_mouse_move/down/up(x, y, btn)` | 指针事件（画布坐标 → 768×480 坐标由 JS 换算） |
| `l8_wheel(dy)` | 滚轮 ±1（JS 累积约 40px 阈值发一次） |
| `l8_key(code, mods, down)` | 命名键与修饰键；`Ctrl+字母` 编码为 `100 + 大写 ASCII` |
| `l8_char(codepoint)` | 可打印字符（走与命名键分离的文本通道，避开输入法/键盘布局差异） |
| `l8_scratch(len) -> ptr` / `l8_paste(len)` | 粘贴：JS 把 UTF-8 字节写进 wasm 暂存区再交给编辑器 |
| `l8_cmd(cmd: u32)` | 工具栏命令：1 运行、2 停止、3 卡带架、4 手册、5 开关声音 |
| `l8_running() -> u32` | 1 表示卡带正在运行（触屏虚拟手柄据此显隐） |

| import | 作用 |
| --- | --- |
| `host_sound(freq, dur_ms, wave, vol)` | JS 用 WebAudio 合成方波/锯齿/三角/白噪声（AudioContext 在首次用户手势时懒创建） |
| `host_copy(ptr, len)` | JS 从 wasm 内存读 UTF-8 写入剪贴板（`Ctrl+C`） |

---

## 本地开发

前置：Rust（stable）并装好 wasm 目标、Node 20+（仅用于冒烟测试和本地静态服务器）。

```bash
rustup target add wasm32-unknown-unknown

# 1. 原生自测：汇编器 / CPU 语义 / 六张卡带各跑 600 帧无 fault / 编辑器行为
cargo run --bin shot -- test

# 2. 生成卡带运行截图（out/carts/*.png）
cargo run --bin shot -- carts 120

# 3. 原生驱动 IDE 130 帧后截图：main | carts | help | help2 | boot
cargo run --bin shot -- ide main out/ide.png

# 4. 构建 wasm 并放到 web/
cargo build --release --target wasm32-unknown-unknown
cp target/wasm32-unknown-unknown/release/lumen8.wasm web/lumen8.wasm      # Windows: Copy-Item ...

# 5. 在 Node 里实例化 wasm 冒烟（模拟 F2 选卡带、Ctrl+A、输入字符、F5、粘贴、l8_cmd/l8_running）
node scripts/smoke.mjs

# 6. 本地预览 → http://127.0.0.1:8765/（手机调试可加 ?touch 强制触屏界面）
node scripts/serve.mjs 8765
```

`src/bin/shot.rs` 是个原生可执行文件（不是 wasm）：同一份 `App`/`Cpu`/`assemble` 代码在桌面端直接跑，既做回归测试，也把帧缓冲写成 PNG（自带一个几十行的无压缩 PNG 编码器），这样改 UI 时不用开浏览器就能逐像素检查。

### 部署

推送到 `main` 即触发 `.github/workflows/pages.yml`：装 wasm 目标 → 跑原生自测 → 编译 wasm → Node 冒烟 → `upload-pages-artifact(web/)` → `deploy-pages`。仓库 Pages 的 Source 设为 **GitHub Actions**。

---

## 设计取舍

- **为什么不引 wasm-bindgen**：它会把「一个 wasm 文件」变成「wasm + 几百行 JS 胶水 + 构建工具链」。这里只用 `extern "C"` + `#[link(wasm_import_module = "env")]` 声明 2 个 import，用 `#[no_mangle] pub extern "C"` 导出 12 个函数，`cargo build` 直出成品，JS 里 `WebAssembly.instantiateStreaming` 一步到位（带 `arrayBuffer` 回退）。
- **为什么是定长 4 字节指令**：没有变长解码、没有跨页、寻址模式显式编码，汇编器两遍就能完成，还给 `JMP (addr)` 留了 16 位空间。代价是代码体积大——但 64 KB 地址空间对几百字节的卡带绰绰有余。
- **为什么界面是软件帧缓冲**：整台机器的所有像素（包括 IDE 的 1px 边框、5×7 点阵文字、开机进度条）都来自 Rust 里的同一条渲染管线，所以浏览器里看到的就是 `shot ide` 截出来的东西，像素级一致；也让「以 wasm 为主」名副其实——DOM 里除了一个空 canvas 什么都没有。
- **为什么用 `VSYNC` 而不是靠步数预算**：卡带在 `main` 末尾执行 `VSYNC` 主动让出当前帧，VM 每帧步数就从 90 万降到 1 千～12 万步，浏览器里 60 Hz 轻松跑；步数预算只是防死循环的保险丝。
- **帧缓冲字节序**：逻辑像素是 `0x00RRGGBB`，`l8_frame` 最后一步批量转成 Canvas `ImageData` 需要的 `[R,G,B,A]` 小端 `0xAABBGGRR`（alpha 固定 0xFF），JS 侧零转换。

## License

[MIT](LICENSE) © 2026 tiramission
