# ADR 0005：LibreOffice 宿主集成：MathType 对象加事件级激活

日期：2026-11-28 · 状态：已接受

## 背景

ADR 0003 为 Linux 宿主定了两层替代架构（文件级编辑桥加事件级激活模拟），当时只有 WPS 一个 Linux
宿主。#151 给 LibreOffice Writer 交付了第一版加载项，公式落成 LibreOffice Math 原生对象，内容经
Presentation MathML 进出，编辑入口只有菜单。用户要求与 Word 侧对齐的完整互通：文档里存 MathType
原生格式，双击进 mathtype-rs 编辑器。

对 LibreOffice 26.2 做了可行性验证（#152），四条事实：

1. MTEF 能原样存进 ODT。LibreOffice 把 MathType 对象按 ODF 标准保存为 `Obj100`（OLE 复合文件，含
   `\x01Ole`、`\x01CompObj`、`\x03ObjInfo`、`Equation Native` 四个流）加 `ObjectReplacements/Obj100`
   替换图，与 docx 里的 `oleObject1.bin` 字节级一致。替换图直接接受 PNG。
2. 进程内激活被拒。对未知 CLSID 的对象调用 `changeState(RUNNING)` 与 `INPLACE_ACTIVE` 均抛空异常，
   没有可注册的处理程序。与 WPS 相同，是宿主既成事实。
3. 可写加载、保存、重开均正常。验证初期观察到的“可写加载返回 None”是实验环境的锁文件噪音，复核后
   不成立。
4. 双击不经过 dispatch 链。Writer 里双击 OLE 对象由 Draw 层直接处理，frame 的
   dispatch 拦截器收不到任何相关命令（真实界面验证两千余条查询无一命中）。控制器的
   `XMouseClickHandler` 在宿主处理前看到每次按键的点击计数，这是能挂接双击的位置。

## 决策

LibreOffice 加载项改为存 MathType 原生对象。激活承接 ADR 0003 的事件级模拟思路（宿主不做进程内激活，加载项自己接管用户的编辑意图），读写路径则与 ADR 0003 不同：WPS 侧由桥直接读写文档部件、不调用宿主保存、文档重开不可避免，LibreOffice 侧的插入与回写经 UNO 在打开的文档上完成，读取从已保存文件的 zip 层取，保存由用户照常进行、不需要重开文档。

1. 落盘格式：`Equation.DSMT4` 对象（与 MathType 同一 ProgID，Word 里的 MathType 可直接编辑），
   数据流由 mt-mtef 写出，打包成 OLE 复合文件。替换图用 mt-render 的 PNG 输出。LibreOffice Math
   原生对象不再作为落盘格式。
2. 插入：UNO 的 `EmbeddedObjectCreator` 对未知 CLSID 拒绝创建，但 LibreOffice 自己的 docx 导入器
   能放置这类对象（读 Word 文档里的 MathType 对象走的就是这条路）。因此公式经桥产成单段落 docx，
   用 `XTextCursor.insertDocumentFromURL` 落到光标处。对象是 ODF 的 `draw:object-ole`，由 LibreOffice
   原生持久化。
3. 激活：加载项在控制器上注册 `XMouseClickHandler`，双击的第一下由宿主选中对象，第二下时选区
   已覆盖公式对象，处理器消费该按下事件并运行编辑命令，随之的松开事件一并消费。“编辑公式”菜单
   是兜底入口。不试图注册 UNO 对象处理器，不依赖 `changeState`。
4. 回写：编辑结果以新对象的形式插入旧对象的锚点处，再用 `removeTextContent` 删除旧对象。原地改写
   不可用：文档打开期间包条目被对象锁住，且新插入才有一致的复合文件与替换图。文档的保存由用户
   照常进行，LibreOffice 的保存不会破坏对象（与 WPS 不同，这是 ADR 0003 不调用宿主保存的理由，
   在 LibreOffice 上不成立）。
5. 读取：对象的复合文件从已保存的文件里按 `StreamName` 在 zip 层读出，文档打开期间 UNO 存储不
   放行该条目。文档有未保存改动时新对象还不在磁盘上，编辑前提示先保存。
6. 桥：复用 #151 的回环 HTTP 桥，按需启动随 !173 实施。新增三个端点：`/snippet`（LaTeX 到单段落
   docx）、`/object`（LaTeX 到复合文件与替换图）、`/equation-of`（复合文件到 LaTeX），与 `mt-docx`
   已有的 OLE 流读写共用 mt-mtef 的实现。
7. 行内公式的基线由加载项在导入后补齐：Writer 的 docx 导入器丢掉对象 run 上的 `w:position`，
   按 `VertOrient=TOP` 放置对象，预览图下方的留白因此把公式抬高（#203）。`/snippet` 把预览图
   下沿到公式基线的距离以 `X-MathType-Baseline-EMU` 响应头带回，加载项改以 `VertOrient=NONE`
   按 `VertOrientPosition` 放置对象（单位 1/100 mm，值是对象顶边相对基线的偏移，越大越靠下）。
   行间公式由独占段落的居中按外框放置，不带上提。
   探针结论（本机 LibreOffice 26.2.7.3，导出一页 PNG 后量墨迹行）：`VertOrientPosition` 在
   as-character 锚定下生效，对象墨迹随它单调下移（从 −540 到 −101 下移 12 像素），每 1/100 mm
   约 0.04 像素；行高会随对象下移增高，把同一段落里的文字一起推下，所以能落到文字基线上的下移量
   小于按像素比换算的名义值。
   对象替换图形在 PNG 导出里绘制，在 PDF 导出里不绘制。
8. 会话：打开编辑器的命令在编辑器打开后即返回，不等编辑器关闭。加载项命令运行在 LibreOffice
   处理界面事件的线程上，在那里同步等待会让宿主在整个编辑期间不处理输入，Windows 把它标成
   “未响应”（#217）。会话在工作线程上等待，写回与提示经 `com.sun.star.awt.AsyncCallback` 回到
   主循环线程，文档只在主循环线程上被改动。插入位置取执行命令时的光标位置，同一个公式同时
   只开一个编辑器。

## 后果

- 编辑器开着期间用户可以继续操作 Writer，写回时文档可能已经变了：正在编辑的公式被删除，或
  文档被关闭，编辑结果不写入文档并给出提示。不同的公式可以同时开着编辑器，转换桥为每个会话
  准备独立的暂存文件。
- 只用 LibreOffice 的用户得到的是 MathType 对象，不是 LibreOffice Math 对象：双击进的是 mathtype-rs
  编辑器（经事件接管），LibreOffice 自带的 Math 编辑器不再是入口。
- 文档同时被 LibreOffice 与 Word 打开时公式语义一致，MathType 与 mathtype-rs 都能编辑。
- 双击接管依赖控制器的鼠标处理器与“第一下选中、第二下认领”的宿主行为，不同版本的选区语义
  可能有差异，注册要防御式，并保留菜单入口作为兜底。
- 已有 #151 落盘的 Math 原生对象不自动迁移，批量转换另立 issue。
- `mathtype-rs docx` 的预览图尺寸缺陷（#153）会影响替换图，实施时一并修复或绕过。
